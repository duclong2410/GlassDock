// « Bureaux virtuels » (Task View desktops: dots, click to switch, wheel to step, new desktop) and
// « Étagère » (a file shelf: drop files from Explorer on the tile, copy them back out to paste anywhere).
// The shelf only keeps paths in Lucent's database: files are never moved, copied or deleted by it.

import { Check, Layers, Plus } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Popover, WidgetCard } from "../components/ui";
import { useI18n } from "../i18n";
import { usePolled } from "../lib/hooks";
import { errorMessage, ipc } from "../lib/ipc";
import type { Desktops, WidgetProps } from "../types/lucent";

const SAMPLE_DESKTOPS: Desktops = { names: ["", "Dev", ""], current: 1 };
const MAX_DOTS = 9;

export function DesktopsWidget({ span, preview }: WidgetProps) {
  const { t } = useI18n();
  const ref = useRef<HTMLDivElement | null>(null);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [polled, setPolled] = usePolled(ipc.virtualDesktops, open ? 1000 : 2500, !preview);
  const desktops = preview ? SAMPLE_DESKTOPS : polled;
  const count = desktops?.names.length ?? 1;
  const current = desktops?.current ?? 0;
  const nameOf = (i: number) => desktops?.names[i] || t("desktops.name", { n: i + 1 });

  const go = useCallback(
    (target: { index?: number; step?: number }) => {
      setError(null);
      ipc
        .switchDesktop(target)
        .then(setPolled)
        .catch((e) => setError(errorMessage(e)));
    },
    [setPolled],
  );

  // Native non-passive listener: the wheel steps between desktops instead of scrolling the dock.
  useEffect(() => {
    const el = ref.current;
    if (!el || preview) return;
    let last = 0;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const now = performance.now();
      if (now - last < 350) return;
      last = now;
      go({ step: e.deltaY > 0 ? 1 : -1 });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [go, preview]);

  const title = error ?? `${t("desktops.title")} · ${nameOf(current)}`;
  return (
    <>
      <WidgetCard span={span} cardRef={ref} title={title} onClick={() => !preview && setOpen((o) => !o)} className="cursor-pointer">
        <div className={`flex w-full min-w-0 items-center gap-2 ${span === "1x1" ? "justify-center" : ""}`}>
          <Layers size={16} strokeWidth={2.2} className="shrink-0" style={{ color: "var(--lb-accent)" }} />
          {span === "1x1" ? (
            <span className="font-semibold tabular-nums">{current + 1}</span>
          ) : (
            <span className="flex min-w-0 flex-1 items-center gap-1.5" role="group" aria-label={t("desktops.title")}>
              {Array.from({ length: Math.min(count, MAX_DOTS) }, (_, i) => (
                <button
                  key={i}
                  className="lb-focus h-2.5 shrink-0 rounded-full border-none p-0"
                  style={{ width: i === current ? 18 : 10, background: i === current ? "var(--lb-accent)" : "var(--lb-track)", transition: "width 220ms cubic-bezier(0.2, 0.9, 0.3, 1.2), background-color 160ms ease" }}
                  aria-label={nameOf(i)}
                  aria-current={i === current}
                  title={nameOf(i)}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (!preview && i !== current) go({ index: i });
                  }}
                />
              ))}
              <span className="min-w-0 flex-1 truncate text-end lb-muted" style={{ fontSize: "var(--lb-small)" }}>
                {nameOf(current)}
              </span>
            </span>
          )}
        </div>
      </WidgetCard>
      <Popover anchor={ref} open={open} onClose={() => setOpen(false)} width={260} testId="desktops-flyout">
        <div className="mb-1 font-semibold">{t("desktops.title")}</div>
        {error && <div className="mb-1 text-[11.5px]" style={{ color: "var(--lb-red)" }}>{error}</div>}
        <div className="lb-thin-scroll -mx-1 max-h-[300px] overflow-y-auto px-1" role="list">
          {Array.from({ length: count }, (_, i) => (
            <button
              key={i}
              role="listitem"
              className="lb-row lb-focus flex w-full items-center gap-2.5 rounded-lg border-none bg-transparent px-2 py-1.5 text-start"
              style={{ color: "var(--lb-text)" }}
              aria-current={i === current}
              onClick={() => {
                setOpen(false);
                if (i !== current) go({ index: i });
              }}
            >
              <span className="w-4 shrink-0 text-center text-[11px] tabular-nums lb-muted">{i + 1}</span>
              <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium">{nameOf(i)}</span>
              {i === current && <Check size={14} strokeWidth={2.6} className="shrink-0" style={{ color: "var(--lb-accent)" }} />}
            </button>
          ))}
        </div>
        <button
          className="lb-row lb-focus mt-1 flex w-full items-center gap-2.5 rounded-lg border-none bg-transparent px-2 py-1.5 text-start"
          style={{ color: "var(--lb-text)" }}
          onClick={() => {
            setOpen(false);
            go({});
          }}
        >
          <Plus size={15} strokeWidth={2.2} className="shrink-0 lb-muted" />
          <span className="text-[12.5px] font-medium">{t("desktops.new")}</span>
        </button>
        <div className="mt-1.5 px-1.5 text-[10.5px] leading-snug lb-faint">{t("desktops.hint")}</div>
      </Popover>
    </>
  );
}
