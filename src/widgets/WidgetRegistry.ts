// Single source of truth for every widget: metadata, allowed spans, category and component.

import {
  AppWindow,
  BatteryFull,
  CalendarDays,
  GanttChart,
  Mic,
  Sunrise,
  ListOrdered,
  Clock,
  Cpu,
  Gpu,
  FolderOpen,
  Globe,
  HardDrive,
  Keyboard,
  ListTodo,
  MemoryStick,
  Music,
  Network,
  Search,
  StickyNote,
  Thermometer,
  Timer,
  ToggleRight,
  Watch,
  SunMedium,
  Volume2,
  ChevronUp,
  Usb,
  Layers,
} from "lucide-react";
import type { I18n } from "../i18n";
import { smartFilter } from "../lib/smartSearch";
import type { Capability, LayoutItem, Span, WidgetCategory, WidgetDefinition } from "../types/lucent";
import { CalendarWidget } from "./CalendarWidget";
import { MediaController } from "./MediaController";
import { PinnedRunningApps } from "./PinnedRunningApps";
import {
  BatteryWidget,
  CpuWidget,
  GpuWidget,
  TopCpuWidget,
  TopRamWidget,
  KeyboardLayoutWidget,
  NetworkWidget,
  QuickTogglesWidget,
  RamWidget,
  StorageWidget,
  TempWidget,
} from "./SystemWidgets";
import {
  ClockWidget,
  PomodoroWidget,
  QuickFoldersWidget,
  QuickNotesWidget,
  StopwatchWidget,
  TodosWidget,
  WorldClocksWidget,
} from "./UtilityWidgets";
import { SearchWidget } from "./SearchWidget";
import { VolumeWidget } from "./VolumeWidget";
import { HiddenTrayButton } from "./HiddenTrayButton";
import { BrightnessWidget } from "./BrightnessWidget";
import { MicrophoneWidget } from "./ActivityWidgets";
import { DayTimelineWidget, SunWidget } from "./DayWidgets";
import { UsbEjectWidget } from "./UsbEjectWidget";
import { DesktopsWidget } from "./WorkspaceWidgets";

const S1: Span[] = ["1x1"];
const S12: Span[] = ["1x1", "2x1"];
const S123: Span[] = ["1x1", "2x1", "3x1"];
const S23: Span[] = ["2x1", "3x1"];

/** What each module reads or changes (Settings > Modules badges). Absent = local display only. */
const CAPABILITIES: Record<string, Capability[]> = {
  apps: ["system:windows", "fs:read"],
  media: ["system:audio"],
  calendar: ["fs:appdata"],
  todos: ["fs:appdata"],
  "day-timeline": ["fs:appdata"],
  notes: ["fs:appdata"],
  "quick-toggles": ["system:network", "system:devices"],
  network: ["system:network"],
  mic: ["system:audio", "system:devices"],
  battery: ["system:power"],
  "hidden-tray": ["system:windows"],
  usb: ["system:devices"],
  brightness: ["system:display"],
  volume: ["system:audio"],
  search: ["system:windows", "fs:read", "system:power"],
  folders: ["fs:read"],
  desktops: ["system:windows"],
};

const BASE_WIDGETS: Omit<WidgetDefinition, "capabilities">[] = [
  { id: "apps", name: "Pinned & Running Apps", description: "Taskbar pins and open windows with focus dots", category: "Apps", sizes: ["auto"], defaultSize: "auto", icon: AppWindow, keywords: ["taskbar", "windows", "launcher", "pinned"], component: PinnedRunningApps },

  { id: "media", name: "Now Playing", description: "Album art and playback controls for any app", category: "Media", sizes: S123, defaultSize: "2x1", icon: Music, keywords: ["music", "spotify", "smtc", "player"], component: MediaController },

  { id: "calendar", name: "Calendar", description: "Local agenda and live countdown saved offline", category: "Productivity", sizes: S123, defaultSize: "2x1", icon: CalendarDays, keywords: ["agenda", "events", "meetings", "calendar"], component: CalendarWidget },
  { id: "pomodoro", name: "Pomodoro", description: "25-minute focus rounds with breaks", category: "Productivity", sizes: S12, defaultSize: "2x1", icon: Timer, keywords: ["focus", "timer"], component: PomodoroWidget },
  { id: "todos", name: "Todos", description: "Checkable tasks saved locally", category: "Productivity", sizes: S123, defaultSize: "2x1", icon: ListTodo, keywords: ["tasks", "checklist"], component: TodosWidget },
  { id: "day-timeline", name: "Day Timeline", description: "Today's local events on a line, with a marker for now", category: "Productivity", sizes: S23, defaultSize: "3x1", icon: GanttChart, keywords: ["agenda", "schedule", "today"], component: DayTimelineWidget },
  { id: "notes", name: "Quick Notes", description: "Popover scratchpad saved as you type", category: "Productivity", sizes: S12, defaultSize: "1x1", icon: StickyNote, keywords: ["scratchpad", "memo"], component: QuickNotesWidget },

  { id: "quick-toggles", name: "Quick Toggles", description: "Wi-Fi, Bluetooth, Hotspot and Focus", category: "System", sizes: S23, defaultSize: "2x1", icon: ToggleRight, keywords: ["wifi", "bluetooth", "hotspot", "dnd", "radio"], component: QuickTogglesWidget },
  { id: "cpu", name: "CPU", description: "Processor load sparkline", category: "System", sizes: S123, defaultSize: "1x1", icon: Cpu, keywords: ["processor", "load"], component: CpuWidget },
  { id: "ram", name: "Memory", description: "RAM in use", category: "System", sizes: S123, defaultSize: "1x1", icon: MemoryStick, keywords: ["ram", "memory"], component: RamWidget },
  { id: "mic", name: "Microphone", description: "Mute switch, live level and which app is listening", category: "System", sizes: S12, defaultSize: "2x1", icon: Mic, keywords: ["microphone", "micro", "mute", "call"], component: MicrophoneWidget },
  { id: "top-cpu", name: "Top CPU", description: "The apps using the most processor right now", category: "System", sizes: S23, defaultSize: "2x1", icon: ListOrdered, keywords: ["processes", "task manager"], component: TopCpuWidget },
  { id: "top-ram", name: "Top RAM", description: "The apps using the most memory right now", category: "System", sizes: S23, defaultSize: "2x1", icon: ListOrdered, keywords: ["processes", "memory"], component: TopRamWidget },
  { id: "gpu", name: "GPU", description: "Graphics load and video memory", category: "System", sizes: S123, defaultSize: "1x1", icon: Gpu, keywords: ["graphics", "vram", "video"], component: GpuWidget },
  { id: "cpu-temp", name: "CPU Temp", description: "Thermal zone temperature", category: "System", sizes: S123, defaultSize: "1x1", icon: Thermometer, keywords: ["temperature", "thermal"], component: TempWidget },
  { id: "network", name: "Network", description: "Upload and download throughput", category: "System", sizes: S123, defaultSize: "2x1", icon: Network, keywords: ["bandwidth", "speed", "traffic"], component: NetworkWidget },
  { id: "battery", name: "Battery", description: "Charge level and charging state", category: "System", sizes: S12, defaultSize: "1x1", icon: BatteryFull, keywords: ["power", "charge"], component: BatteryWidget },
  { id: "storage", name: "Free Storage", description: "Free space on the system drive", category: "System", sizes: S12, defaultSize: "1x1", icon: HardDrive, keywords: ["disk", "space", "drive"], component: StorageWidget },
  { id: "hidden-tray", name: "Hidden Icons", description: "The ^ chevron: background tray apps in a popup", category: "System", sizes: ["auto"], defaultSize: "auto", icon: ChevronUp, keywords: ["tray", "notification area", "systray", "background"], component: HiddenTrayButton },
  { id: "usb", name: "USB Eject", description: "Removable and external drives with one-click safe removal", category: "System", sizes: ["auto"], defaultSize: "auto", icon: Usb, keywords: ["usb", "eject", "drive", "safely remove"], component: UsbEjectWidget },
  { id: "brightness", name: "Brightness", description: "Screen brightness: laptop panel and DDC/CI monitors", category: "System", sizes: S12, defaultSize: "1x1", icon: SunMedium, keywords: ["brightness", "screen", "display", "monitor", "ddc", "backlight"], component: BrightnessWidget },
  { id: "volume", name: "Volume", description: "System volume, mute and output device", category: "System", sizes: S12, defaultSize: "1x1", icon: Volume2, keywords: ["sound", "audio", "speaker", "mute"], component: VolumeWidget },
  { id: "keyboard", name: "Keyboard Layout", description: "Active input language (ENG / FRA)", category: "System", sizes: S1, defaultSize: "1x1", icon: Keyboard, keywords: ["language", "input", "ime"], component: KeyboardLayoutWidget },

  { id: "clock", name: "Clock", description: "Local time and date", category: "Utilities", sizes: S12, defaultSize: "1x1", icon: Clock, keywords: ["time", "date"], component: ClockWidget },
  { id: "search", name: "Search", description: "Search apps, windows, folders, settings, and calculator", category: "Utilities", sizes: S123, defaultSize: "2x1", icon: Search, keywords: ["launcher", "start", "find", "calculator"], component: SearchWidget },
  { id: "world-clocks", name: "World Clocks", description: "NYC, LDN, TYO analog + digital", category: "Utilities", sizes: S123, defaultSize: "3x1", icon: Globe, keywords: ["time zones", "clocks"], component: WorldClocksWidget },
  { id: "sun", name: "Sunrise & Sunset", description: "Computed locally on this PC", category: "Utilities", sizes: S123, defaultSize: "2x1", icon: Sunrise, keywords: ["sun", "sunrise", "sunset", "daylight"], component: SunWidget },
  { id: "folders", name: "Quick Folders", description: "Downloads, Screenshots, Recent, Recycle Bin", category: "Utilities", sizes: S123, defaultSize: "2x1", icon: FolderOpen, keywords: ["explorer", "files", "downloads"], component: QuickFoldersWidget },
  { id: "stopwatch", name: "Stopwatch", description: "Start, pause and reset", category: "Utilities", sizes: S12, defaultSize: "1x1", icon: Watch, keywords: ["timer", "lap"], component: StopwatchWidget },
  { id: "desktops", name: "Virtual Desktops", description: "Task View desktops: click a dot to switch, wheel to move, add one", category: "System", sizes: S123, defaultSize: "2x1", icon: Layers, keywords: ["task view", "workspaces", "desktop"], component: DesktopsWidget },
];

export const WIDGETS: WidgetDefinition[] = BASE_WIDGETS.map((w) => ({ ...w, capabilities: CAPABILITIES[w.id] ?? [] }));

export const CATEGORIES: WidgetCategory[] = ["Apps", "Media", "Productivity", "System", "Utilities"];

const BY_ID = new Map(WIDGETS.map((w) => [w.id, w]));

export function getWidget(id: string): WidgetDefinition | undefined {
  return BY_ID.get(id);
}

/** Localized display name; the registry's English `name` is the fallback. */
export function widgetName(def: WidgetDefinition, i18n: I18n): string {
  return i18n.td(`widget.${def.id}.name`, def.name);
}

export function widgetDescription(def: WidgetDefinition, i18n: I18n): string {
  return i18n.td(`widget.${def.id}.desc`, def.description);
}

export function categoryLabel(category: WidgetCategory | "All", i18n: I18n): string {
  return i18n.td(`category.${category}`, category);
}

/** Case- and accent-insensitive ("meteo" finds "Météo"). */
/** Matches the localized name / description / category as well as the English ones and keywords. */
export function searchWidgets(query: string, category: WidgetCategory | "All", i18n: I18n, disabled: readonly string[] = []): WidgetDefinition[] {
  const inCategory = WIDGETS.filter((w) => (category === "All" || w.category === category) && !disabled.includes(w.id));
  if (!query.trim()) return inCategory;
  // Synonyms, typos, any word order (lib/smartSearch); English names / keywords always searchable too.
  return smartFilter(inCategory, query, (w) => [widgetName(w, i18n), widgetDescription(w, i18n), categoryLabel(w.category, i18n), w.name, w.description, w.category, ...w.keywords]);
}

export function newInstance(widgetId: string, span?: Span): LayoutItem {
  const def = getWidget(widgetId);
  return {
    instanceId: `${widgetId}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    widgetId,
    span: span && def?.sizes.includes(span) ? span : def?.defaultSize ?? "1x1",
  };
}

export const DEFAULT_LAYOUT: LayoutItem[] = [
  { instanceId: "apps-default", widgetId: "apps", span: "auto" },
  { instanceId: "search-default", widgetId: "search", span: "2x1" },
  { instanceId: "media-default", widgetId: "media", span: "2x1" },
  { instanceId: "calendar-default", widgetId: "calendar", span: "2x1" },
  { instanceId: "cpu-default", widgetId: "cpu", span: "1x1" },
  { instanceId: "volume-default", widgetId: "volume", span: "1x1" },
  { instanceId: "hidden-tray-default", widgetId: "hidden-tray", span: "auto" },
  { instanceId: "clock-default", widgetId: "clock", span: "1x1" },
];

/** Drop unknown widgets / invalid spans from a stored layout. */
export function sanitizeLayout(items: LayoutItem[] | null | undefined): LayoutItem[] {
  if (!Array.isArray(items)) return DEFAULT_LAYOUT;
  const seen = new Set<string>();
  const out: LayoutItem[] = [];
  for (const item of items) {
    const def = item && getWidget(item.widgetId);
    if (!def || !item.instanceId || seen.has(item.instanceId)) continue;
    seen.add(item.instanceId);
    out.push({ ...item, span: def.sizes.includes(item.span) ? item.span : def.defaultSize });
  }
  return out;
}
