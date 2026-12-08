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

  return (
    <div
      data-tauri-drag-region
      className="w-screen h-screen bg-transparent p-2 flex flex-col gap-2 select-none"
    >
      {tabStatus === "waiting" && (
        <div
          data-tauri-drag-region
          className="inline-flex items-center gap-2 self-start px-3 py-1 rounded-[2px] bg-[#010A13]/95 border border-[#C89B3C] text-[#F0E6D2] font-lol-display font-bold tracking-wider uppercase text-xs shadow-[0_0_14px_rgba(200,155,60,0.45)] animate-pulse"
        >
          <Keyboard className="w-3.5 h-3.5 text-[#C89B3C]" /> BẤM TAB GIÙM COACH (5s)
        </div>
      )}

      {visible && activeStrat && (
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
                MÀN HÌNH 2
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
      )}
    </div>
  );
};
