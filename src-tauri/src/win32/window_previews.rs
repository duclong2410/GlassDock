//! Taskbar-style window previews using 100% pure DWM compositor thumbnails (zero pixel reads).
//!
//! Security hardening in Lucent Safe Edition:
//! - Removed `PrintWindow` / `CreateDIBSection` / GDI bitmap capture (`thumbnail` is `None`;
//!   either DWM renders live GPU thumbnails directly via `set_live`, or the card displays title/icon).
//! - Focus, close, and thumbnail registration act strictly on listed open dock app windows.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Serialize;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsZoomed, PostMessageW, SC_CLOSE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, ShowWindow,
    WM_SYSCOMMAND,
};

use super::apps_enum;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPreview {
    pub hwnd: i64,
    pub title: String,
    pub is_minimized: bool,
    pub is_active: bool,
    /// Always None in Safe Edition (no GDI/PrintWindow pixel capture); live windows use `set_live` DWM thumbnails.
    pub thumbnail: Option<String>,
}

/// Largest size with the same aspect ratio that fits in `max_w` x `max_h` (never upscales).
pub fn fit(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (0, 0);
    }
    let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1))
}

fn hwnd_of(raw: i64) -> HWND {
    HWND(raw as isize as *mut core::ffi::c_void)
}

/// Metadata of every open window for `app_id` (zero pixel capture).
pub fn previews(app_id: &str) -> Vec<WindowPreview> {
    let Some(app) = apps_enum::list_apps().into_iter().find(|a| a.id == app_id) else { return Vec::new() };
    app.windows
        .into_iter()
        .map(|w| WindowPreview {
            hwnd: w.hwnd,
            title: w.title,
            is_minimized: w.is_minimized,
            is_active: w.is_active,
            thumbnail: None,
        })
        .collect()
}

/// Only windows the dock lists as app windows can be focused / closed from a preview.
pub(crate) fn listed(hwnd: i64) -> bool {
    apps_enum::list_apps().iter().any(|a| a.windows.iter().any(|w| w.hwnd == hwnd))
}

/// Bring that window to the front, restoring it when minimized.
pub fn focus(hwnd: i64) -> Result<(), String> {
    if !listed(hwnd) {
        return Err("window is not an open app window".into());
    }
    let h = hwnd_of(hwnd);
    unsafe {
        if IsIconic(h).as_bool() {
            if super::window_anim::is_enabled() {
                if let Some(icon) = super::window_anim::icon_for_hwnd(hwnd) {
                    super::window_anim::restore(h, icon, apps_enum::focus);
                    return Ok(());
                }
            }
            let _ = ShowWindow(h, SW_RESTORE);
        }
    }
    apps_enum::focus(h);
    Ok(())
}

/// Ask the window to close gracefully via SC_CLOSE.
pub fn close(hwnd: i64) -> Result<(), String> {
    if !listed(hwnd) {
        return Err("window is not an open app window".into());
    }
    unsafe { PostMessageW(Some(hwnd_of(hwnd)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)) }.map_err(|e| e.to_string())
}

/// Minimize or toggle maximize on a listed dock app window (no process termination).
pub fn window_command(hwnd: i64, action: &str) -> Result<(), String> {
    if !listed(hwnd) {
        return Err("window is not an open app window".into());
    }
    let h = hwnd_of(hwnd);
    unsafe {
        match action {
            "minimize" => {
                if super::window_anim::is_enabled() {
                    if let Some(icon) = super::window_anim::icon_for_hwnd(hwnd) {
                        super::window_anim::minimize(h, icon);
                        return Ok(());
                    }
                }
                let _ = ShowWindow(h, SW_MINIMIZE);
                Ok(())
            }
            "maximize" => {
                let cmd = if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE };
                let _ = ShowWindow(h, cmd);
                Ok(())
            }
            _ => Err(format!("unknown window action '{action}'")),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Live previews: pure DWM compositor thumbnails (no CPU/GDI window pixel reading)
// ---------------------------------------------------------------------------------------------

static LIVE: Lazy<Mutex<Vec<(isize, i64, isize)>>> = Lazy::new(|| Mutex::new(Vec::new()));

pub fn fit_in(boxed: RECT, src_w: i32, src_h: i32) -> RECT {
    let (bw, bh) = (boxed.right - boxed.left, boxed.bottom - boxed.top);
    let (w, h) = fit(src_w.max(0) as u32, src_h.max(0) as u32, bw.max(0) as u32, bh.max(0) as u32);
    let (w, h) = (w as i32, h as i32);
    let left = boxed.left + (bw - w) / 2;
    let top = boxed.top + (bh - h) / 2;
    RECT { left, top, right: left + w, bottom: top + h }
}

pub fn set_live(dest: isize, css_width: f64, items: Vec<(i64, [f64; 4])>) -> Result<(), String> {
    let mut live = LIVE.lock();
    let listed_now: Vec<i64> = if items.is_empty() {
        Vec::new()
    } else {
        apps_enum::list_apps().iter().flat_map(|a| a.windows.iter().map(|w| w.hwnd)).collect()
    };
    let wanted: Vec<(i64, [f64; 4])> = items
        .into_iter()
        .take(16)
        .filter(|(h, r)| {
            listed_now.contains(h)
                && r.iter().all(|v| v.is_finite())
                && !unsafe { IsIconic(hwnd_of(*h)).as_bool() }
        })
        .collect();
    live.retain(|(d, h, thumb)| {
        let keep = *d != dest || wanted.iter().any(|(w, _)| w == h);
        if !keep {
            unsafe {
                let _ = DwmUnregisterThumbnail(*thumb);
            }
        }
        keep
    });
    if wanted.is_empty() {
        return Ok(());
    }
    let (_, scale) = super::window_manager::client_mapping(dest, css_width).ok_or("the dock window is gone")?;
    let dest_hwnd = HWND(dest as *mut core::ffi::c_void);
    for (hwnd, r) in wanted {
        let source = hwnd_of(hwnd);
        let thumb = match live.iter().find(|(d, h, _)| *d == dest && *h == hwnd) {
            Some((_, _, t)) => *t,
            None => match unsafe { DwmRegisterThumbnail(dest_hwnd, source) } {
                Ok(t) => {
                    live.push((dest, hwnd, t));
                    t
                }
                Err(_) => continue,
            },
        };
        let mut outer = RECT::default();
        let mut frame = RECT::default();
        unsafe {
            if GetWindowRect(source, &mut outer).is_err() {
                continue;
            }
            if DwmGetWindowAttribute(
                source,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut frame as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_err()
            {
                frame = outer;
            }
        }
        let src = RECT {
            left: frame.left - outer.left,
            top: frame.top - outer.top,
            right: frame.right - outer.left,
            bottom: frame.bottom - outer.top,
        };
        let boxed = RECT {
            left: (r[0] * scale).round() as i32,
            top: (r[1] * scale).round() as i32,
            right: ((r[0] + r[2]) * scale).round() as i32,
            bottom: ((r[1] + r[3]) * scale).round() as i32,
        };
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_RECTSOURCE
                | DWM_TNP_VISIBLE
                | DWM_TNP_OPACITY
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: fit_in(boxed, src.right - src.left, src.bottom - src.top),
            rcSource: src,
            opacity: 255,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(thumb, &props);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{fit, fit_in};
    use windows::Win32::Foundation::RECT;

    #[test]
    fn live_thumbnails_are_centred_in_their_box() {
        let boxed = RECT { left: 100, top: 50, right: 500, bottom: 290 };
        let r = fit_in(boxed, 1920, 1080);
        assert_eq!((r.left, r.top, r.right, r.bottom), (100, 57, 500, 282));
        let tall = fit_in(boxed, 1080, 1920);
        assert_eq!((tall.left, tall.top, tall.right - tall.left, tall.bottom - tall.top), (232, 50, 135, 240));
    }

    #[test]
    fn thumbnails_keep_the_aspect_ratio_and_never_upscale() {
        assert_eq!(fit(1920, 1080, 400, 240), (400, 225));
        assert_eq!(fit(1080, 1920, 400, 240), (135, 240));
        assert_eq!(fit(300, 200, 400, 240), (300, 200));
        assert_eq!(fit(0, 100, 400, 240), (0, 0));
    }
}
