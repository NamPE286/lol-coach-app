import React from "react";
import {
  Activity,
  Monitor,
  Play,
  Square,
  Settings,
  Volume2,
  Eye,
  Zap,
  Layers,
  Lock,
  Unlock,
} from "lucide-react";
import { TTS_VOICE_OPTIONS, type EngineStatus } from "../types";

interface TopBarProps {
  status: EngineStatus;
  gameTime?: string;
  gameMode?: string;
  overlayVisible: boolean;
  overlayLocked: boolean;
  ttsProvider: string;
  onStart: () => void;
  onStop: () => void;
  onRequestTab: () => void;
  onTriggerStrat: () => void;
  onToggleOverlayVisible: () => void;
  onToggleOverlayLocked: () => void;
  onChangeTtsProvider: (provider: string) => void;
  onTestTts: () => void;
  onOpenSettings: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  status,
  gameTime,
  gameMode,
  overlayVisible,
  overlayLocked,
  ttsProvider,
  onStart,
  onStop,
  onRequestTab,
  onTriggerStrat,
  onToggleOverlayVisible,
  onToggleOverlayLocked,
  onChangeTtsProvider,
  onTestTts,
  onOpenSettings,
}) => {
  const phaseBadge = (() => {
    switch (status.phase) {
      case "in_game":
        return {
          label: `IN GAME ${gameMode ? `· ${gameMode}` : ""}`,
          cls: "bg-emerald-500/15 text-emerald-300 border-emerald-500/40",
        };
      case "waiting":
        return {
          label: "WAITING FOR MATCH",
          cls: "bg-amber-500/15 text-amber-300 border-amber-500/40",
        };
      case "ended":
        return {
          label: "MATCH ENDED",
          cls: "bg-sky-500/15 text-sky-300 border-sky-500/40",
        };
      default:
        return {
          label: "IDLE",
          cls: "bg-slate-700/40 text-slate-300 border-slate-600/50",
        };
    }
  })();

  return (
    <header className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 bg-[#0f1623] border-b border-[#25314d]">
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2">
          <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-[#c8aa6e] to-[#785a28] flex items-center justify-center text-[#0a0e17] font-black text-sm shadow">
            LC
          </div>
          <div>
            <h1 className="text-sm font-bold tracking-wide text-[#f0e6d2] leading-none">
              LOL COACH
            </h1>
            <p className="text-[11px] text-slate-400">
              Antigravity Headless · Live Tactical Assistant
            </p>
          </div>
        </div>

        <span
          className={`px-2.5 py-1 rounded-full text-[11px] font-semibold border ${phaseBadge.cls}`}
        >
          {phaseBadge.label}
        </span>

        {gameTime && (
          <span className="px-2.5 py-1 rounded-md bg-[#161f33] border border-[#25314d] font-mono text-xs font-bold text-[#c8aa6e]">
            {gameTime}
          </span>
        )}

        <div className="hidden md:flex items-center gap-2 text-[11px] text-slate-400">
          {status.agyBusy && (
            <span className="flex items-center gap-1 text-cyan-300 animate-pulse">
              <Activity className="w-3.5 h-3.5" /> Strat LLM
            </span>
          )}
          {status.visionBusy && (
            <span className="flex items-center gap-1 text-violet-300 animate-pulse">
              <Eye className="w-3.5 h-3.5" /> Vision
            </span>
          )}
          {status.tabStatus === "waiting" && (
            <span className="px-2 py-0.5 rounded bg-amber-500/20 text-amber-200 border border-amber-400/50 animate-pulse font-semibold">
              WAITING TAB KEY...
            </span>
          )}
        </div>
      </div>

      <div className="flex items-center gap-2">
        {!status.running ? (
          <button
            onClick={onStart}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold transition"
          >
            <Play className="w-3.5 h-3.5" /> Start Coach
          </button>
        ) : (
          <button
            onClick={onStop}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-600/90 hover:bg-rose-500 text-white text-xs font-semibold transition"
          >
            <Square className="w-3.5 h-3.5" /> Stop
          </button>
        )}

        <button
          onClick={onRequestTab}
          disabled={!status.running}
          title="Ask player for TAB scoreboard capture"
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161f33] hover:bg-[#1e2a45] disabled:opacity-40 border border-[#25314d] text-xs font-medium text-slate-200 transition"
        >
          <Monitor className="w-3.5 h-3.5 text-amber-300" /> Ask TAB
        </button>

        <button
          onClick={onTriggerStrat}
          disabled={!status.running}
          title="Force immediate strategy call"
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161f33] hover:bg-[#1e2a45] disabled:opacity-40 border border-[#25314d] text-xs font-medium text-slate-200 transition"
        >
          <Zap className="w-3.5 h-3.5 text-cyan-300" /> Strat Now
        </button>

        <button
          onClick={onToggleOverlayVisible}
          title="Toggle In-Game Transparent Overlay"
          className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border text-xs font-medium transition ${
            overlayVisible
              ? "bg-[#c8aa6e]/20 border-[#c8aa6e]/60 text-[#f0e6d2]"
              : "bg-[#161f33] hover:bg-[#1e2a45] border-[#25314d] text-slate-300"
          }`}
        >
          <Layers className="w-3.5 h-3.5 text-[#c8aa6e]" /> Overlay
        </button>

        <button
          onClick={onToggleOverlayLocked}
          title={
            overlayLocked
              ? "Overlay Locked (Click-Through). Click to Unlock & Drag."
              : "Overlay Unlocked (Draggable). Click to Lock Click-Through."
          }
          className={`flex items-center gap-1 px-2 py-1.5 rounded-lg border text-xs font-medium transition ${
            overlayLocked
              ? "bg-[#161f33] hover:bg-[#1e2a45] border-[#25314d] text-slate-300"
              : "bg-amber-500/20 border-amber-400/60 text-amber-200"
          }`}
        >
          {overlayLocked ? (
            <Lock className="w-3.5 h-3.5" />
          ) : (
            <Unlock className="w-3.5 h-3.5" />
          )}
        </button>

        <select
          value={ttsProvider || "edge_vi_male"}
          onChange={(e) => onChangeTtsProvider(e.target.value)}
          title="Đổi giọng đọc TTS"
          className="px-2 py-1.5 rounded-lg bg-[#161f33] hover:bg-[#1e2a45] border border-[#25314d] text-xs font-medium text-slate-200 focus:outline-none focus:border-[#c8aa6e] cursor-pointer"
        >
          {TTS_VOICE_OPTIONS.map((v) => (
            <option key={v.id} value={v.id}>
              {v.shortLabel}
            </option>
          ))}
        </select>

        <button
          onClick={onTestTts}
          title="Nghe thử giọng TTS hiện tại"
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161f33] hover:bg-[#1e2a45] border border-[#25314d] text-xs font-medium text-slate-200 transition"
        >
          <Volume2 className="w-3.5 h-3.5 text-emerald-300" /> TTS
        </button>

        <button
          onClick={onOpenSettings}
          title="Settings"
          className="p-1.5 rounded-lg bg-[#161f33] hover:bg-[#1e2a45] border border-[#25314d] text-slate-300 transition"
        >
          <Settings className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
};
