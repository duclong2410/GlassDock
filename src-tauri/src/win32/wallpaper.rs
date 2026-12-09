//! Safe Static Wallpaper Refraction backend for Lucent Safe Edition.
//!
//! Replaces DXGI Desktop Duplication (`dxgi_capture.rs` / `glass://`) with static wallpaper reading:
//! - NEVER captures screen pixels, browser tabs, other application windows, or `WDA_EXCLUDEFROMCAPTURE`.
//! - Reads only the user's configured static desktop wallpaper file (verified local via `is_safe_local_path`,
//!   extension/magic allowlisted, capped at 20 MB) and geometry metadata so the dock WebGL2 shader can
//!   refract the static desktop backdrop behind the bar.
//! - Falls back cleanly to Windows desktop solid background RGB (`HKCU\Control Panel\Colors\Background`)
//!   if no valid local wallpaper image is active.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::WebviewWindow;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::PCWSTR;

use super::{from_wide, is_safe_local_path, wide};

const MAX_WALLPAPER_BYTES: u64 = 20 * 1024 * 1024;
const ALLOWED_EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperInfo {
    pub has_image: bool,
    pub mime: String,
    pub hash: String,
    pub fallback_rgb: [u8; 3],
    pub monitor_rect: [i32; 4],
    pub window_rect: [i32; 4],
    /// "fill" | "fit" | "stretch" | "tile" | "center" | "span"
    pub style: String,
}

fn read_hkcu_sz(subkey: &str, name: &str) -> Option<String> {
    let k = wide(subkey);
    let v = wide(name);
    let mut size = 0u32;
    let first = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(k.as_ptr()),
            PCWSTR(v.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if first.is_err() || size == 0 || size > 4096 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let mut read_bytes = (buf.len() * 2) as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(k.as_ptr()),
            PCWSTR(v.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut read_bytes),
        )
    };
    if res.is_err() {
        return None;
    }
    let s = from_wide(&buf);
    let trimmed = s.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub fn parse_rgb_triplet(raw: Option<&str>) -> [u8; 3] {
    let Some(s) = raw else {
        return [20, 22, 28];
    };
    let mut parts = s.split_whitespace().filter_map(|p| p.parse::<u8>().ok());
    match (parts.next(), parts.next(), parts.next()) {
        (Some(r), Some(g), Some(b)) => [r, g, b],
        _ => [20, 22, 28],
    }
}

pub fn map_wallpaper_style(style_val: Option<&str>, tile_val: Option<&str>) -> &'static str {
    if tile_val == Some("1") {
        return "tile";
    }
    match style_val {
        Some("10") => "fill",
        Some("6") => "fit",
        Some("2") => "stretch",
        Some("22") => "span",
        Some("0") => "center",
        _ => "fill",
    }
}

fn sniff_image_mime(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if head.starts_with(b"BM") {
        Some("image/bmp")
    } else if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn is_transcoded_wallpaper(path: &Path) -> bool {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return false;
    };
    let expected = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Themes")
        .join("TranscodedWallpaper");
    match (std::fs::canonicalize(path), std::fs::canonicalize(expected)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn validated_wallpaper_path() -> Option<(PathBuf, &'static str, u64, u64)> {
    let raw = read_hkcu_sz(r"Control Panel\Desktop", "WallPaper")?;
    if !is_safe_local_path(&raw) {
        return None;
    }
    let path = PathBuf::from(&raw);
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_WALLPAPER_BYTES {
        return None;
    }
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    let mime_from_ext = match ext.as_deref() {
        Some(e) if ALLOWED_EXTS.contains(&e) => match e {
            "png" => Some("image/png"),
            "jpg" | "jpeg" => Some("image/jpeg"),
            "bmp" => Some("image/bmp"),
            "webp" => Some("image/webp"),
            _ => None,
        },
        None if is_transcoded_wallpaper(&path) => None,
        _ => return None,
    };

    let mut head = [0u8; 16];
    let n = {
        use std::io::Read;
        let mut f = std::fs::File::open(&path).ok()?;
        f.read(&mut head).ok()?
    };
    let mime = sniff_image_mime(&head[..n]).or(mime_from_ext)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((path, mime, meta.len(), mtime))
}

fn fnv64(parts: &[&[u8]]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for chunk in parts {
        for &b in *chunk {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// Static wallpaper metadata and dock/monitor geometry for the calling dock window.
pub fn info(window: &WebviewWindow) -> WallpaperInfo {
    let style = map_wallpaper_style(
        read_hkcu_sz(r"Control Panel\Desktop", "WallpaperStyle").as_deref(),
        read_hkcu_sz(r"Control Panel\Desktop", "TileWallpaper").as_deref(),
    )
    .to_string();
    let fallback_rgb = parse_rgb_triplet(read_hkcu_sz(r"Control Panel\Colors", "Background").as_deref());

    let pos = window.inner_position().unwrap_or_default();
    let size = window.inner_size().unwrap_or_default();
    let window_rect = [pos.x, pos.y, size.width as i32, size.height as i32];

    let monitor_rect = window
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let mp = m.position();
            let ms = m.size();
            [mp.x, mp.y, ms.width as i32, ms.height as i32]
        })
        .unwrap_or([pos.x, pos.y, (size.width as i32).max(1), (size.height as i32).max(1)]);

    if let Some((path, mime, len, mtime)) = validated_wallpaper_path() {
        let p_str = path.to_string_lossy();
        let hash = fnv64(&[
            p_str.as_bytes(),
            &len.to_le_bytes(),
            &mtime.to_le_bytes(),
            style.as_bytes(),
        ]);
        WallpaperInfo {
            has_image: true,
            mime: mime.to_string(),
            hash,
            fallback_rgb,
            monitor_rect,
            window_rect,
            style,
        }
    } else {
        WallpaperInfo {
            has_image: false,
            mime: String::new(),
            hash: fnv64(&[&fallback_rgb, style.as_bytes()]),
            fallback_rgb,
            monitor_rect,
            window_rect,
            style,
        }
    }
}

/// Reads the validated local wallpaper file bytes (<= 20 MB). Returns error if no safe local image exists.
pub fn image_bytes() -> Result<Vec<u8>, String> {
    let (path, _, len, _) = validated_wallpaper_path().ok_or_else(|| "no valid local wallpaper image".to_string())?;
    let bytes = std::fs::read(&path).map_err(|e| format!("failed to read wallpaper: {e}"))?;
    if bytes.len() as u64 > MAX_WALLPAPER_BYTES || bytes.len() as u64 != len {
        return Err("wallpaper file exceeds size limit or changed while reading".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{map_wallpaper_style, parse_rgb_triplet, sniff_image_mime};

    #[test]
    fn rgb_triplet_parses_with_safe_fallback() {
        assert_eq!(parse_rgb_triplet(Some("12 34 56")), [12, 34, 56]);
        assert_eq!(parse_rgb_triplet(Some("invalid")), [20, 22, 28]);
        assert_eq!(parse_rgb_triplet(None), [20, 22, 28]);
    }

    #[test]
    fn style_mapping_covers_windows_presets() {
        assert_eq!(map_wallpaper_style(Some("10"), Some("0")), "fill");
        assert_eq!(map_wallpaper_style(Some("6"), Some("0")), "fit");
        assert_eq!(map_wallpaper_style(Some("0"), Some("1")), "tile");
        assert_eq!(map_wallpaper_style(Some("22"), Some("0")), "span");
    }

    #[test]
    fn mime_sniffing_recognizes_safe_formats_only() {
        assert_eq!(sniff_image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]), Some("image/png"));
        assert_eq!(sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff_image_mime(b"BM\x00\x00"), Some("image/bmp"));
        assert_eq!(sniff_image_mime(b"RIFF\x00\x00\x00\x00WEBP"), Some("image/webp"));
        assert_eq!(sniff_image_mime(b"<svg><script>"), None);
    }
}
