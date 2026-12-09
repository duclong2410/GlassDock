import { createContext, useContext, useEffect, useState } from "react";
import { getHub, setHub, useHub } from "../engine/DataHub";
import { SAMPLE_CALENDAR_EVENTS, SAMPLE_MEDIA, sampleTelemetry } from "../widgets/samples";
import { ipc, subscribe } from "./ipc";
import type { CalendarEvent, MediaState, Settings, TelemetrySample } from "../types/lucent";

/** True inside the widget picker: hooks fall back to sample data so previews are never empty. */
export const PreviewContext = createContext(false);

export function usePreview(): boolean {
  return useContext(PreviewContext);
}

/**
 * Wall clock that re-renders every `intervalMs` (0 = frozen: a stopped timer needs no ticks). Ticks land
 * just after wall-clock multiples of the interval, so a minute readout on `useNow(60_000)` flips on time.
 * While the dock is hidden behind a fullscreen app nobody can see the result, so the timer stops unless
 * `essential`, e.g. a running Pomodoro that must still notice its deadline.
 */
export function useNow(intervalMs = 1000, essential = false): number {
  const [now, setNow] = useState(() => Date.now());
  const hidden = useHub((s) => s.fullscreen);
  const paused = intervalMs <= 0 || (hidden && !essential);
  useEffect(() => {
    if (paused) return;
    let timer = 0;
    const tick = () => {
      const t = Date.now();
      setNow(t);
      // +4 ms: a timer fired a hair early must not land just before the boundary it was aiming at.
      timer = window.setTimeout(tick, intervalMs - (t % intervalMs) + 4);
    };
    tick();
    return () => window.clearTimeout(timer);
  }, [intervalMs, paused]);
  return now;
}

/**
 * Value of `load()` refreshed every `everyMs` while `enabled`; paused while the dock is hidden behind
 * a fullscreen app. `load` must be a stable function (an `ipc.*` method).
 */
export function usePolled<T>(load: () => Promise<T>, everyMs: number, enabled: boolean): [T | null, (v: T) => void] {
  const [value, setValue] = useState<T | null>(null);
  const hidden = useHub((s) => s.fullscreen);
  useEffect(() => {
    if (!enabled || hidden) return;
    let alive = true;
    // An unchanged answer keeps the current value: no re-render of the widget (and its flyout) every tick.
    const run = () =>
      void load()
        .then((v) => alive && setValue((prev) => (prev !== null && JSON.stringify(prev) === JSON.stringify(v) ? prev : v)))
        .catch(() => undefined);
    run();
    const timer = window.setInterval(run, everyMs);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [load, everyMs, enabled, hidden]);
  return [value, setValue];
}

export function useSettings(): Settings | null {
  return useHub((s) => s.settings);
}

export async function patchSettings(mutate: (s: Settings) => Settings): Promise<Settings | null> {
  const current = getHub().settings ?? (await ipc.getSettings());
  const next = mutate(structuredClone(current));
  setHub({ settings: next });
  return ipc.updateSettings(next);
}

export interface LocalEventsView {
  events: CalendarEvent[];
  loading: boolean;
  isSample: boolean;
}

/** Local-only calendar events from SQLite (`list_local_events`), refreshed on `"calendar:changed"`. */
export function useLocalEvents(): LocalEventsView {
  const preview = usePreview();
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const [loading, setLoading] = useState(!preview);

  useEffect(() => {
    if (preview) return;
    let alive = true;
    const load = () => {
      void ipc
        .listLocalEvents()
        .then((list) => {
          if (!alive) return;
          setEvents(Array.isArray(list) ? list : []);
          setLoading(false);
        })
        .catch(() => {
          if (alive) setLoading(false);
        });
    };
    load();
    const off = subscribe("calendar:changed", load);
    return () => {
      alive = false;
      off();
    };
  }, [preview]);

  if (preview) return { events: SAMPLE_CALENDAR_EVENTS, loading: false, isSample: true };
  return { events, loading, isSample: false };
}

const SAMPLE_TELEMETRY = sampleTelemetry();

/** Mounted live telemetry readers in this window; the backend samples only while some window has one. */
let telemetryReaders = 0;

export function useTelemetry(): TelemetrySample[] {
  const preview = usePreview();
  const live = useHub((s) => s.telemetry);
  useEffect(() => {
    if (preview) return;
    if (telemetryReaders++ === 0) void ipc.setTelemetryDemand(true).catch(() => undefined);
    return () => {
      if (--telemetryReaders === 0) void ipc.setTelemetryDemand(false).catch(() => undefined);
    };
  }, [preview]);
  return preview && live.length < 2 ? SAMPLE_TELEMETRY : live;
}

export function useMedia(): MediaState {
  const preview = usePreview();
  const media = useHub((s) => s.media);
  return preview && !media.available ? SAMPLE_MEDIA : media;
}

/** Persisted per-widget UI state (pomodoro progress, stopwatch, etc.).
 *  Existing keys keep their `winglass.` prefix so state persists across updates. */
export function useLocalState<T>(key: string, initial: T): [T, (v: T | ((p: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const raw = window.localStorage.getItem(key);
      return raw ? (JSON.parse(raw) as T) : initial;
    } catch {
      return initial;
    }
  });
  const set = (v: T | ((p: T) => T)) => {
    setValue((prev) => {
      const next = typeof v === "function" ? (v as (p: T) => T)(prev) : v;
      try {
        window.localStorage.setItem(key, JSON.stringify(next));
      } catch {
        /* storage unavailable: state stays in memory */
      }
      return next;
    });
  };
  return [value, set];
}
