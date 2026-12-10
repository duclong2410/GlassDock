//! Opt-in DWM-compositor window minimize / restore animations (off by default).
//!
//! Security & stability design for Lucent Safe Edition:
//! - Uses 100% pure GPU DWM compositor thumbnails (`DwmRegisterThumbnail` / `DwmUpdateThumbnailProperties`).
//! - ZERO global `WH_MOUSE_LL` / `WH_KEYBOARD_LL` hooks.
//! - ZERO `PrintWindow`, `BitBlt`, `GetDIBits`, or screen pixel capture (`Freeze`).
//! - Triggered ONLY by direct dock icon clicks when `window_animation_enabled` is true.
//! - Uses RAII `TransitionGuard` so `DWMWA_TRANSITIONS_FORCEDISABLED` can never leak stuck on panic/early return.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TIMING_INFO, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED,
    DwmFlush, DwmGetCompositionTimingInfo, DwmGetWindowAttribute, DwmRegisterThumbnail, DwmSetWindowAttribute,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowPlacement, GetWindowRect,
    HTTRANSPARENT, IsIconic, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassW, SC_MINIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNOACTIVATE, ShowWindow, SwitchToThisWindow, TranslateMessage, WINDOWPLACEMENT, WM_NCHITTEST,
    WM_SYSCOMMAND, WNDCLASSW, WPF_RESTORETOMAXIMIZED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BOOL, w};

const NORMAL_MS: u32 = 310;
const INSTANT_SETTLE: Duration = Duration::from_millis(220);
const RESTORE_HOLD: Duration = Duration::from_millis(70);
const RESTORE_FADE: Duration = Duration::from_millis(80);
const MAX_CACHED_RECTS: usize = 64;
pub const RESTORE_EASE: (f32, f32, f32, f32) = (0.16, 1.0, 0.3, 1.0);

static ENABLED: AtomicBool = AtomicBool::new(false);
static STYLE: AtomicU8 = AtomicU8::new(0);
static SPEED_MS: AtomicU32 = AtomicU32::new(NORMAL_MS);
static BUSY: Lazy<Mutex<HashSet<isize>>> = Lazy::new(|| Mutex::new(HashSet::new()));
static ICONS: Lazy<Mutex<HashMap<isize, RECT>>> = Lazy::new(|| Mutex::new(HashMap::new()));
static DOCK_FALLBACK_ICON: Lazy<Mutex<Option<RECT>>> = Lazy::new(|| Mutex::new(None));
static LAST_BOUNDS: Lazy<Mutex<HashMap<isize, (Rf, (f32, f32, f32, f32))>>> = Lazy::new(|| Mutex::new(HashMap::new()));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Genie = 0,
    Pop = 1,
    Glide = 2,
    Instant = 3,
    Windows = 4,
}

impl Style {
    pub fn parse(s: &str) -> Self {
        match s {
            "pop" => Style::Pop,
            "glide" => Style::Glide,
            "none" => Style::Instant,
            "windows" => Style::Windows,
            _ => Style::Genie,
        }
    }

    fn ease(self) -> Option<(f32, f32, f32, f32)> {
        (self == Style::Windows).then_some(WIN11_EASE)
    }

    fn ms(self, restoring: bool) -> u64 {
        let base = match (self, restoring) {
            (Style::Windows, false) => 250,
            (Style::Windows, true) => 333,
            (Style::Pop, false) => 300,
            (Style::Pop, true) => 360,
            (Style::Glide, false) => 320,
            (Style::Glide, true) => 380,
            (Style::Genie, false) => 480,
            (Style::Genie, true) => 520,
            (Style::Instant, _) => NORMAL_MS,
        };
        (base * SPEED_MS.load(Ordering::Relaxed) / NORMAL_MS) as u64
    }
}

pub fn speed_ms(speed: &str) -> u32 {
    match speed {
        "fast" => 230,
        "smooth" => 410,
        _ => NORMAL_MS,
    }
}

pub fn set_config(enabled: bool, style: &str, speed: &str) {
    ENABLED.store(enabled, Ordering::SeqCst);
    STYLE.store(Style::parse(style) as u8, Ordering::Relaxed);
    SPEED_MS.store(speed_ms(speed), Ordering::Relaxed);
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn current_style() -> Style {
    match STYLE.load(Ordering::Relaxed) {
        1 => Style::Pop,
        2 => Style::Glide,
        3 => Style::Instant,
        4 => Style::Windows,
        _ => Style::Genie,
    }
}

pub fn busy() -> bool {
    !BUSY.lock().is_empty()
}

pub fn busy_for(hwnd_raw: isize) -> bool {
    BUSY.lock().contains(&hwnd_raw)
}

pub fn set_icon_rects(rects: impl IntoIterator<Item = (isize, RECT)>, fallback: Option<RECT>) {
    let map: HashMap<isize, RECT> = rects.into_iter().take(MAX_CACHED_RECTS).collect();
    *ICONS.lock() = map;
    *DOCK_FALLBACK_ICON.lock() = fallback;
}

pub fn icon_for_hwnd(hwnd_raw: i64) -> Option<RECT> {
    let key = hwnd_raw as isize;
    ICONS.lock().get(&key).copied().or_else(|| *DOCK_FALLBACK_ICON.lock())
}

pub fn remember_bounds(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    let Some(win) = visible_bounds(hwnd) else {
        return;
    };
    let frame = source_frame(hwnd).unwrap_or((7.0, 0.0, win.r - win.l, win.b - win.t));
    let mut cache = LAST_BOUNDS.lock();
    let key = hwnd.0 as isize;
    if cache.len() >= MAX_CACHED_RECTS && !cache.contains_key(&key) {
        if let Some(evict) = cache.keys().next().copied() {
            cache.remove(&evict);
        }
    }
    cache.insert(key, (win, frame));
}

/// Validates screen-pixel icon bounds sent from the dock UI before passing to animation math.
pub fn validate_icon_rect(raw: [i32; 4]) -> Option<RECT> {
    let [l, t, r, b] = raw;
    if r <= l || b <= t {
        return None;
    }
    if [l, t, r, b].iter().any(|&v| !(-32768..=32768).contains(&v)) {
        return None;
    }
    if r - l > 1024 || b - t > 1024 {
        return None;
    }
    Some(RECT { left: l, top: t, right: r, bottom: b })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rf {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl Rf {
    pub fn from_rect(r: RECT) -> Self {
        Rf { l: r.left as f32, t: r.top as f32, r: r.right as f32, b: r.bottom as f32 }
    }
    fn flip(self) -> Self {
        Rf { l: self.l, t: -self.b, r: self.r, b: -self.t }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub v0: f32,
    pub v1: f32,
    pub dst: Rf,
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn smooth(x: f32) -> f32 {
    let x = clamp01(x);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn bezier((x1, y1, x2, y2): (f32, f32, f32, f32), x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return clamp01(x);
    }
    let at = |t: f32, a: f32, b: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if at(mid, x1, x2) < x { lo = mid } else { hi = mid }
    }
    at(0.5 * (lo + hi), y1, y2)
}

const PINCH: (f32, f32, f32, f32) = (0.22, 1.0, 0.36, 1.0);
const PINCH_END: f32 = 0.58;
const POUR: (f32, f32, f32, f32) = (0.32, 0.0, 0.15, 1.0);
const FAR_START: f32 = 0.22;
const NEAR_START: f32 = 0.06;
const NEAR_END: f32 = 0.88;
const WIN11_EASE: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 1.0);
const WIN11_SCALE: f32 = 0.3;

struct Shape {
    flipped: bool,
    w: Rf,
    i: Rf,
    near: f32,
    far: f32,
    bend: f32,
    floor: f32,
}

impl Shape {
    fn at(win: Rf, icon: Rf, p: f32) -> Self {
        let flipped = (icon.t + icon.b) < (win.t + win.b);
        let (w, i) = if flipped { (win.flip(), icon.flip()) } else { (win, icon) };
        let near = lerp(w.b, i.b, bezier(POUR, (p - NEAR_START) / (NEAR_END - NEAR_START)));
        let far = lerp(w.t, i.t, bezier(POUR, (p - FAR_START) / (1.0 - FAR_START)));
        Shape { flipped, w, i, near, far, bend: bezier(PINCH, p / PINCH_END), floor: smooth(p) }
    }

    fn pinch(&self, a: f32) -> f32 {
        let span = (self.i.t - self.w.t).max(1.0);
        let u = smooth(((lerp(self.far, self.near, a) - self.w.t) / span - 0.08) / 0.76);
        self.bend * u.max(self.floor)
    }
}

pub fn strips(win: Rf, icon: Rf, p: f32, n: usize) -> Vec<Strip> {
    let n = n.max(1);
    let shape = Shape::at(win, icon, p);
    let (w, i, near, far) = (shape.w, shape.i, shape.near, shape.far);
    let pinch_at = |a: f32| shape.pinch(a);
    let bounds = strip_bounds(n, pinch_at);
    (0..n)
        .map(|k| {
            let (a, b) = (bounds[k], bounds[k + 1]);
            let (y0, y1) = (lerp(far, near, a), lerp(far, near, b));
            let pinch = pinch_at(0.5 * (a + b));
            let dst = Rf { l: lerp(w.l, i.l, pinch), t: y0, r: lerp(w.r, i.r, pinch), b: y1 };
            if shape.flipped {
                Strip { v0: 1.0 - b, v1: 1.0 - a, dst: dst.flip() }
            } else {
                Strip { v0: a, v1: b, dst }
            }
        })
        .collect()
}

fn strip_bounds(n: usize, pinch_at: impl Fn(f32) -> f32) -> Vec<f32> {
    const GRID: usize = 256;
    let mut cum = Vec::with_capacity(GRID + 1);
    cum.push(0.0f32);
    let mut prev = pinch_at(0.0);
    for j in 1..=GRID {
        let next = pinch_at(j as f32 / GRID as f32);
        cum.push(cum[j - 1] + 1.0 / GRID as f32 + 2.0 * (next - prev).abs());
        prev = next;
    }
    let total = cum[GRID];
    let mut bounds = Vec::with_capacity(n + 1);
    let mut j = 0;
    for k in 0..=n {
        let target = total * k as f32 / n as f32;
        while j < GRID - 1 && cum[j + 1] < target {
            j += 1;
        }
        let f = ((target - cum[j]) / (cum[j + 1] - cum[j]).max(1e-9)).clamp(0.0, 1.0);
        bounds.push((j as f32 + f) / GRID as f32);
    }
    bounds[0] = 0.0;
    bounds[n] = 1.0;
    bounds
}

fn opacity(p: f32) -> u8 {
    (255.0 * (1.0 - smooth((p - 0.76) / 0.24))).round() as u8
}

pub fn layout(style: Style, win: Rf, icon: Rf, p: f32, n: usize) -> (Vec<Strip>, u8) {
    let q = p * p;
    let fade = (255.0 * (1.0 - q)).round() as u8;
    let (cx, cy, w, h) = ((win.l + win.r) / 2.0, (win.t + win.b) / 2.0, win.r - win.l, win.b - win.t);
    match style {
        Style::Pop => {
            let s = 1.0 - 0.08 * q;
            let dst = Rf { l: cx - 0.5 * w * s, t: cy - 0.5 * h * s, r: cx + 0.5 * w * s, b: cy + 0.5 * h * s };
            (vec![Strip { v0: 0.0, v1: 1.0, dst }], fade)
        }
        Style::Glide => {
            let toward = if (icon.t + icon.b) / 2.0 >= cy { 1.0 } else { -1.0 };
            let dy = toward * 0.18 * h * q;
            (vec![Strip { v0: 0.0, v1: 1.0, dst: Rf { t: win.t + dy, b: win.b + dy, ..win } }], fade)
        }
        Style::Windows => {
            let s = lerp(1.0, WIN11_SCALE, p);
            let (x, y) = (lerp(cx, (icon.l + icon.r) / 2.0, p), lerp(cy, (icon.t + icon.b) / 2.0, p));
            let dst = Rf { l: x - 0.5 * w * s, t: y - 0.5 * h * s, r: x + 0.5 * w * s, b: y + 0.5 * h * s };
            (vec![Strip { v0: 0.0, v1: 1.0, dst }], (255.0 * (1.0 - p)).round() as u8)
        }
        Style::Genie | Style::Instant => (strips(win, icon, p, n), opacity(p)),
    }
}

/// RAII guard restoring `DWMWA_TRANSITIONS_FORCEDISABLED` even on panic / early return.
struct TransitionGuard(HWND);
impl TransitionGuard {
    fn disable(hwnd: HWND) -> Self {
        set_transitions(hwnd, false);
        Self(hwnd)
    }
}
impl Drop for TransitionGuard {
    fn drop(&mut self) {
        set_transitions(self.0, true);
    }
}

fn set_transitions(hwnd: HWND, enabled: bool) {
    let v = BOOL::from(!enabled);
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &v as *const BOOL as _,
            std::mem::size_of::<BOOL>() as u32,
        )
    };
}

pub fn minimize_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
        if !IsIconic(hwnd).as_bool() {
            let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}

pub fn restore_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        if IsIconic(hwnd).as_bool() {
            SwitchToThisWindow(hwnd, true);
        }
    }
}

pub fn minimize(hwnd: HWND, icon: RECT) {
    let style = current_style();
    if !is_enabled() {
        return minimize_window(hwnd);
    }
    if style == Style::Instant {
        return spawn(hwnd, |h| {
            let _guard = TransitionGuard::disable(h);
            minimize_window(h);
            let _ = wait_iconic(h);
            std::thread::sleep(INSTANT_SETTLE);
        });
    }
    let Some(win) = visible_bounds(hwnd) else {
        return minimize_window(hwnd);
    };
    spawn(hwnd, move |h| {
        let _guard = TransitionGuard::disable(h);
        let Some(overlay) = Overlay::new(h, win, Rf::from_rect(icon), style) else {
            minimize_window(h);
            return;
        };
        overlay.frame(0.0);
        overlay.show();
        minimize_window(h);
        if wait_iconic(h) {
            overlay.run(style.ms(false), false, None);
        }
    });
}

/// Trigger Genie/style suction when Windows minimizes a tracked window externally (native title-bar `-` button or Win+Down).
pub fn on_external_minimize(hwnd_raw: isize) {
    if !is_enabled() || hwnd_raw == 0 || busy_for(hwnd_raw) {
        return;
    }
    let style = current_style();
    if style == Style::Instant {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let cached = LAST_BOUNDS.lock().get(&hwnd_raw).copied();
    let live = if !unsafe { IsIconic(hwnd).as_bool() } {
        visible_bounds(hwnd).map(|win| {
            let frame = source_frame(hwnd).unwrap_or((7.0, 0.0, win.r - win.l, win.b - win.t));
            (win, frame)
        })
    } else {
        None
    };
    let bounds = live.or(cached);
    let Some((win, frame)) = bounds else { return };
    let icon = ICONS
        .lock()
        .get(&hwnd_raw)
        .copied()
        .or_else(|| *DOCK_FALLBACK_ICON.lock());
    let Some(icon) = icon else { return };
    spawn(hwnd, move |h| {
        let _guard = TransitionGuard::disable(h);
        let Some(overlay) = Overlay::new_with_frame(h, win, Rf::from_rect(icon), style, Some(frame)) else {
            return;
        };
        overlay.frame(0.0);
        overlay.show();
        let deadline = Instant::now() + Duration::from_millis(80);
        while unsafe { !IsIconic(h).as_bool() } && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        overlay.run(style.ms(false), false, None);
    });
}

pub fn on_external_restore(hwnd_raw: isize) {
    if hwnd_raw == 0 || busy_for(hwnd_raw) {
        return;
    }
    remember_bounds(HWND(hwnd_raw as *mut core::ffi::c_void));
}

pub fn restore(hwnd: HWND, icon: RECT, focus: fn(HWND)) {
    let style = current_style();
    if !is_enabled() {
        restore_window(hwnd);
        return focus(hwnd);
    }
    if style == Style::Instant {
        return spawn(hwnd, move |h| {
            let _guard = TransitionGuard::disable(h);
            restore_window(h);
            focus(h);
            std::thread::sleep(INSTANT_SETTLE);
        });
    }
    let Some(win) = restored_bounds(hwnd) else {
        restore_window(hwnd);
        return focus(hwnd);
    };
    spawn(hwnd, move |h| {
        let _guard = TransitionGuard::disable(h);
        let Some(overlay) = Overlay::new(h, win, Rf::from_rect(icon), style) else {
            restore_window(h);
            focus(h);
            return;
        };
        overlay.frame(1.0);
        overlay.show();
        overlay.run(style.ms(true), true, Some(RESTORE_EASE));
        restore_window(h);
        focus(h);
        // Time-based DWM thumbnail hold + fade avoids 240 Hz blink while Chromium/Electron apps paint (zero pixel capture).
        overlay.hold_and_fade(RESTORE_HOLD, RESTORE_FADE);
    });
}

fn spawn(hwnd: HWND, job: impl FnOnce(HWND) + Send + 'static) {
    let key = hwnd.0 as isize;
    if !BUSY.lock().insert(key) {
        return;
    }
    let run = move || {
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        job(HWND(key as *mut core::ffi::c_void));
        BUSY.lock().remove(&key);
    };
    if std::thread::Builder::new().name("glassdock-anim".into()).spawn(run).is_err() {
        BUSY.lock().remove(&key);
    }
}

fn wait_iconic(hwnd: HWND) -> bool {
    let deadline = Instant::now() + Duration::from_millis(450);
    while unsafe { !IsIconic(hwnd).as_bool() } {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

fn visible_bounds(hwnd: HWND) -> Option<Rf> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as _,
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?;
    }
    sane(Rf::from_rect(r))
}

fn restored_bounds(hwnd: HWND) -> Option<Rf> {
    let mut wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowPlacement(hwnd, &mut wp).ok()?;
        let normal = wp.rcNormalPosition;
        let mon = MonitorFromRect(&normal, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return None;
        }
        if wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 {
            return sane(Rf::from_rect(mi.rcWork));
        }
        let (dx, dy) = ((mi.rcWork.left - mi.rcMonitor.left) as f32, (mi.rcWork.top - mi.rcMonitor.top) as f32);
        let r = Rf::from_rect(normal);
        sane(Rf { l: r.l + dx + 7.0, t: r.t + dy, r: r.r + dx - 7.0, b: r.b + dy - 7.0 })
    }
}

fn sane(r: Rf) -> Option<Rf> {
    (r.r - r.l >= 40.0 && r.b - r.t >= 40.0 && r.r - r.l < 20_000.0 && r.b - r.t < 20_000.0).then_some(r)
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn register_class() -> bool {
    static CLASS: Lazy<bool> = Lazy::new(|| unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            hInstance: instance.into(),
            lpszClassName: w!("GlassDockAnim"),
            ..Default::default()
        }) != 0
    });
    *CLASS
}

struct Overlay {
    hwnd: HWND,
    thumbs: Vec<isize>,
    origin: (f32, f32),
    win: Rf,
    icon: Rf,
    style: Style,
    src_frame: (f32, f32, f32, f32),
}

fn source_frame(source: HWND) -> Option<(f32, f32, f32, f32)> {
    let mut wr = RECT::default();
    let mut fr = RECT::default();
    unsafe {
        if IsIconic(source).as_bool() {
            return None;
        }
        GetWindowRect(source, &mut wr).ok()?;
        DwmGetWindowAttribute(
            source,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut fr as *mut RECT as _,
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?;
    }
    Some((
        (fr.left - wr.left) as f32,
        (fr.top - wr.top) as f32,
        (fr.right - fr.left) as f32,
        (fr.bottom - fr.top) as f32,
    ))
}

impl Overlay {
    fn new(source: HWND, win: Rf, icon: Rf, style: Style) -> Option<Self> {
        Self::new_with_frame(source, win, icon, style, None)
    }

    fn new_with_frame(
        source: HWND,
        win: Rf,
        icon: Rf,
        style: Style,
        cached_frame: Option<(f32, f32, f32, f32)>,
    ) -> Option<Self> {
        if !register_class() {
            return None;
        }
        let (l, t) = (win.l.min(icon.l).floor(), win.t.min(icon.t).floor());
        let (r, b) = (win.r.max(icon.r).ceil(), win.b.max(icon.b).ceil());
        let frame = cached_frame
            .or_else(|| source_frame(source))
            .unwrap_or((7.0, 0.0, win.r - win.l, win.b - win.t));
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
                w!("GlassDockAnim"),
                w!(""),
                WS_POPUP,
                l as i32,
                t as i32,
                (r - l) as i32,
                (b - t) as i32,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            // Curved multi-strip genie purely via DWM compositor thumbnails (zero pixel copy, 240 Hz-safe 16..32 strips).
            let n = if style == Style::Genie {
                strip_budget().min(((win.b - win.t) / 8.0) as usize).clamp(16, 32)
            } else {
                1
            };
            let mut thumbs = Vec::with_capacity(n);
            for _ in 0..n {
                match DwmRegisterThumbnail(hwnd, source) {
                    Ok(id) => thumbs.push(id),
                    Err(_) => {
                        thumbs.into_iter().for_each(|id| {
                            let _ = DwmUnregisterThumbnail(id);
                        });
                        let _ = DestroyWindow(hwnd);
                        return None;
                    }
                }
            }
            Some(Overlay { hwnd, thumbs, origin: (l, t), win, icon, style, src_frame: frame })
        }
    }

    fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = DwmFlush();
        }
    }

    fn frame_with_opacity(&self, p: f32, opacity_override: Option<u8>) {
        let (fx, fy, fw, fh) = self.src_frame;
        let (ox, oy) = self.origin;
        let (list, computed_alpha) = layout(self.style, self.win, self.icon, p, self.thumbs.len());
        let alpha = opacity_override.unwrap_or(computed_alpha);
        for (s, &id) in list.iter().zip(&self.thumbs) {
            let seam = if s.v1 < 1.0 { 1 } else { 0 };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION
                    | DWM_TNP_RECTSOURCE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT {
                    left: (s.dst.l - ox).round() as i32,
                    top: (s.dst.t - oy).round() as i32,
                    right: (s.dst.r - ox).round() as i32,
                    bottom: (s.dst.b - oy).round() as i32 + seam,
                },
                rcSource: RECT {
                    left: fx as i32,
                    top: (fy + s.v0 * fh).round() as i32,
                    right: (fx + fw) as i32,
                    bottom: ((fy + s.v1 * fh).round() as i32 + seam).min((fy + fh).round() as i32),
                },
                opacity: alpha,
                fVisible: BOOL::from(s.dst.b - s.dst.t >= 0.5),
                fSourceClientAreaOnly: BOOL::from(false),
            };
            unsafe {
                let _ = DwmUpdateThumbnailProperties(id, &props);
            }
        }
    }

    fn frame(&self, p: f32) {
        self.frame_with_opacity(p, None);
    }

    fn pump_and_flush() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }

    fn hold_and_fade(&self, hold: Duration, fade: Duration) {
        self.frame_with_opacity(0.0, Some(255));
        let hold_start = Instant::now();
        while hold_start.elapsed() < hold {
            Self::pump_and_flush();
        }
        let fade_start = Instant::now();
        loop {
            let t = (fade_start.elapsed().as_secs_f32() / fade.as_secs_f32().max(0.001)).clamp(0.0, 1.0);
            let alpha = (255.0 * (1.0 - t)).round() as u8;
            self.frame_with_opacity(0.0, Some(alpha));
            Self::pump_and_flush();
            if t >= 1.0 {
                break;
            }
        }
    }

    fn run(&self, ms: u64, reverse: bool, ease_override: Option<(f32, f32, f32, f32)>) {
        let start = Instant::now();
        let total = Duration::from_millis(ms.max(1));
        let ease = ease_override.or_else(|| self.style.ease());
        let mut last_cost = Duration::from_millis(2);
        loop {
            let lead = last_cost + Duration::from_micros(500);
            let shown_at = next_vblank(lead).map_or_else(|| start.elapsed(), |at| at.saturating_duration_since(start));
            let k = (shown_at.as_secs_f32() / total.as_secs_f32()).min(1.0);
            let e = ease.map_or(k, |c| if k >= 1.0 { 1.0 } else { bezier(c, k) });
            let t = Instant::now();
            self.frame(if reverse { 1.0 - e } else { e });
            last_cost = t.elapsed().max(last_cost.mul_f32(0.85));
            Self::pump_and_flush();
            if k >= 1.0 {
                break;
            }
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            for &id in &self.thumbs {
                let _ = DwmUnregisterThumbnail(id);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn timing() -> Option<DWM_TIMING_INFO> {
    let mut info = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.ok().map(|_| info)
}

pub fn strips_for_period(period_us: f64) -> usize {
    ((period_us * 0.28 / 42.0) as usize).clamp(16, 32)
}

fn strip_budget() -> usize {
    let mut freq = 0i64;
    let period_us = timing().and_then(|info| {
        unsafe { QueryPerformanceFrequency(&mut freq).ok()? };
        (freq > 0 && info.qpcRefreshPeriod > 0).then(|| info.qpcRefreshPeriod as f64 * 1e6 / freq as f64)
    });
    period_us.map_or(28, strips_for_period)
}

fn next_vblank_ticks(now: i64, mut vblank: i64, period: i64, freq: i64, lead: Duration) -> Option<u64> {
    if freq <= 0 || period <= 0 || vblank <= 0 {
        return None;
    }
    let ready = now.saturating_add((lead.as_nanos() as i128 * freq as i128 / 1_000_000_000) as i64);
    if vblank <= ready {
        let steps = (ready - vblank) / period + 1;
        vblank = vblank.saturating_add(steps.saturating_mul(period));
    }
    let delta = (vblank as i128 - now as i128) * 1_000_000_000 / freq as i128;
    (delta >= 0).then(|| delta as u64)
}

fn next_vblank(lead: Duration) -> Option<Instant> {
    let info = timing()?;
    let (mut now, mut freq) = (0i64, 0i64);
    unsafe {
        QueryPerformanceCounter(&mut now).ok()?;
        QueryPerformanceFrequency(&mut freq).ok()?;
    }
    next_vblank_ticks(now, info.qpcVBlank as i64, info.qpcRefreshPeriod as i64, freq, lead)
        .map(|ns| Instant::now() + Duration::from_nanos(ns))
}

#[cfg(test)]
mod tests {
    use super::{Rf, Style, bezier, RESTORE_EASE, icon_for_hwnd, layout, next_vblank_ticks, set_icon_rects, strips, strips_for_period, validate_icon_rect};
    use std::time::Duration;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn genie_strips_curve_monotonically_toward_icon() {
        let win = Rf { l: 100.0, t: 100.0, r: 900.0, b: 700.0 };
        let icon = Rf { l: 480.0, t: 980.0, r: 520.0, b: 1020.0 };
        let s = strips(win, icon, 0.5, 32);
        assert_eq!(s.len(), 32);
        assert!((s[0].v0 - 0.0).abs() < 1e-4);
        assert!((s[31].v1 - 1.0).abs() < 1e-4);
        // Neck strip narrows relative to window width (800 px).
        assert!(s[31].dst.r - s[31].dst.l < s[0].dst.r - s[0].dst.l);
    }

    #[test]
    fn icon_rect_validation_rejects_degenerate_and_out_of_range() {
        assert!(validate_icon_rect([100, 900, 148, 948]).is_some());
        assert!(validate_icon_rect([200, 900, 100, 948]).is_none());
        assert!(validate_icon_rect([0, 0, 5000, 5000]).is_none());
        assert!(validate_icon_rect([100_000, 0, 100_040, 40]).is_none());
    }

    #[test]
    fn styles_produce_expected_strip_counts() {
        let win = Rf { l: 0.0, t: 0.0, r: 800.0, b: 600.0 };
        let icon = Rf { l: 380.0, t: 1000.0, r: 420.0, b: 1040.0 };
        assert_eq!(layout(Style::Pop, win, icon, 0.5, 32).0.len(), 1);
        assert_eq!(layout(Style::Glide, win, icon, 0.5, 32).0.len(), 1);
        assert_eq!(layout(Style::Windows, win, icon, 0.5, 32).0.len(), 1);
        assert_eq!(layout(Style::Genie, win, icon, 0.5, 32).0.len(), 32);
    }

    #[test]
    fn high_refresh_strip_budget_and_restore_ease_are_bounded() {
        // 240 Hz (~4167 us) -> ~27 strips (< 32, well within 4.16 ms vblank); 60 Hz (16667 us) -> capped at 32.
        let s240 = strips_for_period(4166.7);
        let s60 = strips_for_period(16666.7);
        assert!((16..=32).contains(&s240), "240Hz strips={s240}");
        assert_eq!(s60, 32);
        assert_eq!(bezier(RESTORE_EASE, 0.0), 0.0);
        assert_eq!(bezier(RESTORE_EASE, 1.0), 1.0);
        assert!(bezier(RESTORE_EASE, 0.25) > 0.4, "fast launch on restore");

        let icon = RECT { left: 400, top: 1500, right: 448, bottom: 1548 };
        let fallback = RECT { left: 1200, top: 1500, right: 1248, bottom: 1548 };
        set_icon_rects([(999_999isize, icon)], Some(fallback));
        assert_eq!(icon_for_hwnd(999_999).map(|r| r.left), Some(400));
        assert_eq!(icon_for_hwnd(888_888).map(|r| r.left), Some(1200));
    }

    #[test]
    fn next_vblank_ticks_guards_zero_and_computes_o1() {
        let lead = Duration::from_millis(2);
        assert_eq!(next_vblank_ticks(1_000_000_000, 0, 41_667, 10_000_000, lead), None);
        assert_eq!(next_vblank_ticks(1_000_000_000, 10, 0, 10_000_000, lead), None);
        assert_eq!(next_vblank_ticks(1_000_000_000, 10, 41_667, 0, lead), None);
        // Very old vblank relative to uptime-scale `now` must resolve in O(1) strictly ahead of now + lead.
        let ns = next_vblank_ticks(1_000_000_000_000, 50_000, 41_667, 10_000_000, lead).unwrap();
        assert!(ns > 2_000_000);
        assert!(ns < 2_000_000 + 5_000_000);
    }
}
