import React from "react";
import {
  Activity,
  Brain,
  Eye,
  Play,
  Pause,
  Settings,
  Volume2,
  VolumeX,
  Zap,
  Layers,
  Lock,
  Mic,
  Unlock,
} from "lucide-react";
import { TTS_VOICE_OPTIONS, type EngineStatus } from "../types";
import { getUiStrings } from "../i18n";

interface TopBarProps {
  status: EngineStatus;
  gameTime?: string;
  gameMode?: string;
  overlayVisible: boolean;
  overlayLocked: boolean;
  coachEnabled: boolean;
  ttsEnabled: boolean;
  ttsProvider: string;
  ttsLanguage: string;
  uiLanguage: string;
  voiceEnabled: boolean;
  voicePttKey: string;
  onStart: () => void;
  onStop: () => void;
  onTriggerStrat: () => void;
  onToggleCoach: () => void;
  onToggleOverlayVisible: () => void;
  onToggleOverlayLocked: () => void;
  onToggleTts: () => void;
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
  coachEnabled,
  ttsEnabled,
  ttsProvider,
  ttsLanguage,
  uiLanguage,
  voiceEnabled,
  voicePttKey,
  onStart,
  onStop,
  onTriggerStrat,
  onToggleCoach,
  onToggleOverlayVisible,
  onToggleOverlayLocked,
  onToggleTts,
  onChangeTtsProvider,
  onTestTts,
  onOpenSettings,
}) => {
  const t = getUiStrings(uiLanguage);

  const phaseBadge = (() => {
    switch (status.phase) {
      case "in_game":
        return {
          label: `${t.phaseInGame} ${gameMode ? `· ${gameMode}` : ""}`,
          cls: "bg-[#0AC8B9]/15 text-[#CDFAFA] border-[#0AC8B9]/60",
        };
      case "champ_select":
        return {
          label: t.phaseChampSelect,
          cls: "bg-[#C89B3C]/25 text-[#F0E6D2] border-[#C89B3C] animate-pulse",
        };
      case "loading":
        return {
          label: t.phaseLoading,
          cls: "bg-[#0AC8B9]/20 text-[#CDFAFA] border-[#0AC8B9] animate-pulse",
        };
      case "waiting":
        return {
          label: t.phaseWaiting,
          cls: "bg-[#C89B3C]/15 text-[#F0E6D2] border-[#C89B3C]/60",
        };
      case "ended":
        return {
          label: t.phaseEnded,
          cls: "bg-[#1E2328] text-[#C8AA6E] border-[#785A28]",
        };
      default:
        return {
          label: t.phaseIdle,
          cls: "bg-[#1E2328]/80 text-[#A09B8C] border-[#463714]",
        };
    }
  })();

  const lolWin = status.lolWindow;
  const winModeLabel =
    lolWin?.windowMode === "fullscreen_exclusive"
      ? "Fullscreen Excl"
      : lolWin?.windowMode === "borderless"
      ? "Borderless"
      : lolWin?.windowMode === "windowed"
      ? "Windowed"
      : "";

  const voiceOptions = TTS_VOICE_OPTIONS.filter(
    (v) => v.lang === (ttsLanguage === "en" ? "en" : "vi")
  );
  const dropdownVoices =
    voiceOptions.some((v) => v.id === ttsProvider)
      ? voiceOptions
      : TTS_VOICE_OPTIONS;

  return (
    <header className="relative flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 bg-gradient-to-b from-[#0A162A] to-[#050C17] border-b border-[#785A28]/70 shadow-[0_4px_20px_rgba(0,0,0,0.65)]">
      <div className="pointer-events-none absolute inset-x-0 top-0 h-[1px] bg-gradient-to-r from-transparent via-[#C89B3C]/70 to-transparent" />

      <div className="flex items-center gap-3">
        <div className="flex items-center gap-3">
          <div className="relative w-9 h-9 flex items-center justify-center">
            <div className="w-7 h-7 rotate-45 rounded-[2px] bg-gradient-to-br from-[#C8AA6E] via-[#C89B3C] to-[#785A28] border border-[#F0E6D2]/80 shadow-[0_0_12px_rgba(200,155,60,0.35)] flex items-center justify-center">
              <span className="-rotate-45 font-lol-display font-extrabold text-xs text-[#010A13] tracking-tight">
                MC
              </span>
            </div>
          </div>
          <div>
            <h1 className="font-lol-display text-base font-bold tracking-[0.12em] text-[#F0E6D2] leading-none uppercase">
              Macro Coach
            </h1>
            <p className="text-[10px] text-[#C8AA6E] tracking-widest uppercase mt-0.5">
              League Macro Assistant
            </p>
          </div>
        </div>

        <div className="h-6 w-[1px] bg-[#463714] mx-0.5 hidden sm:block" />

        <span
          className={`px-2.5 py-1 rounded-[2px] text-[10px] font-bold tracking-wider uppercase border ${phaseBadge.cls}`}
        >
          {phaseBadge.label}
        </span>

        {gameTime && (
          <span className="px-2.5 py-1 rounded-[2px] bg-[#010A13] border border-[#785A28] font-mono text-xs font-bold text-[#C8AA6E] shadow-inner">
            {gameTime}
          </span>
        )}

        {lolWin?.found && (
          <span
            className={`px-2 py-1 rounded-[2px] font-mono text-[10px] border ${
              lolWin.windowMode === "fullscreen_exclusive"
                ? "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]"
                : "bg-[#071C28] text-[#CDFAFA] border-[#0AC8B9]/50"
            }`}
          >
            {lolWin.width}×{lolWin.height}
            {winModeLabel ? ` · ${winModeLabel}` : ""}
          </span>
        )}

        <div className="hidden md:flex items-center gap-2 text-[11px]">
          {status.agyBusy && (
            <span className="flex items-center gap-1 text-[#0AC8B9] animate-pulse font-medium">
              <Activity className="w-3.5 h-3.5" /> Macro AI
            </span>
          )}
          {status.voiceStatus === "recording" ? (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] bg-[#3B1016] text-[#FFD0D2] border border-[#D13639] animate-pulse font-bold text-[10px] tracking-wide uppercase">
              <Mic className="w-3 h-3 text-[#FF5E62]" /> {t.voiceRecording}
            </span>
          ) : status.voiceStatus === "thinking" ? (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] bg-[#07262B] text-[#CDFAFA] border border-[#0AC8B9] animate-pulse font-bold text-[10px] tracking-wide uppercase">
              <Mic className="w-3 h-3 text-[#0AC8B9]" /> {t.voiceThinking}
            </span>
          ) : voiceEnabled ? (
            <span
              title={`${t.pttKeyLabel}: ${(voicePttKey || "mouse3").toUpperCase()}`}
              className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] bg-[#091428] text-[#C8AA6E] border border-[#785A28]/70 font-mono text-[10px] uppercase"
            >
              <Mic className="w-3 h-3 text-[#0AC8B9]" />{" "}
              {voicePttKey === "backquote" ? "~" : (voicePttKey || "mouse3").toUpperCase()}
            </span>
          ) : null}
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-1.5">
        {!status.running ? (
          <button
            onClick={onStart}
            className="hex-btn-play flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-bold uppercase"
          >
            <Play className="w-3.5 h-3.5 fill-current" /> {t.autoEnable}
          </button>
        ) : (
          <button
            onClick={onStop}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-[2px] bg-[#07262B] hover:bg-[#0B3B42] border border-[#0AC8B9]/70 text-[#CDFAFA] text-xs font-bold uppercase tracking-wider transition"
          >
            <Pause className="w-3 h-3" /> {t.autoOn}
          </button>
        )}

        <button
          onClick={onToggleCoach}
          title={t.toggleCoachTooltip}
          className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-[2px] border text-xs font-bold uppercase tracking-wider transition cursor-pointer ${
            coachEnabled
              ? "bg-[#1E1708] hover:bg-[#2B220D] border-[#C89B3C]/80 text-[#F0E6D2]"
              : "bg-[#091428] hover:bg-[#10203E] border-[#785A28] text-[#A09B8C]"
          }`}
        >
          {coachEnabled ? (
            <Brain className="w-3.5 h-3.5 text-[#C89B3C]" />
          ) : (
            <Eye className="w-3.5 h-3.5 text-[#0AC8B9]" />
          )}
          <span>{coachEnabled ? t.coachModeOn : t.trackerOnlyMode}</span>
        </button>

        <button
          onClick={onTriggerStrat}
          disabled={!status.running || !coachEnabled}
          className={`hex-btn flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium ${
            !status.running || !coachEnabled ? "opacity-45 cursor-not-allowed" : "cursor-pointer"
          }`}
        >
          <Zap className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.stratNow}
        </button>

        <button
          onClick={onToggleOverlayVisible}
          title={t.overlayTabTooltip}
          className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-[2px] border text-xs font-medium transition ${
            overlayVisible
              ? "bg-[#C89B3C]/20 border-[#C89B3C] text-[#F0E6D2] shadow-[0_0_8px_rgba(200,155,60,0.25)]"
              : "hex-btn text-[#A09B8C]"
          }`}
        >
          <Layers className="w-3.5 h-3.5 text-[#C8AA6E]" /> {t.overlay}
        </button>

        <button
          onClick={onToggleOverlayLocked}
          title={
            overlayLocked
              ? "Mở khóa để kéo di chuyển vị trí Overlay trong game"
              : "Khóa lại Overlay (xuyên chuột khi đánh LoL)"
          }
          className={`flex items-center gap-1 px-2.5 py-1.5 rounded-[2px] border text-xs font-medium transition ${
            overlayLocked
              ? "hex-btn text-[#A09B8C] hover:text-[#F0E6D2]"
              : "bg-[#C89B3C]/25 border-[#C89B3C] text-[#F0E6D2]"
          }`}
        >
          {overlayLocked ? (
            <>
              <Unlock className="w-3.5 h-3.5 text-[#C89B3C]" />{" "}
              <span className="hidden xl:inline">{t.moveOverlayLabel}</span>
            </>
          ) : (
            <>
              <Lock className="w-3.5 h-3.5 text-[#F0E6D2]" />{" "}
              <span className="hidden xl:inline">{t.lockOverlayLabel}</span>
            </>
          )}
        </button>

        <button
          onClick={onToggleTts}
          title={t.toggleTtsTooltip}
          className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-[2px] border text-xs font-bold uppercase tracking-wider transition cursor-pointer ${
            ttsEnabled
              ? "bg-[#07262B] hover:bg-[#0B3B42] border-[#0AC8B9]/70 text-[#CDFAFA]"
              : "bg-[#3B1016]/85 hover:bg-[#541720] border-[#D13639]/80 text-[#FFD0D2]"
          }`}
        >
          {ttsEnabled ? (
            <Volume2 className="w-3.5 h-3.5 text-[#0AC8B9]" />
          ) : (
            <VolumeX className="w-3.5 h-3.5 text-[#FF5E62]" />
          )}
          <span className="hidden sm:inline">
            {ttsEnabled ? t.ttsOn : t.ttsOff}
          </span>
        </button>

        <select
          value={ttsProvider}
          onChange={(e) => onChangeTtsProvider(e.target.value)}
          disabled={!ttsEnabled}
          className={`hex-select px-2 py-1.5 text-xs font-medium cursor-pointer ${
            !ttsEnabled ? "opacity-45" : ""
          }`}
        >
          {dropdownVoices.map((v) => (
            <option key={v.id} value={v.id}>
              {v.shortLabel}
            </option>
          ))}
        </select>

        <button
          onClick={onTestTts}
          disabled={!ttsEnabled}
          className={`hex-btn flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium ${
            !ttsEnabled ? "opacity-45 cursor-not-allowed" : "cursor-pointer"
          }`}
        >
          <Volume2 className="w-3.5 h-3.5 text-[#0AC8B9]" /> Test
        </button>

        <button
          onClick={onOpenSettings}
          title={t.settingsTitle}
          className="hex-btn p-1.5 text-[#C8AA6E]"
        >
          <Settings className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
};
