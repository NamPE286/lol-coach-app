import React, { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  Check,
  Flame,
  Info,
  Lock,
  Mic,
  Move,
  RotateCcw,
  Shield,
  Sparkles,
  Target,
  X,
} from "lucide-react";
import type {
  AppConfig,
  BuildPathItem,
  EngineStatus,
  ItemSnapshot,
  MatchSnapshot,
  StratCall,
  UiBootstrapState,
} from "../types";
import { BuildHintBadge, BuildPathGrid } from "./ItemIcon";
import { getUiStrings } from "../i18n";

function selectTop3Quests(list: StratCall[]): StratCall[] {
  if (!list || list.length === 0) return [];
  const pending = list.filter((s) => (s.status || "pending") === "pending");
  return [...pending]
    .sort((a, b) => {
      const impDiff = (b.importance || 2) - (a.importance || 2);
      if (impDiff !== 0) return impDiff;
      return (b.createdGameSecs || 0) - (a.createdGameSecs || 0);
    })
    .slice(0, 3);
}

function formatOverlayQuestText(q: StratCall): string {
  const raw = (q.chat || q.tts || "").trim();
  if (!raw) return "";
  const firstLine =
    raw
      .split(/\r?\n/)
      .map((l) => l.trim())
      .find(Boolean) ?? raw;
  const clean = firstLine.replace(/^([-•*]|\d+[.)])\s*/, "").trim();
  if (clean.length <= 95) return clean;
  const sliced = clean.slice(0, 92);
  const lastSpace = sliced.lastIndexOf(" ");
  return (lastSpace > 45 ? sliced.slice(0, lastSpace) : sliced).trimEnd() + "…";
}

export const OverlayView: React.FC = () => {
  const [strats, setStrats] = useState<StratCall[]>([]);
  const [buildPath, setBuildPath] = useState<BuildPathItem[]>([]);
  const [ownedItems, setOwnedItems] = useState<ItemSnapshot[]>([]);
  const [latestBuildHint, setLatestBuildHint] = useState<string | null>(null);
  const [voiceStatus, setVoiceStatus] = useState<string>("idle");
  const [phase, setPhase] = useState<string>("waiting");
  const [overlayLocked, setOverlayLocked] = useState<boolean>(true);
  const [windowMode, setWindowMode] = useState<string>("unknown");
  const [uiLang, setUiLang] = useState<string>("vi");

  useEffect(() => {
    invoke<UiBootstrapState>("get_initial_state")
      .then((boot) => {
        setVoiceStatus(boot.status.voiceStatus || "idle");
        setPhase(boot.status.phase);
        setOverlayLocked(boot.status.overlayLocked);
        setUiLang(boot.config.uiLanguage || "vi");
        setStrats(boot.strats || []);
        setBuildPath(boot.buildPath || []);
        setOwnedItems(boot.snapshot?.me?.items || []);
        setLatestBuildHint(boot.latestBuildHint ?? null);
        if (boot.status.lolWindow?.found) {
          setWindowMode(boot.status.lolWindow.windowMode);
        }
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];

    listen<AppConfig>("lol:config_updated", (e) => {
      setUiLang(e.payload.uiLanguage || "vi");
    }).then((u) => unlisteners.push(u));

    listen<EngineStatus>("lol:engine_status", (e) => {
      setVoiceStatus(e.payload.voiceStatus || "idle");
      setPhase(e.payload.phase);
      setOverlayLocked(e.payload.overlayLocked);
      if (e.payload.lolWindow?.found) {
        setWindowMode(e.payload.lolWindow.windowMode);
      }
    }).then((u) => unlisteners.push(u));

    listen<MatchSnapshot>("lol:state", (e) => {
      setOwnedItems(e.payload.me?.items || []);
    }).then((u) => unlisteners.push(u));

    listen<BuildPathItem[]>("lol:build_path", (e) => {
      setBuildPath(e.payload || []);
    }).then((u) => unlisteners.push(u));

    listen<StratCall>("lol:strat", (e) => {
      setStrats((prev) => {
        if (prev.some((s) => s.id === e.payload.id)) return prev;
        return [e.payload, ...prev.slice(0, 59)];
      });
      if (e.payload.buildHint) {
        setLatestBuildHint(e.payload.buildHint);
      }
    }).then((u) => unlisteners.push(u));

    listen<StratCall[]>("lol:strats_sync", (e) => {
      setStrats(e.payload || []);
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((u) => u());
    };
  }, []);

  const t = getUiStrings(uiLang);
  const top3Quests = useMemo(() => selectTop3Quests(strats), [strats]);

  const handleStartDrag = async (e: React.MouseEvent) => {
    if (overlayLocked) return;
    if ((e.target as HTMLElement).closest("button")) return;
    try {
      await getCurrentWindow().startDragging();
    } catch {
      // data-tauri-drag-region fallback
    }
  };

  const handleLock = async () => {
    await invoke("set_overlay_locked", { locked: true });
  };

  const handleResetPos = async () => {
    await invoke("reset_overlay_position");
  };

  const handleQuestAction = async (
    e: React.MouseEvent,
    id: string,
    status: "completed" | "failed"
  ) => {
    e.stopPropagation();
    e.preventDefault();
    const reason =
      status === "completed" ? t.overlayDoneReason : t.overlayRejectReason;
    setStrats((prev) =>
      prev.map((s) =>
        s.id === id ? { ...s, status, statusReason: reason } : s
      )
    );
    try {
      await invoke("update_goal_status", { id, status, reason });
    } catch {
      // Backend sync event will reconcile if needed
    }
  };

  const styleFor = (priority: string) => {
    switch (priority) {
      case "danger":
        return {
          wrap: "border-[#D13639]/80 border-l-[3px] border-l-[#D13639] bg-[#1D080C]/95",
          impBadge: "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]",
          icon: <Flame className="w-3 h-3 text-[#D13639] shrink-0" />,
        };
      case "opportunity":
        return {
          wrap: "border-[#0AC8B9]/75 border-l-[3px] border-l-[#0AC8B9] bg-[#061C24]/95",
          impBadge: "bg-[#07262B] text-[#CDFAFA] border-[#0AC8B9]",
          icon: <Sparkles className="w-3 h-3 text-[#0AC8B9] shrink-0" />,
        };
      case "warn":
        return {
          wrap: "border-[#C89B3C]/80 border-l-[3px] border-l-[#C89B3C] bg-[#1B1406]/95",
          impBadge: "bg-[#2A1F0B] text-[#F0E6D2] border-[#C89B3C]",
          icon: <AlertTriangle className="w-3 h-3 text-[#C89B3C] shrink-0" />,
        };
      default:
        return {
          wrap: "border-[#785A28]/80 border-l-[3px] border-l-[#C8AA6E] bg-[#091428]/95",
          impBadge: "bg-[#010A13] text-[#C8AA6E] border-[#785A28]",
          icon: <Info className="w-3 h-3 text-[#C8AA6E] shrink-0" />,
        };
    }
  };

  return (
    <div className="w-screen h-screen bg-transparent p-1 flex flex-col gap-1 select-none">
      {/* Frosted High-Contrast Overlay Container (TAB-Only Left Gutter) */}
      <div
        onMouseDown={handleStartDrag}
        className={`flex flex-col gap-1.5 rounded-[3px] p-1.5 bg-[#010A13]/95 hex-overlay-surface shadow-[0_10px_28px_rgba(0,0,0,0.92)] transition ${
          !overlayLocked
            ? "border-2 border-dashed border-[#C89B3C] cursor-move"
            : "border border-[#785A28]/90"
        }`}
      >
        {/* Move / Lock Control Bar when Unlocked */}
        {!overlayLocked && (
          <div
            data-tauri-drag-region
            onMouseDown={handleStartDrag}
            className="flex flex-wrap items-center justify-between gap-1 px-1.5 py-1 rounded-[2px] bg-[#091428]/95 border border-[#C89B3C]/80 cursor-move"
          >
            <span
              data-tauri-drag-region
              className="inline-flex items-center gap-1 text-[#F0E6D2] font-lol-display font-bold uppercase tracking-wider text-[10px]"
            >
              <Move className="w-3 h-3 text-[#C89B3C] shrink-0" /> {t.dragToMove}
            </span>
            <div className="flex items-center gap-1 shrink-0">
              <button
                onClick={handleResetPos}
                className="px-1.5 py-0.5 rounded-[2px] bg-[#1E2328] hover:bg-[#2B333B] border border-[#785A28] text-[10px] text-[#C8AA6E] flex items-center gap-1 cursor-pointer"
              >
                <RotateCcw className="w-2.5 h-2.5" /> {t.resetPosBtn}
              </button>
              <button
                onClick={handleLock}
                className="px-2 py-0.5 rounded-[2px] bg-[#C89B3C] hover:bg-[#F0E6D2] text-[#010A13] font-bold text-[10px] flex items-center gap-1 cursor-pointer"
              >
                <Lock className="w-2.5 h-2.5" /> {t.lockOverlayBtn}
              </button>
            </div>
          </div>
        )}

        {/* Active Voice Badge */}
        {(voiceStatus === "recording" || voiceStatus === "thinking") && (
          <div
            className={`inline-flex items-center gap-1.5 self-start px-2 py-0.5 rounded-[2px] border font-lol-display font-bold tracking-wider uppercase text-[10px] animate-pulse ${
              voiceStatus === "recording"
                ? "bg-[#3B1016]/95 border-[#D13639] text-[#FFD0D2]"
                : "bg-[#07262B]/95 border-[#0AC8B9] text-[#CDFAFA]"
            }`}
          >
            <Mic className="w-3 h-3" />
            {voiceStatus === "recording" ? t.voiceRecording : t.voiceThinking}
          </div>
        )}

        {/* Recommended-Style Build Path (Large Item Icons) */}
        {buildPath.length > 0 ? (
          <BuildPathGrid
            items={buildPath}
            ownedItems={ownedItems}
            buildHint={latestBuildHint}
            uiLanguage={uiLang}
            compact
          />
        ) : (
          latestBuildHint && <BuildHintBadge hint={latestBuildHint} compact />
        )}

        {/* Top 3 Macro Hints Sorted by Importance Descending */}
        {top3Quests.length > 0 ? (
          <div className="space-y-1">
            <div className="flex items-center justify-between px-0.5">
              <span className="font-lol-display text-[10px] font-bold uppercase tracking-[0.1em] text-[#C8AA6E] flex items-center gap-1">
                <span className="px-1 py-0.2 rounded-[2px] bg-[#091428] border border-[#C89B3C]/70 text-[#F0E6D2] font-mono text-[9px]">
                  TAB
                </span>
                <Target className="w-3 h-3 text-[#C89B3C]" />
                {t.questsTitle} ({top3Quests.length}/3)
              </span>
              {windowMode === "fullscreen_exclusive" && (
                <span className="text-[9px] font-mono text-[#FFD0D2]">
                  {t.switchBorderlessShort}
                </span>
              )}
            </div>

            {top3Quests.map((q, idx) => {
              const st = styleFor(q.priority);
              return (
                <div
                  key={q.id}
                  className={`rounded-[2px] border px-2 py-1 shadow-sm ${st.wrap}`}
                >
                  <div className="flex items-center justify-between gap-1.5 mb-0.5">
                    <div className="flex items-center gap-1 min-w-0">
                      {st.icon}
                      <span className="font-mono text-[9px] font-bold text-[#F0E6D2] bg-[#010A13]/90 border border-[#785A28]/80 px-1 rounded-[2px]">
                        #{idx + 1}
                      </span>
                      <span
                        className={`px-1 py-0.2 rounded-[2px] text-[9px] font-bold border ${st.impBadge}`}
                      >
                        ★{q.importance || 2}
                      </span>
                      <span className="font-mono text-[9px] font-bold text-[#C8AA6E]">
                        {q.shortId || "G"}
                      </span>
                      <span className="font-mono text-[9px] text-[#A09B8C]">
                        {q.gameTime}
                      </span>
                    </div>
                    <div className="flex items-center gap-1 shrink-0">
                      {q.isMacro && (
                        <span className="text-[8px] font-mono text-[#0AC8B9] uppercase mr-0.5">
                          SCREEN 2
                        </span>
                      )}
                      <button
                        type="button"
                        title={t.overlayMarkDone}
                        aria-label={t.overlayMarkDone}
                        onMouseDown={(e) => e.stopPropagation()}
                        onClick={(e) => handleQuestAction(e, q.id, "completed")}
                        className="w-5 h-5 rounded-[2px] border border-[#2ED88B]/80 bg-[#082219] hover:bg-[#134E3A] text-[#6EE7B7] flex items-center justify-center transition-colors cursor-pointer"
                      >
                        <Check className="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        title={t.overlayRejectQuest}
                        aria-label={t.overlayRejectQuest}
                        onMouseDown={(e) => e.stopPropagation()}
                        onClick={(e) => handleQuestAction(e, q.id, "failed")}
                        className="w-5 h-5 rounded-[2px] border border-[#D13639]/80 bg-[#2B0C12] hover:bg-[#5E1C20] text-[#FFD0D2] flex items-center justify-center transition-colors cursor-pointer"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    </div>
                  </div>

                  <p
                    title={q.chat}
                    className="text-[11px] font-semibold text-[#F0E6D2] leading-snug line-clamp-2 drop-shadow-[0_1px_1px_rgba(0,0,0,0.9)]"
                  >
                    {formatOverlayQuestText(q)}
                  </p>
                </div>
              );
            })}
          </div>
        ) : (
          <div className="inline-flex items-center gap-2 px-2 py-1 rounded-[2px] bg-[#091428]/90 border border-[#785A28]/70 text-[10px] text-[#F0E6D2]">
            <Shield className="w-3.5 h-3.5 text-[#0AC8B9] shrink-0" />
            <span className="font-lol-display font-bold uppercase tracking-wider text-[#C8AA6E]">
              {phase === "in_game" ? t.overlayWatching : t.overlayReady}
            </span>
            {windowMode === "fullscreen_exclusive" && (
              <span className="text-[#FFD0D2] font-mono text-[9px]">
                · {t.switchBorderlessShort}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
