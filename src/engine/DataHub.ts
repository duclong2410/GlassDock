// Window-local reactive store fed by backend events, bridged onto the EventBus.

import { useSyncExternalStore } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { bus } from "./EventBus";
import { ipc, isExtraDock, subscribe } from "../lib/ipc";
import { setTimeFormat } from "../lib/format";
import { normalizeLang, setActiveLang } from "../i18n";
import type {
  DockLayout,
  DockPosition,
  MediaState,
  Settings,
  TelemetrySample,
} from "../types/lucent";

export const EMPTY_MEDIA: MediaState = {
  available: false,
  title: "",
  artist: "",
  album: "",
  status: "",
  sourceApp: "",
  isLiner: false,
  thumbnail: null,
  canNext: false,
  canPrevious: false,
  durationMs: 0,
  positionMs: 0,
  positionAt: 0,
  canSeek: false,
};

export interface HubState {
  settings: Settings | null;
  telemetry: TelemetrySample[];
  media: MediaState;
  dockLayout: DockLayout | null;
  position: DockPosition;
  fullscreen: boolean;
}

const TELEMETRY_HISTORY = 60;

let state: HubState = {
  settings: null,
  telemetry: [],
  media: EMPTY_MEDIA,
  dockLayout: null,
  position: "bottom",
  fullscreen: false,
};

const listeners = new Set<() => void>();

export function getHub(): HubState {
  return state;
}

export function setHub(patch: Partial<HubState>): void {
  // Formatters and non-React code follow the language as soon as settings arrive.
  if (patch.settings) {
    setTimeFormat(patch.settings.timeFormat);
    setActiveLang(normalizeLang(patch.settings.language));
  }
  state = { ...state, ...patch };
  for (const l of Array.from(listeners)) l();
}

function subscribeHub(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useHub<T>(selector: (s: HubState) => T): T {
  return useSyncExternalStore(subscribeHub, () => selector(state));
}

/** Wire this window to the backend. */
export function startHub(): () => void {
  const cleanups: Array<() => void> = [];

  void ipc.getSettings().then((settings) => setHub({ settings, position: settings.position }));
  void ipc.mediaState().then((media) => {
    setHub({ media });
    bus.emit("media:state", media);
  });

  cleanups.push(subscribe("settings:changed", (settings) => setHub({ settings, position: settings.position })));
  cleanups.push(
    subscribe("telemetry:sample", (sample) => {
      // Hidden behind a fullscreen app: keep the bus fed but skip the 1 Hz widget re-render.
      if (state.fullscreen) {
        state = { ...state, telemetry: [...state.telemetry, sample].slice(-TELEMETRY_HISTORY) };
        bus.emit("telemetry:sample", sample);
        return;
      }
      const telemetry = [...state.telemetry, sample].slice(-TELEMETRY_HISTORY);
      setHub({ telemetry });
      bus.emit("telemetry:sample", sample);
    }),
  );
  cleanups.push(
    subscribe("media:state", ({ coverKept, ...incoming }) => {
      // The backend leaves an unchanged cover out of the event: keep the one already here.
      const media = coverKept ? { ...incoming, thumbnail: state.media.thumbnail } : incoming;
      setHub({ media });
      bus.emit("media:state", media);
    }),
  );
  cleanups.push(
    subscribe("dock:position-changed", (position) => {
      setHub({ position });
      bus.emit("dock:position-changed", position);
    }),
  );
  cleanups.push(subscribe("dock:layout", (dockLayout) => setHub({ dockLayout, position: dockLayout.position })));
  // `fullscreen` in the hub means "dock slid away": a fullscreen app, or auto-hide (dock window only).
  const isDock = new URLSearchParams(window.location.search).get("window") === "dock" && !isExtraDock;
  let fullscreenApp = false;
  let autoHidden = false;
  const applyHidden = () => {
    const fullscreen = fullscreenApp || (isDock && autoHidden);
    if (fullscreen === state.fullscreen) return;
    // Pauses CSS animations (index.css) along with the timers gated on `fullscreen`.
    document.documentElement.dataset.hidden = String(fullscreen);
    setHub({ fullscreen });
  };
  cleanups.push(
    subscribe("dock:fullscreen", (v) => {
      // An extra dock is hidden by the backend for a fullscreen app on its own screen only.
      if (isExtraDock) return;
      fullscreenApp = v;
      applyHidden();
    }),
  );
  cleanups.push(
    subscribe("dock:autohide", (v) => {
      autoHidden = v;
      applyHidden();
    }),
  );
  if (isExtraDock) {
    const label = getCurrentWindow().label;
    cleanups.push(
      subscribe("dock:autohide-extra", ([l, v]) => {
        if (l !== label) return;
        fullscreenApp = v;
        applyHidden();
      }),
    );
  }

  return () => cleanups.forEach((c) => c());
}
