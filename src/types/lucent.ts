// Shared TypeScript contracts between the Rust backend and every Lucent Safe Edition window.

import type { ComponentType } from "react";
import type { LucideIcon } from "lucide-react";

// ---------------------------------------------------------------- themes & sizes

/** Non-DXGI themes: frosted default, matte app-icon colours, white, black, and transparent. */
export type ThemeId =
  | "frosted" | "liquid-glass" | "matte-glass" | "white" | "beige" | "black"
  | "obsidian" | "cobalt" | "purple" | "teal" | "frost" | "rose" | "orange" | "cerulean"
  /** Fully transparent: no fill on the bar or its pills, only a hairline; icons and text sit on the wallpaper. */
  | "transparent";
/** Extra small · Small (`compact`, its historic id) · Medium · Large. */
export type SizePreset = "xs" | "compact" | "medium" | "large";
export type DockPosition = "bottom" | "top" | "left" | "right";
export type TaskbarMode = "native" | "auto_hide" | "completely_hidden";
export type Language = "fr" | "en" | "es" | "ar" | "de" | "tr" | "ja" | "pt" | "it" | "ru" | "ko" | "zh" | "nl" | "fa";
export type GlassTint = "clear" | "azure" | "violet" | "mint" | "smoke" | "rose" | "amber" | "ocean";

export interface ThemeTokens {
  id: ThemeId;
  scheme: "dark" | "light";
  surface: string;
  border: string;
  card: string;
  /** Hairline drawn inside every widget card. */
  cardBorder: string;
  cardHover: string;
  text: string;
  muted: string;
  faint: string;
  track: string;
  backdrop: string;
  menu: string;
  shadow: string;
  usesGlassShader: boolean;
}

export interface SizeTokens {
  id: SizePreset;
  height: number;
  /** Vertical capsule padding (card height = height − 2 × padding). */
  padding: number;
  /** Horizontal capsule padding (along the bar). */
  padX: number;
  gap: number;
  unit: number;
  radius: number;
  cardRadius: number;
  icon: number;
  font: number;
  small: number;
  large: number;
}

// ---------------------------------------------------------------- settings (mirrors storage/settings.rs)

export interface WorldClock {
  label: string;
  timeZone: string;
}

export interface Settings {
  theme: ThemeId;
  size: SizePreset;
  position: DockPosition;
  monitor: string | null;
  /** Picked in Settings › Dock: the dock stays on `monitor` instead of following the cursor to other screens. */
  monitorPinned: boolean;
  taskbarMode: TaskbarMode;
  hideOnFullscreen: boolean;
  /** Show the dock only while the desktop is in front (hidden over every app window). */
  desktopOnly?: boolean;
  /** Over a fullscreen app, a still cursor resting 650 ms at the docked edge peeks the dock (off by default). */
  fullscreenDwellReveal: boolean;
  dockAllMonitors: boolean;
  /** Slides away when the cursor leaves, back at the screen edge. */
  autoHideDock: boolean;
  /** Dock glass tint (shader ambient palette); cover-art colours take over while Ambiance Musique plays. */
  glassTint: GlassTint;
  /** First-launch Setup Wizard finished (false only on a fresh install). */
  hasCompletedSetup: boolean;
  doNotDisturb: boolean;
  launchAtLogin: boolean;
  /** Eco mode: slower hardware sampling and paused looping decorations. */
  ecoMode: boolean;
  accent: string;
  language: Language;
  /** Frosted surface diffusion level (0..1) for non-capture frosted themes. */
  glassFrostLevel: number;
  /** Mode Clear: no bar background, each widget floats in its own capsule. */
  clearMode: boolean;
  /** Ambiance Musique: soft glow tinted by the playing track's cover art. */
  musicAmbiance: boolean;
  /** Bulge effect: the capsule swells under the cursor (WebGL2 non-capture shader). */
  glassBulge: boolean;
  /** Module Manager: widget modules switched off (hidden from the dock and the picker; layout kept). */
  disabledModules: string[];
  /** "all" = every app window on the dock; "monitor" = only windows on the dock's monitor. */
  appsScope: "all" | "monitor";
  /** Dock app icons in this order (app ids); the others follow in their usual order. */
  appOrder: string[];
  /** How many app icons the dock shows (0 = all). */
  appsMax: number;
  /** Percent per wheel notch over a dock app icon: 1, 2 or 5. */
  appVolumeStep: number;
  /** Alt+Space opens Lucent search (off by default: Windows' window menu and PowerToys Run use it). */
  searchHotkey: boolean;
  /** "float": windows go under the dock; "reserve": maximized windows stop above it (never with auto-hide). */
  windowOverlap: "float" | "reserve";
  /** Distance between the dock and its screen edge, logical px (0..48). */
  dockOffset: number;
  /** Top / bottom dock spans the whole screen edge with square corners, flush with it, like the Windows taskbar. */
  fullWidth: boolean;
  /** Bar outline: border, inner lip, tile rings and rim on the bar (on by default). */
  barOutline: boolean;
  /** Clock format: "auto" follows the language, "12h" / "24h" in any language. */
  timeFormat: "auto" | "12h" | "24h";
  /** Start button width in square tiles (1..4), dragged from its edge. */
  startButtonWidth: number;
  /** Dock corner radius in px; cards stay concentric (radius − padding). */
  dockRadius: number;
  pomodoroFocusMinutes: number;
  pomodoroBreakMinutes: number;
  worldClocks: WorldClock[];
  windowAnimationEnabled: boolean;
  windowAnimationStyle: WindowAnimationStyle;
  windowAnimationSpeed: WindowAnimationSpeed;
  glassRefraction?: number;
  sunLatitude?: number;
  sunLongitude?: number;
}

export type WindowAnimationStyle = "genie" | "pop" | "glide" | "windows" | "none";
export type WindowAnimationSpeed = "fast" | "normal" | "smooth";

export interface WallpaperInfo {
  hasImage: boolean;
  mime: string;
  hash: string;
  fallbackRgb: [number, number, number];
  monitorRect: [number, number, number, number];
  windowRect: [number, number, number, number];
  style: string;
}

export const DEFAULT_SETTINGS: Settings = {
  theme: "frosted",
  size: "medium",
  position: "bottom",
  monitor: null,
  monitorPinned: false,
  taskbarMode: "native",
  hideOnFullscreen: true,
  desktopOnly: false,
  fullscreenDwellReveal: false,
  dockAllMonitors: false,
  autoHideDock: true,
  glassTint: "clear",
  hasCompletedSetup: false,
  doNotDisturb: false,
  launchAtLogin: false,
  ecoMode: true,
  accent: "#0A84FF",
  language: "en",
  glassFrostLevel: 0.2,
  clearMode: false,
  musicAmbiance: false,
  glassBulge: true,
  disabledModules: [],
  appsScope: "all",
  appOrder: [],
  appsMax: 0,
  appVolumeStep: 5,
  searchHotkey: false,
  windowOverlap: "float",
  dockOffset: 10,
  fullWidth: false,
  barOutline: true,
  timeFormat: "auto",
  startButtonWidth: 1,
  dockRadius: 22,
  pomodoroFocusMinutes: 25,
  pomodoroBreakMinutes: 5,
  worldClocks: [
    { label: "NYC", timeZone: "America/New_York" },
    { label: "LDN", timeZone: "Europe/London" },
    { label: "TYO", timeZone: "Asia/Tokyo" },
  ],
  windowAnimationEnabled: false,
  windowAnimationStyle: "genie",
  windowAnimationSpeed: "normal",
  glassRefraction: 1,
};

export interface DockLayout {
  position: DockPosition;
  dockHeight: number;
  popoverSpace: number;
  edgeMargin: number;
  scaleFactor: number;
  monitorName: string | null;
}

// ---------------------------------------------------------------- widgets

export type Span = "1x1" | "2x1" | "3x1" | "auto";

export type WidgetCategory =
  | "Apps"
  | "Media"
  | "Productivity"
  | "System"
  | "Utilities";

export interface LayoutItem {
  instanceId: string;
  widgetId: string;
  span: Span;
}

export interface WidgetProps {
  instance: LayoutItem;
  span: Span;
  preview?: boolean;
}

export interface WidgetDefinition {
  id: string;
  name: string;
  description: string;
  category: WidgetCategory;
  sizes: Span[];
  defaultSize: Span;
  icon: LucideIcon;
  keywords: string[];
  /** What the module reads or changes on this PC (Module Manager badges). */
  capabilities?: Capability[];
  component: ComponentType<WidgetProps>;
}

/** Module capability badges (Settings › Modules). */
export type Capability =
  | "system:audio"
  | "system:display"
  | "system:power"
  | "system:windows"
  | "system:network"
  | "system:devices"
  | "fs:read"
  | "fs:appdata";

// ---------------------------------------------------------------- local calendar

export interface CalendarEvent {
  uid: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  location: string | null;
  url: string | null;
  calendar: string | null;
  local?: boolean;
}

// ---------------------------------------------------------------- native data

export interface AppWindow {
  hwnd: number;
  title: string;
  isMinimized: boolean;
  isActive: boolean;
}

export interface AppEntry {
  id: string;
  name: string;
  exePath: string | null;
  iconKey: string;
  pinnedPath: string | null;
  /** What Open / New window / Pin launch: the pin, the exe, or a web app's Start entry. */
  launchPath: string | null;
  windows: AppWindow[];
  isActive: boolean;
}

/** Taskbar-style hover preview of one app window. */
export interface WindowPreview {
  hwnd: number;
  title: string;
  isMinimized: boolean;
  isActive: boolean;
  /** PNG data URL; null when minimized or using DWM live thumbnail / title-only mode. */
  thumbnail: string | null;
}

export interface AudioDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

/** Default playback endpoint (WASAPI), pushed as "audio:state" on every change. */
export interface AudioState {
  available: boolean;
  /** 0–100 */
  volume: number;
  muted: boolean;
  deviceId: string;
  deviceName: string;
  devices: AudioDevice[];
}

/** One app in the per-app volume mixer (all of its WASAPI sessions). */
export interface AppAudio {
  pid: number;
  pids: number[];
  exe: string;
  /** Empty for the system-sounds session. */
  name: string;
  iconKey: string;
  isSystem: boolean;
  active: boolean;
  volume: number;
  muted: boolean;
}

/** A notification-area (tray) app, forwarded to its real tray icon on click. */
export interface TrayIcon {
  id: string;
  name: string;
  exe: string;
  /** PNG data URL. */
  iconPng: string | null;
  isHiddenOverflow: boolean;
  /** Lucent's own entry: the dock handles Open / Settings / Quit itself. */
  isSelf: boolean;
}

export type TrayAction = "open" | "settings" | "quit";

export type TrayOutcome = "focused" | "invoked" | "launched" | "shown" | "closed" | "terminated" | "stillOpen";

/** A local path typed in the launcher, or one of its completions. */
export interface PathHit {
  path: string;
  name: string;
  isDir: boolean;
  /** The typed path itself (not a completion). */
  exact: boolean;
}

/** A display whose brightness can be changed (WMI panel or DDC/CI monitor). */
export interface BrightnessDisplay {
  id: string;
  name: string;
  internal: boolean;
  percent: number;
}

/** Integrated launcher result (Start Menu / Desktop / packaged Store apps / App Paths). */
export interface AppHit {
  name: string;
  /** .lnk / .url / .exe / `shell:AppsFolder\<AUMID>`, also the icon key. */
  path: string;
  kind: "shortcut" | "packaged" | "app";
  folder: string | null;
}

export interface MediaState {
  available: boolean;
  title: string;
  artist: string;
  album: string;
  status: "Playing" | "Paused" | "Stopped" | "Closed" | "Opened" | "Changing" | "Unknown" | "";
  sourceApp: string;
  isLiner: boolean;
  thumbnail: string | null;
  canNext: boolean;
  canPrevious: boolean;
  /** Seek bar: 0 when the player reports no timeline. `positionMs` was true at `positionAt` (Unix ms). */
  durationMs: number;
  positionMs: number;
  positionAt: number;
  canSeek: boolean;
}

/** Microphone widget (`mic_state`). */
export interface MicState {
  available: boolean;
  name: string;
  muted: boolean;
  volume: number;
  /** Peak 0..1, non-zero only while some app is capturing. */
  level: number;
  /** Apps capturing right now. */
  inUse: string[];
}

/** Top CPU / Top RAM tiles (`top_processes`). */
export interface TopProcesses {
  cpu: { name: string; percent: number; processes: number }[];
  memory: { name: string; bytes: number; processes: number }[];
}

/** Sunrise / sunset (`sun_times`), Unix ms; null in polar night / midnight sun. */
export interface SunDay {
  sunrise: number | null;
  sunset: number | null;
  solarNoon: number;
  polar: "day" | "night" | "";
}
export interface SunTimes {
  today: SunDay;
  tomorrow: SunDay;
}

/** A removable or external USB drive (`usb_drives`); `id` is the device to eject. */
export interface UsbDrive {
  id: string;
  letter: string;
  label: string;
  freeBytes: number;
  totalBytes: number;
}

/** System monitor flyout snapshot (`system_details`). */
export interface SystemDetails {
  cores: number[];
  topMemory: { name: string; bytes: number; processes: number }[];
  drives: { root: string; freeGb: number; totalGb: number }[];
  gpuName: string | null;
}

export interface RadioStatus {
  wifi: boolean | null;
  bluetooth: boolean | null;
  hotspot: boolean | null;
}

/** One installed keyboard (Keyboard tile list). `hkl` goes back as is to `setKeyboardLayout`. */
export interface KeyboardLayoutEntry {
  hkl: number;
  /** ISO 639-2, uppercased ("ENG"). */
  code: string;
  /** The language in its own words ("English (United States)"). */
  name: string;
  /** The foreground app types with it. */
  active: boolean;
}

export interface TelemetrySample {
  ts: number;
  cpuPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  ramPercent: number;
  cpuTempC: number | null;
  netUpBps: number;
  netDownBps: number;
  hasBattery: boolean;
  batteryPercent: number | null;
  charging: boolean;
  diskFreeGb: number;
  diskTotalGb: number;
  keyboardLayout: string;
  radios: RadioStatus;
  /** Interface carrying the default route. */
  networkType: "ethernet" | "wifi" | "disconnected";
  /** Friendly adapter name ("Ethernet", "Wi-Fi 2"…) when connected. */
  networkAdapter: string | null;
  /** Busiest GPU engine (Task Manager's GPU figure); null without GPU counters. */
  gpuPercent: number | null;
  vramUsedGb: number | null;
  vramTotalGb: number | null;
}

export interface Todo {
  id: number;
  listId: string;
  text: string;
  done: boolean;
  position: number;
  createdAt: number;
}

// ---------------------------------------------------------------- toasts & events

export type ToastAction =
  | { kind: "window"; label: "settings" | "picker" }
  | { kind: "dismiss" };

export interface ToastSpec {
  id: string;
  title: string;
  subtitle?: string;
  kind?: "calendar" | "system";
  actionLabel?: string;
  action?: ToastAction;
  secondaryLabel?: string;
  secondaryAction?: ToastAction;
  durationMs?: number;
}

// ---------------------------------------------------------------- quick settings lists, desktops

export interface WifiNetwork {
  ssid: string;
  /** 0..100 */
  signal: number;
  secured: boolean;
  connected: boolean;
  /** Windows has a saved profile: one click connects. */
  saved: boolean;
}

export interface BtDevice {
  id: string;
  name: string;
  kind: "audio" | "mouse" | "keyboard" | "phone" | "controller" | "computer" | "other";
  connected: boolean;
  /** false = seen nearby, not paired yet. */
  paired: boolean;
}

export interface Desktops {
  /** Task View order; "" = unnamed. */
  names: string[];
  current: number;
}
