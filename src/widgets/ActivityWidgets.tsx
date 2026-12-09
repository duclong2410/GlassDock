// « Micro » (mute switch, live level, which app is listening). Backend: win32/microphone.rs.

import { Mic, MicOff } from "lucide-react";
import { useState } from "react";
import { WidgetCard } from "../components/ui";
import { useI18n } from "../i18n";
import { usePolled } from "../lib/hooks";
import { errorMessage, ipc } from "../lib/ipc";
import type { MicState, WidgetProps } from "../types/lucent";

// ---------------------------------------------------------------- microphone

const SAMPLE_MIC: MicState = { available: true, name: "Microphone (USB Audio)", muted: false, volume: 80, level: 0.42, inUse: ["Discord"] };

/** Four bars that follow the input peak (only moves while an app is capturing). */
function LevelBars({ level }: { level: number }) {
  return (
    <span className="flex h-[14px] shrink-0 items-end gap-[2px]" aria-hidden>
      {[0.15, 0.35, 0.6, 0.85].map((threshold) => (
        <span
          key={threshold}
          className="w-[3px] rounded-full"
          style={{
            height: `${30 + threshold * 70}%`,
            background: level >= threshold ? "var(--lb-green)" : "var(--lb-track)",
            transition: "background-color 120ms",
          }}
        />
      ))}
    </span>
  );
}

export function MicrophoneWidget({ span, preview }: WidgetProps) {
  const { t } = useI18n();
  const [live, setLive] = usePolled(ipc.micState, 1000, !preview);
  const [error, setError] = useState<string | null>(null);
  const mic = preview ? SAMPLE_MIC : live;

  const toggle = () => {
    if (preview || !mic?.available) return;
    setError(null);
    setLive({ ...mic, muted: !mic.muted });
    ipc.micSetMute(!mic.muted).then(setLive).catch((e) => setError(errorMessage(e)));
  };

  const capturing = !!mic && mic.inUse.length > 0;
  const status = !mic ? t("common.loading") : !mic.available ? t("mic.none") : mic.muted ? t("mic.muted") : capturing ? t("mic.inUse", { apps: mic.inUse.join(", ") }) : t("mic.idle");
  const Icon = mic?.muted ? MicOff : Mic;
  const color = !mic?.available ? "var(--lb-faint)" : mic.muted ? "var(--lb-red)" : capturing ? "var(--lb-green)" : "var(--lb-text)";
  const title = error ?? (mic?.available ? `${mic.name} · ${status}\n${t("mic.toggle")}` : status);

  return (
    <WidgetCard span={span} title={title} onClick={toggle} className="cursor-pointer">
      <div className={`flex w-full min-w-0 items-center gap-2 ${span === "1x1" ? "justify-center" : ""}`}>
        <span className="relative shrink-0">
          <Icon size={17} strokeWidth={2.4} style={{ color }} />
          {/* Recording dot: some app is listening and the mic is live. */}
          {capturing && !mic?.muted && <span className="lb-mic-dot absolute -end-0.5 -top-0.5 h-[6px] w-[6px] rounded-full" style={{ background: "var(--lb-red)" }} />}
        </span>
        {span !== "1x1" && (
          <div className="min-w-0 flex-1 leading-tight">
            <div className="truncate font-semibold">{t("widget.mic.name")}</div>
            <div className="truncate lb-muted" style={{ fontSize: "var(--lb-small)" }}>{status}</div>
          </div>
        )}
        {capturing && !mic?.muted && <LevelBars level={mic?.level ?? 0} />}
      </div>
    </WidgetCard>
  );
}
