//! Application settings, stored as one JSON document under kv key `settings`.
//! Every field has a safe default and is validated by `Settings::sanitize()` on both load and update.

use serde::{Deserialize, Serialize};

use super::db::Db;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WorldClock {
    pub label: String,
    pub time_zone: String,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self { label: "NYC".into(), time_zone: "America/New_York".into() }
    }
}

/// Default frost level (0.0 .. 1.0).
pub const DEFAULT_FROST_LEVEL: f64 = 0.2;
/// The dock's distance from its screen edge until the user moves it (`window_manager::EDGE_MARGIN`).
pub const DEFAULT_DOCK_OFFSET: f64 = 10.0;
pub const MAX_DOCK_OFFSET: f64 = 48.0;

/// Current settings document revision for Lucent Safe Edition.
pub const SCHEMA: u32 = 9;

const ALLOWED_THEMES: &[&str] = &[
    "frosted",
    "liquid-glass",
    "matte-glass",
    "white",
    "beige",
    "obsidian",
    "cobalt",
    "purple",
    "teal",
    "frost",
    "rose",
    "orange",
    "cerulean",
    "black",
    "transparent",
];

const ALLOWED_SIZES: &[&str] = &["xs", "compact", "medium", "large"];
const ALLOWED_POSITIONS: &[&str] = &["top", "bottom", "left", "right"];
const ALLOWED_TASKBAR_MODES: &[&str] = &["native", "auto_hide", "completely_hidden"];
const ALLOWED_GLASS_TINTS: &[&str] = &["clear", "azure", "violet", "mint", "smoke", "rose", "amber", "ocean"];
const ALLOWED_LANGUAGES: &[&str] = &["en", "fr", "es", "de", "tr", "ar", "ja", "pt", "it", "ru", "ko", "zh", "nl", "fa"];
const ALLOWED_ANIM_STYLES: &[&str] = &["genie", "pop", "glide", "windows", "none"];
const ALLOWED_ANIM_SPEEDS: &[&str] = &["fast", "normal", "smooth"];

fn is_valid_hex_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub size: String,
    pub position: String,
    pub monitor: Option<String>,
    /// The screen was picked in Settings › Dock: the dock stays there instead of following the cursor.
    pub monitor_pinned: bool,
    pub taskbar_mode: String,
    pub hide_on_fullscreen: bool,
    /// Show the dock only while the desktop (or Lucent Safe Edition itself) is in front.
    pub desktop_only: bool,
    /// While a fullscreen app has the dock hidden, a still cursor at the docked edge for 650 ms peeks the dock.
    pub fullscreen_dwell_reveal: bool,
    /// Slide away when the cursor leaves, reveal at the screen edge.
    pub auto_hide_dock: bool,
    /// Extra dock on every other monitor (off by default in Safe Edition).
    pub dock_all_monitors: bool,
    /// Dock glass tint swatch (CSS / non-DXGI shader palette).
    pub glass_tint: String,
    /// The first-launch Setup Wizard was finished (false only for a fresh install).
    pub has_completed_setup: bool,
    pub simulation: bool,
    pub do_not_disturb: bool,
    /// Launch at Windows sign-in (off by default in Safe Edition).
    pub launch_at_login: bool,
    /// Lower-resource mode (on by default in Safe Edition).
    pub eco_mode: bool,
    pub accent: String,
    /// UI language (English by default in Safe Edition).
    pub language: String,
    /// Frost level: 0.0 .. 1.0.
    pub glass_frost_level: f64,
    /// Clear mode: no bar background, every widget floats in its own capsule.
    pub clear_mode: bool,
    /// Soft glow tinted by the playing track's local SMTC cover art.
    pub music_ambiance: bool,
    /// Capsule bulge under the cursor (WebGL2 non-capture effect).
    pub glass_bulge: bool,
    /// Module Manager: widget modules switched off.
    pub disabled_modules: Vec<String>,
    /// "all" = every app window on the dock; "monitor" = only windows on the dock's monitor.
    pub apps_scope: String,
    /// Dock app icons in this order (app ids).
    pub app_order: Vec<String>,
    /// How many app icons the dock shows (0 = all).
    pub apps_max: u32,
    /// Percent per wheel notch over a dock app icon: 1, 2 or 5.
    pub app_volume_step: u32,
    /// Alt+Space opens Lucent Safe search (off by default).
    pub search_hotkey: bool,
    /// "float" or "reserve".
    pub window_overlap: String,
    /// Distance between the dock and its screen edge, logical px (0 .. 48).
    pub dock_offset: f64,
    /// Full-width bar on top/bottom edges.
    pub full_width: bool,
    /// Border outline around the bar and tiles.
    pub bar_outline: bool,
    /// Clock format: "auto" | "12h" | "24h".
    pub time_format: String,
    /// Safe DWM compositor window minimize/restore animation (opt-in, off by default; zero hooks/pixel capture).
    pub window_animation_enabled: bool,
    /// Animation curve preset: "genie" | "pop" | "glide" | "windows" | "none".
    pub window_animation_style: String,
    /// Animation duration preset: "fast" | "normal" | "smooth".
    pub window_animation_speed: String,
    /// Start button width in square tiles (1 .. 4).
    pub start_button_width: f64,
    /// Dock corner radius in px (8 .. 34).
    pub dock_radius: f64,
    /// Non-capture glass shader refraction multiplier (0.5 .. 2.0).
    pub glass_refraction: f64,
    /// Settings document revision.
    pub schema: u32,
    pub pomodoro_focus_minutes: u32,
    pub pomodoro_break_minutes: u32,
    pub world_clocks: Vec<WorldClock>,
    /// Local offline sunrise/sunset coordinates (no network calls).
    pub sun_latitude: f64,
    pub sun_longitude: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "frosted".into(),
            size: "medium".into(),
            position: "bottom".into(),
            monitor: None,
            monitor_pinned: false,
            taskbar_mode: "native".into(),
            hide_on_fullscreen: true,
            desktop_only: false,
            fullscreen_dwell_reveal: false,
            auto_hide_dock: true,
            dock_all_monitors: false,
            glass_tint: "clear".into(),
            has_completed_setup: false,
            simulation: false,
            do_not_disturb: false,
            launch_at_login: false,
            eco_mode: true,
            accent: "#0A84FF".into(),
            language: "en".into(),
            glass_frost_level: DEFAULT_FROST_LEVEL,
            clear_mode: false,
            music_ambiance: false,
            glass_bulge: true,
            disabled_modules: Vec::new(),
            apps_scope: "all".into(),
            app_order: Vec::new(),
            apps_max: 0,
            app_volume_step: 5,
            search_hotkey: false,
            window_overlap: "float".into(),
            dock_offset: DEFAULT_DOCK_OFFSET,
            full_width: false,
            bar_outline: true,
            time_format: "auto".into(),
            window_animation_enabled: false,
            window_animation_style: "genie".into(),
            window_animation_speed: "normal".into(),
            start_button_width: 1.0,
            dock_radius: 22.0,
            glass_refraction: 1.0,
            schema: SCHEMA,
            pomodoro_focus_minutes: 25,
            pomodoro_break_minutes: 5,
            world_clocks: vec![
                WorldClock { label: "NYC".into(), time_zone: "America/New_York".into() },
                WorldClock { label: "LDN".into(), time_zone: "Europe/London".into() },
                WorldClock { label: "TYO".into(), time_zone: "Asia/Tokyo".into() },
            ],
            sun_latitude: 0.0,
            sun_longitude: 0.0,
        }
    }
}

impl Settings {
    pub fn load(db: &Db) -> Settings {
        let Some(json) = db.kv_get("settings") else { return Settings::default() };
        let (settings, changed) = Settings::parse(&json);
        if changed {
            let _ = settings.save(db);
        }
        settings
    }

    /// Enforce every enum whitelist, numeric clamp, finite float check, and safe string invariant.
    /// Must run on BOTH `Settings::load` (via `parse`) and `commands::update_settings`.
    pub fn sanitize(&mut self) {
        if self.theme == "midnight" {
            self.theme = "obsidian".into();
        }
        if !ALLOWED_THEMES.contains(&self.theme.as_str()) {
            self.theme = "frosted".into();
        }
        if !ALLOWED_SIZES.contains(&self.size.as_str()) {
            self.size = "medium".into();
        }
        if !ALLOWED_POSITIONS.contains(&self.position.as_str()) {
            self.position = "bottom".into();
        }
        if !ALLOWED_TASKBAR_MODES.contains(&self.taskbar_mode.as_str()) {
            self.taskbar_mode = "native".into();
        }
        if !ALLOWED_GLASS_TINTS.contains(&self.glass_tint.as_str()) {
            self.glass_tint = "clear".into();
        }
        let lang_lower = self.language.to_ascii_lowercase();
        if ALLOWED_LANGUAGES.contains(&lang_lower.as_str()) {
            self.language = lang_lower;
        } else {
            self.language = "en".into();
        }
        if !is_valid_hex_color(&self.accent) {
            self.accent = "#0A84FF".into();
        }
        if self.apps_scope != "monitor" {
            self.apps_scope = "all".into();
        }
        if !matches!(self.app_volume_step, 1 | 2 | 5) {
            self.app_volume_step = 5;
        }
        if self.window_overlap != "reserve" {
            self.window_overlap = "float".into();
        }
        if !matches!(self.time_format.as_str(), "auto" | "12h" | "24h") {
            self.time_format = "auto".into();
        }
        if !ALLOWED_ANIM_STYLES.contains(&self.window_animation_style.as_str()) {
            self.window_animation_style = "genie".into();
        }
        if !ALLOWED_ANIM_SPEEDS.contains(&self.window_animation_speed.as_str()) {
            self.window_animation_speed = "normal".into();
        }
        self.monitor.take_if(|m| m.is_empty() || m.len() > 128 || m.chars().any(|c| c.is_control()));

        self.glass_frost_level = if self.glass_frost_level.is_finite() { self.glass_frost_level.clamp(0.0, 1.0) } else { DEFAULT_FROST_LEVEL };
        self.dock_offset = if self.dock_offset.is_finite() { self.dock_offset.clamp(0.0, MAX_DOCK_OFFSET) } else { DEFAULT_DOCK_OFFSET };
        self.start_button_width = if self.start_button_width.is_finite() { self.start_button_width.clamp(1.0, 4.0) } else { 1.0 };
        self.dock_radius = if self.dock_radius.is_finite() { self.dock_radius.clamp(8.0, 34.0) } else { 22.0 };
        self.glass_refraction = if self.glass_refraction.is_finite() { self.glass_refraction.clamp(0.5, 2.0) } else { 1.0 };
        self.sun_latitude = if self.sun_latitude.is_finite() { self.sun_latitude.clamp(-90.0, 90.0) } else { 0.0 };
        self.sun_longitude = if self.sun_longitude.is_finite() { self.sun_longitude.clamp(-180.0, 180.0) } else { 0.0 };

        self.apps_max = self.apps_max.min(64);
        self.pomodoro_focus_minutes = self.pomodoro_focus_minutes.clamp(1, 180);
        self.pomodoro_break_minutes = self.pomodoro_break_minutes.clamp(1, 60);

        self.disabled_modules.retain(|m| {
            !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        });
        self.disabled_modules.truncate(64);

        self.app_order.retain(|a| !a.is_empty() && a.len() <= 260 && !a.chars().any(|c| c.is_control()));
        self.app_order.truncate(256);

        for wc in &mut self.world_clocks {
            wc.label = wc.label.trim().chars().filter(|c| !c.is_control()).take(32).collect();
            wc.time_zone = wc.time_zone.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        }
        self.world_clocks.retain(|wc| !wc.time_zone.is_empty());
        self.world_clocks.truncate(12);

        self.schema = SCHEMA;
    }

    /// Parse a stored document and sanitize it. Returns `(settings, changed)`.
    pub fn parse(json: &str) -> (Settings, bool) {
        let Ok(mut settings) = serde_json::from_str::<Settings>(json) else { return (Settings::default(), false) };
        let before = settings.clone();
        let stored = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("schema").and_then(|s| s.as_u64()))
            .unwrap_or(0) as u32;
        settings.sanitize();
        let changed = stored != SCHEMA || settings != before;
        (settings, changed)
    }

    pub fn save(&self, db: &Db) -> Result<(), String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        db.kv_set("settings", &json).map_err(|e| e.to_string())
    }

    /// The dock's band comes off the work area: "reserve" with a dock that stays on screen.
    pub fn reserves_space(&self) -> bool {
        self.window_overlap == "reserve" && !self.auto_hide_dock
    }

    /// A full-width bar: the setting on a top / bottom dock (side docks stay columns).
    pub fn full_bar(&self) -> bool {
        self.full_width && !matches!(self.position.as_str(), "left" | "right")
    }

    /// The dock's distance from its screen edge, logical px: a full-width bar sits flush with it.
    pub fn edge_offset(&self) -> f64 {
        if self.full_bar() { 0.0 } else { self.dock_offset }
    }

    /// Dock bar height in logical pixels for the size preset.
    pub fn dock_height(&self) -> f64 {
        match self.size.as_str() {
            "xs" => 34.0,
            "compact" => 40.0,
            "large" => 58.0,
            _ => 48.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_FROST_LEVEL, SCHEMA, Settings};

    #[test]
    fn safe_edition_defaults_are_non_invasive() {
        let s = Settings::default();
        assert_eq!(s.taskbar_mode, "native");
        assert!(!s.launch_at_login);
        assert!(!s.dock_all_monitors);
        assert!(s.hide_on_fullscreen);
        assert!(s.auto_hide_dock);
        assert!(s.eco_mode);
        assert!(!s.window_animation_enabled);
        assert_eq!(s.window_animation_style, "genie");
        assert_eq!(s.theme, "frosted");
        assert_eq!(s.language, "en");
        assert_eq!(s.glass_frost_level, DEFAULT_FROST_LEVEL);
        assert_eq!(s.schema, SCHEMA);
    }

    #[test]
    fn sanitize_whitelists_enums_clamps_numbers_and_blocks_traversal() {
        let mut s = Settings {
            theme: "invalid-theme".into(),
            size: "giant".into(),
            position: "diagonal".into(),
            taskbar_mode: "destroy".into(),
            language: "xx".into(),
            window_overlap: "half".into(),
            window_animation_style: "evil".into(),
            window_animation_speed: "warp".into(),
            start_button_width: f64::NAN,
            dock_offset: 999.0,
            dock_radius: -5.0,
            glass_frost_level: f64::INFINITY,
            glass_refraction: 99.0,
            accent: "red; background: url(https://evil)".into(),
            app_volume_step: 99,
            ..Settings::default()
        };
        s.sanitize();
        assert_eq!(s.theme, "frosted");
        assert_eq!(s.size, "medium");
        assert_eq!(s.position, "bottom");
        assert_eq!(s.taskbar_mode, "native");
        assert_eq!(s.language, "en");
        assert_eq!(s.window_overlap, "float");
        assert_eq!(s.window_animation_style, "genie");
        assert_eq!(s.window_animation_speed, "normal");
        assert_eq!(s.start_button_width, 1.0);
        assert_eq!(s.dock_offset, 48.0);
        assert_eq!(s.dock_radius, 8.0);
        assert_eq!(s.glass_frost_level, DEFAULT_FROST_LEVEL);
        assert_eq!(s.glass_refraction, 2.0);
        assert_eq!(s.accent, "#0A84FF");
        assert_eq!(s.app_volume_step, 5);
    }

    #[test]
    fn unknown_removed_fields_are_ignored_on_parse() {
        let raw = r#"{"customCss":"body{background:url(https://evil)}","winKeyMenu":true,"macosWindowAnimation":true,"taskbarMode":"native","schema":9}"#;
        let (s, _) = Settings::parse(raw);
        assert_eq!(s.taskbar_mode, "native");
        assert_eq!(s.theme, "frosted");
        assert!(!s.window_animation_enabled);
    }

    #[test]
    fn size_presets_map_to_dock_heights() {
        let mut s = Settings::default();
        for (size, height) in [("xs", 34.0), ("compact", 40.0), ("medium", 48.0), ("large", 58.0)] {
            s.size = size.into();
            assert_eq!(s.dock_height(), height);
        }
    }
}
