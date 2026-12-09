// Window router: ?window=dock | toast | picker | settings | setup | mini-player
// `dock` lives for the whole session; `toast`, `picker`, `settings` and `setup` are created on demand
// by the backend and destroyed when closed.

import { lazy, Suspense, useEffect } from "react";
import { startHub } from "./engine/DataHub";
import { applyTheme } from "./engine/ThemeEngine";
import { I18nProvider, normalizeLang } from "./i18n";
import { isMiniPlayerDetached, MiniPlayer } from "./widgets/MediaController";
import { useSettings } from "./lib/hooks";
import { ipc, isExtraDock } from "./lib/ipc";
import { installTooltips } from "./lib/tooltips";
import { installActivityTrail, installErrorReporter } from "./lib/reportErrors";

// One chunk per window: each WebView2 renderer parses and keeps only the code it shows.
const DockContainer = lazy(() => import("./components/DockContainer").then((m) => ({ default: m.DockContainer })));
const SettingsModal = lazy(() => import("./components/SettingsModal").then((m) => ({ default: m.SettingsModal })));
const SetupWizard = lazy(() => import("./components/SetupWizard").then((m) => ({ default: m.SetupWizard })));
const ToastOverlay = lazy(() => import("./components/ToastOverlay").then((m) => ({ default: m.ToastOverlay })));
const WidgetPickerModal = lazy(() => import("./components/WidgetPickerModal").then((m) => ({ default: m.WidgetPickerModal })));

export type WindowKind = "dock" | "toast" | "picker" | "settings" | "setup" | "mini-player";

export function currentWindow(): WindowKind {
  const w = new URLSearchParams(window.location.search).get("window");
  if (w === "toast" || w === "picker" || w === "settings" || w === "setup" || w === "mini-player") return w;
  return "dock";
}

function useThemeSync(): void {
  const settings = useSettings();
  useEffect(() => {
    if (settings) applyTheme(settings.theme, settings.size, settings.accent);
    // Eco mode: CSS holds looping decorations still (`html[data-eco]`).
    if (settings) document.documentElement.dataset.eco = String(settings.ecoMode);
  }, [settings]);
}

function DockWindow() {
  const settings = useSettings();
  // Singleton startup tasks run ONLY on the primary dock window, never duplicated on extra docks (`dock-1..N`).
  const needsSetup = !isExtraDock && settings?.hasCompletedSetup === false;
  useEffect(() => {
    if (needsSetup) void ipc.openWindow("setup").catch(() => undefined);
  }, [needsSetup]);
  // The music player was left detached last session: bring its floating window back (primary dock only).
  useEffect(() => {
    if (!isExtraDock && isMiniPlayerDetached()) void ipc.openWindow("mini-player").catch(() => undefined);
  }, []);
  useEffect(() => startHub(), []);
  return <DockContainer />;
}

function PlainWindow(props: { children: React.ReactNode }) {
  useEffect(() => startHub(), []);
  return <>{props.children}</>;
}

function WindowContent({ kind }: { kind: WindowKind }) {
  switch (kind) {
    case "toast":
      return (
        <PlainWindow>
          <ToastOverlay />
        </PlainWindow>
      );
    case "picker":
      return (
        <PlainWindow>
          <WidgetPickerModal />
        </PlainWindow>
      );
    case "settings":
      return (
        <PlainWindow>
          <SettingsModal />
        </PlainWindow>
      );
    case "setup":
      return (
        <PlainWindow>
          <SetupWizard />
        </PlainWindow>
      );
    case "mini-player":
      return (
        <PlainWindow>
          <MiniPlayer />
        </PlainWindow>
      );
    default:
      return <DockWindow />;
  }
}

export default function App() {
  useThemeSync();
  const settings = useSettings();
  const kind = currentWindow();
  useEffect(() => {
    document.documentElement.dataset.window = kind;
    // The backend keeps dock/toast hidden until the page is up.
    if (kind === "dock" || kind === "toast") void ipc.overlayReady().catch(() => {});
    // Native context menu would look foreign in every Lucent window.
    const block = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest("input, textarea")) e.preventDefault();
    };
    window.addEventListener("contextmenu", block);
    const stopTips = kind === "dock" || kind === "toast" ? installTooltips() : undefined;
    const stopErrors = installErrorReporter();
    // Activity trail runs only on primary dock window.
    const stopTrail = kind === "dock" && !isExtraDock ? installActivityTrail() : undefined;
    return () => {
      window.removeEventListener("contextmenu", block);
      stopTips?.();
      stopErrors();
      stopTrail?.();
    };
  }, [kind]);

  return (
    <I18nProvider lang={normalizeLang(settings?.language)}>
      <Suspense fallback={null}>
        <WindowContent kind={kind} />
      </Suspense>
    </I18nProvider>
  );
}
