import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Flame,
  Info,
  Keyboard,
  Move,
  Shield,
  Sparkles,
} from "lucide-react";
import type { AppConfig, EngineStatus, StratCall, UiBootstrapState } from "../types";
import { BuildHintBadge } from "./ItemIcon";
import { getUiStrings } from "../i18n";

function pickTopObjective(list: StratCall[]): StratCall | null {
  if (!list || list.length === 0) return null;
  const pending = list.filter((s) => (s.status || "pending") === "pending");
  const pool = pending.length > 0 ? pending : [list[0]];
  return [...pool].sort((a, b) => {
    const impDiff = (b.importance || 2) - (a.importance || 2);
    if (impDiff !== 0) return impDiff;
    return (b.createdGameSecs || 0) - (a.createdGameSecs || 0);
  })[0];
}

export const OverlayView: React.FC = () => {
  const [activeStrat, setActiveStrat] = useState<StratCall | null>(null);
  const [stratVisible, setStratVisible] = useState(false);
  const [tabStatus, setTabStatus] = useState<string>("idle");
  const [phase, setPhase] = useState<string>("waiting");
  const [overlayLocked, setOverlayLocked] = useState<boolean>(true);
  const [windowMode, setWindowMode] = useState<string>("unknown");
  const [uiLang, setUiLang] = useState<string>("vi");

  useEffect(() => {
    let hideTimer: number | undefined;

    const showGoal = (goal: StratCall | null) => {
      if (!goal) {
        setStratVisible(false);
        return;
      }
      setActiveStrat(goal);
      setStratVisible(true);
      if (hideTimer) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => {
        setStratVisible(false);
      }, 15000);
    };

    invoke<UiBootstrapState>("get_initial_state")
      .then((boot) => {
        setTabStatus(boot.status.tabStatus);
        setPhase(boot.status.phase);
        setOverlayLocked(boot.status.overlayLocked);
        setUiLang(boot.config.uiLanguage || "vi");
        if (boot.status.lolWindow?.found) {
          setWindowMode(boot.status.lolWindow.windowMode);
        }
        const top = pickTopObjective(boot.strats);
        if (top) showGoal(top);
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];

    listen<AppConfig>("lol:config_updated", (e) => {
      setUiLang(e.payload.uiLanguage || "vi");
    }).then((u) => unlisteners.push(u));

    listen<EngineStatus>("lol:engine_status", (e) => {
      setTabStatus(e.payload.tabStatus);
      setPhase(e.payload.phase);
      setOverlayLocked(e.payload.overlayLocked);
      if (e.payload.lolWindow?.found) {
        setWindowMode(e.payload.lolWindow.windowMode);
      }
    }).then((u) => unlisteners.push(u));

    listen<StratCall>("lol:strat", (e) => {
      showGoal(e.payload);
    }).then((u) => unlisteners.push(u));

    listen<StratCall[]>("lol:strats_sync", (e) => {
      const top = pickTopObjective(e.payload);
      if (top) showGoal(top);
    }).then((u) => unlisteners.push(u));

    return () => {
      if (hideTimer) window.clearTimeout(hideTimer);
      unlisteners.forEach((u) => u());
    };
  }, []);

  const t = getUiStrings(uiLang);

  const styleFor = (priority: string) => {
    switch (priority) {
      case "danger":
        return {
          wrap: "border-[#D13639] border-l-[3px] border-l-[#D13639] bg-[#160609]/92 shadow-[0_8px_24px_rgba(209,54,57,0.28)]",
          badge: "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]",
          icon: <Flame className="w-4 h-4 text-[#D13639] shrink-0" />,
        };
      case "opportunity":
        return {
          wrap: "border-[#0AC8B9] border-l-[3px] border-l-[#0AC8B9] bg-[#04141D]/92 shadow-[0_8px_24px_rgba(10,200,185,0.25)]",
          badge: "bg-[#07262B] text-[#CDFAFA] border-[#0AC8B9]",
          icon: <Sparkles className="w-4 h-4 text-[#0AC8B9] shrink-0" />,
        };
      case "warn":
        return {
          wrap: "border-[#C89B3C] border-l-[3px] border-l-[#C89B3C] bg-[#120E04]/92 shadow-[0_8px_24px_rgba(200,155,60,0.22)]",
          badge: "bg-[#2A1F0B] text-[#F0E6D2] border-[#C89B3C]",
          icon: <AlertTriangle className="w-4 h-4 text-[#C89B3C] shrink-0" />,
        };
      default:
        return {
          wrap: "border-[#785A28] border-l-[3px] border-l-[#C8AA6E] bg-[#010A13]/90 shadow-[0_8px_24px_rgba(0,0,0,0.65)]",
          badge: "bg-[#091428] text-[#C8AA6E] border-[#785A28]",
          icon: <Info className="w-4 h-4 text-[#C8AA6E] shrink-0" />,
        };
    }
  };

  const showCard = activeStrat && (stratVisible || !overlayLocked);

  return (
    <div
      data-tauri-drag-region
      className={`w-screen h-screen bg-transparent p-2 flex flex-col gap-2 select-none ${
        !overlayLocked
          ? "border-2 border-dashed border-[#C89B3C]/90 bg-[#010A13]/35 cursor-move"
          : ""
      }`}
    >
      {!overlayLocked && (
        <div
          data-tauri-drag-region
          className="inline-flex items-center gap-1.5 self-start px-2.5 py-1 rounded-[2px] bg-[#010A13]/95 border border-[#C89B3C] text-[#F0E6D2] font-lol-display font-bold uppercase tracking-wider text-[10px]"
        >
          <Move className="w-3 h-3 text-[#C89B3C]" /> {t.dragToMove}
        </div>
      )}

      {tabStatus === "waiting" && (
        <div
          data-tauri-drag-region
          className="inline-flex items-center gap-2 self-start px-3 py-1 rounded-[2px] bg-[#010A13]/95 border border-[#C89B3C] text-[#F0E6D2] font-lol-display font-bold tracking-wider uppercase text-xs shadow-[0_0_14px_rgba(200,155,60,0.45)] animate-pulse"
        >
          <Keyboard className="w-3.5 h-3.5 text-[#C89B3C]" /> {t.pressTabOverlay}
        </div>
      )}

      {showCard ? (
        <div
          data-tauri-drag-region
          className={`rounded-[2px] border px-3.5 py-2.5 backdrop-blur-md transition-opacity duration-300 ${
            styleFor(activeStrat.priority).wrap
          }`}
        >
          <div className="flex items-center justify-between gap-2 mb-1">
            <div className="flex items-center gap-1.5">
              {styleFor(activeStrat.priority).icon}
              <span className="px-1.5 py-0.2 rounded-[2px] bg-[#010A13] border border-[#785A28] font-mono text-[10px] font-bold text-[#F0E6D2]">
                {activeStrat.shortId || "G"} · ★{activeStrat.importance || 2}
              </span>
              <span className="font-mono text-[11px] font-bold text-[#C89B3C]">
                {activeStrat.gameTime}
              </span>
              <span
                className={`px-1.5 py-0.2 rounded-[2px] text-[10px] font-bold uppercase border ${
                  styleFor(activeStrat.priority).badge
                }`}
              >
                {activeStrat.priority}
              </span>
            </div>
            {activeStrat.isMacro && (
              <span className="text-[10px] font-mono text-[#0AC8B9] uppercase tracking-wider">
                SCREEN 2
              </span>
            )}
          </div>

          <p className="text-[13px] font-semibold text-[#F0E6D2] leading-snug line-clamp-3">
            {activeStrat.chat}
          </p>

          {activeStrat.buildHint && (
            <div className="mt-1.5">
              <BuildHintBadge hint={activeStrat.buildHint} compact />
            </div>
          )}
        </div>
      ) : (
        <div
          data-tauri-drag-region
          className="inline-flex items-center gap-2 self-start px-3 py-1.5 rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/80 text-[11px] text-[#F0E6D2] backdrop-blur-sm shadow"
        >
          <Shield className="w-3.5 h-3.5 text-[#0AC8B9] shrink-0" />
          <span className="font-lol-display font-bold uppercase tracking-wider text-[#C8AA6E]">
            {phase === "in_game" ? t.overlayWatching : t.overlayReady}
          </span>
          {windowMode === "fullscreen_exclusive" && (
            <span className="text-[#FFD0D2] font-mono text-[10px]">
              · {t.switchBorderlessShort}
            </span>
          )}
        </div>
      )}
    </div>
  );
};
