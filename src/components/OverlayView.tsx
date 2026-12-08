import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Flame,
  Info,
  Keyboard,
  Sparkles,
} from "lucide-react";
import type { EngineStatus, StratCall, UiBootstrapState } from "../types";
import { BuildHintBadge } from "./ItemIcon";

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
  const [visible, setVisible] = useState(false);
  const [tabStatus, setTabStatus] = useState<string>("idle");

  useEffect(() => {
    let hideTimer: number | undefined;

    const showGoal = (goal: StratCall | null) => {
      if (!goal) {
        setVisible(false);
        return;
      }
      setActiveStrat(goal);
      setVisible(true);
      if (hideTimer) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => {
        setVisible(false);
      }, 12000);
    };

    invoke<UiBootstrapState>("get_initial_state")
      .then((boot) => {
        setTabStatus(boot.status.tabStatus);
        const top = pickTopObjective(boot.strats);
        if (top) showGoal(top);
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];

    listen<EngineStatus>("lol:engine_status", (e) => {
      setTabStatus(e.payload.tabStatus);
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

  const styleFor = (priority: string) => {
    switch (priority) {
      case "danger":
        return {
          wrap: "border-rose-500/80 bg-[#1a0b12]/90 shadow-rose-950/60",
          badge: "bg-rose-500/25 text-rose-200 border-rose-400/50",
          icon: <Flame className="w-4 h-4 text-rose-400 shrink-0" />,
        };
      case "opportunity":
        return {
          wrap: "border-emerald-500/80 bg-[#091c18]/90 shadow-emerald-950/60",
          badge: "bg-emerald-500/25 text-emerald-200 border-emerald-400/50",
          icon: <Sparkles className="w-4 h-4 text-emerald-400 shrink-0" />,
        };
      case "warn":
        return {
          wrap: "border-amber-400/80 bg-[#1c1608]/90 shadow-amber-950/60",
          badge: "bg-amber-500/25 text-amber-200 border-amber-400/50",
          icon: <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />,
        };
      default:
        return {
          wrap: "border-cyan-500/60 bg-[#0a1424]/88 shadow-slate-950/60",
          badge: "bg-cyan-500/20 text-cyan-200 border-cyan-400/40",
          icon: <Info className="w-4 h-4 text-cyan-400 shrink-0" />,
        };
    }
  };

  return (
    <div
      data-tauri-drag-region
      className="w-screen h-screen bg-transparent p-2 flex flex-col gap-2 select-none"
    >
      {tabStatus === "waiting" && (
        <div
          data-tauri-drag-region
          className="inline-flex items-center gap-2 self-start px-3 py-1 rounded-full bg-amber-500/90 text-[#0a0e17] font-bold text-xs shadow-lg animate-pulse"
        >
          <Keyboard className="w-3.5 h-3.5" /> BẤM TAB GIÙM COACH (5s)
        </div>
      )}

      {visible && activeStrat && (
        <div
          data-tauri-drag-region
          className={`rounded-xl border px-3.5 py-2.5 shadow-xl backdrop-blur-md transition-opacity duration-300 ${
            styleFor(activeStrat.priority).wrap
          }`}
        >
          <div className="flex items-center justify-between gap-2 mb-1">
            <div className="flex items-center gap-1.5">
              {styleFor(activeStrat.priority).icon}
              <span className="px-1 py-0.2 rounded bg-black/40 font-mono text-[10px] font-bold text-slate-200">
                {activeStrat.shortId || "G"} · ★{activeStrat.importance || 2}
              </span>
              <span className="font-mono text-[11px] font-bold text-[#c8aa6e]">
                {activeStrat.gameTime}
              </span>
              <span
                className={`px-1.5 py-0.2 rounded text-[10px] font-bold uppercase border ${
                  styleFor(activeStrat.priority).badge
                }`}
              >
                {activeStrat.priority}
              </span>
            </div>
            {activeStrat.isMacro && (
              <span className="text-[10px] font-mono text-cyan-300 uppercase">
                MÀN HÌNH 2
              </span>
            )}
          </div>

          <p className="text-[13px] font-semibold text-white leading-snug line-clamp-3">
            {activeStrat.chat}
          </p>

          {activeStrat.buildHint && (
            <div className="mt-1.5">
              <BuildHintBadge hint={activeStrat.buildHint} compact />
            </div>
          )}
        </div>
      )}
    </div>
  );
};
