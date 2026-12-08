import React, { useMemo, useState } from "react";
import {
  Volume2,
  Sparkles,
  AlertTriangle,
  Flame,
  Info,
  CheckCircle2,
  XCircle,
  Clock,
  Mic,
  RotateCcw,
  Star,
} from "lucide-react";
import type { StratCall } from "../types";
import { BuildHintBadge } from "./ItemIcon";
import { getUiStrings } from "../i18n";

interface StratFeedProps {
  strats: StratCall[];
  conversationId?: string | null;
  uiLanguage: string;
  onUpdateGoalStatus?: (
    id: string,
    status: "pending" | "completed" | "failed"
  ) => void;
}

type GoalFilter = "all" | "pending" | "completed" | "failed";

const STATUS_ORDER: Record<string, number> = {
  pending: 0,
  completed: 1,
  failed: 2,
};

export const StratFeed: React.FC<StratFeedProps> = ({
  strats,
  conversationId,
  uiLanguage,
  onUpdateGoalStatus,
}) => {
  const [filter, setFilter] = useState<GoalFilter>("all");
  const t = getUiStrings(uiLanguage);

  const IMPORTANCE_LABELS: Record<number, { text: string; cls: string }> = {
    5: {
      text: t.imp5,
      cls: "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]",
    },
    4: {
      text: t.imp4,
      cls: "bg-[#07262B] text-[#CDFAFA] border-[#0AC8B9]",
    },
    3: {
      text: t.imp3,
      cls: "bg-[#2A1F0B] text-[#F0E6D2] border-[#C89B3C]",
    },
    2: {
      text: t.imp2,
      cls: "bg-[#091428] text-[#C8AA6E] border-[#785A28]",
    },
    1: {
      text: t.imp1,
      cls: "bg-[#010A13] text-[#A09B8C] border-[#463714]",
    },
  };

  const counts = useMemo(() => {
    let pending = 0;
    let completed = 0;
    let failed = 0;
    for (const s of strats) {
      if (s.status === "completed") completed += 1;
      else if (s.status === "failed") failed += 1;
      else pending += 1;
    }
    return { pending, completed, failed, all: strats.length };
  }, [strats]);

  const sortedStrats = useMemo(() => {
    const filtered =
      filter === "all"
        ? strats
        : strats.filter((s) => (s.status || "pending") === filter);

    return [...filtered].sort((a, b) => {
      const stA = STATUS_ORDER[a.status || "pending"] ?? 0;
      const stB = STATUS_ORDER[b.status || "pending"] ?? 0;
      if (stA !== stB) return stA - stB;

      const impA = a.importance || 2;
      const impB = b.importance || 2;
      if (impA !== impB) return impB - impA;

      return (b.createdGameSecs || 0) - (a.createdGameSecs || 0);
    });
  }, [strats, filter]);

  const priorityIcon = (priority: string) => {
    switch (priority) {
      case "danger":
        return <Flame className="w-4 h-4 text-[#D13639] shrink-0" />;
      case "opportunity":
        return <Sparkles className="w-4 h-4 text-[#0AC8B9] shrink-0" />;
      case "warn":
        return <AlertTriangle className="w-4 h-4 text-[#C89B3C] shrink-0" />;
      default:
        return <Info className="w-4 h-4 text-[#C8AA6E] shrink-0" />;
    }
  };

  const cardContainerStyle = (s: StratCall) => {
    if (s.status === "completed") {
      return "border-[#1E6E52] border-l-[3px] border-l-[#2ED88B] bg-[#071D17]/80 opacity-85";
    }
    if (s.status === "failed") {
      return "border-[#5E1C20] border-l-[3px] border-l-[#D13639]/70 bg-[#1B090D]/65 opacity-70";
    }
    switch (s.priority) {
      case "danger":
        return "border-[#D13639]/80 border-l-[3px] border-l-[#D13639] bg-gradient-to-r from-[#2B0C12]/90 to-[#091428]/95";
      case "opportunity":
        return "border-[#0AC8B9]/75 border-l-[3px] border-l-[#0AC8B9] bg-gradient-to-r from-[#07232A]/90 to-[#091428]/95";
      case "warn":
        return "border-[#C89B3C]/75 border-l-[3px] border-l-[#C89B3C] bg-gradient-to-r from-[#241B0A]/85 to-[#091428]/95";
      default:
        return "border-[#785A28]/75 border-l-[3px] border-l-[#C8AA6E] bg-[#0A1428]/90";
    }
  };

  return (
    <div className="hex-panel p-4 flex flex-col min-h-0 flex-1">
      <div className="flex flex-wrap items-center justify-between gap-2 pb-2.5 mb-3 border-b border-[#463714]/80">
        <div className="flex flex-wrap items-center gap-2.5">
          <h2 className="font-lol-display text-sm font-bold tracking-[0.09em] text-[#F0E6D2] uppercase flex items-center gap-1.5">
            <Star className="w-4 h-4 text-[#C89B3C]" /> {t.goalsTitle}
          </h2>
          <div className="flex items-center gap-1 text-[11px]">
            {(
              [
                { id: "all", label: `${t.filterAll} (${counts.all})` },
                { id: "pending", label: `${t.filterPending} (${counts.pending})` },
                { id: "completed", label: `${t.filterCompleted} (${counts.completed})` },
                { id: "failed", label: `${t.filterFailed} (${counts.failed})` },
              ] as Array<{ id: GoalFilter; label: string }>
            ).map((tab) => (
              <button
                key={tab.id}
                onClick={() => setFilter(tab.id)}
                className={`px-2.5 py-0.5 rounded-[2px] border font-semibold transition ${
                  filter === tab.id
                    ? "bg-[#C89B3C]/20 border-[#C89B3C] text-[#F0E6D2]"
                    : "bg-[#010A13] border-[#463714] text-[#A09B8C] hover:text-[#F0E6D2] hover:border-[#785A28]"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>
        {conversationId && (
          <span
            className="text-[10px] font-mono text-[#A09B8C] truncate max-w-[180px]"
            title={conversationId}
          >
            conv: {conversationId.slice(0, 8)}...
          </span>
        )}
      </div>

      <div className="space-y-2.5 overflow-y-auto pr-1 flex-1">
        {sortedStrats.length === 0 ? (
          <div className="py-12 text-center text-[#A09B8C] text-sm">
            {t.goalsEmpty}
          </div>
        ) : (
          sortedStrats.map((s) => {
            const impMeta =
              IMPORTANCE_LABELS[s.importance || 2] ?? IMPORTANCE_LABELS[2];
            const status = s.status || "pending";
            return (
              <div
                key={s.id}
                className={`rounded-[2px] border p-3 transition ${cardContainerStyle(
                  s
                )}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {priorityIcon(s.priority)}
                    <span className="px-1.5 py-0.5 rounded-[2px] bg-[#010A13] border border-[#785A28] font-mono text-[10px] font-bold text-[#F0E6D2]">
                      {s.shortId || "G"}
                    </span>
                    <span className="font-mono text-xs font-bold text-[#C8AA6E]">
                      {s.gameTime}
                    </span>
                    <span
                      className={`px-2 py-0.5 rounded-[2px] text-[10px] font-bold border ${impMeta.cls}`}
                    >
                      {impMeta.text}
                    </span>

                    {status === "completed" ? (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] text-[10px] font-bold bg-[#0E3629] text-[#6EE7B7] border border-[#2ED88B]/60">
                        <CheckCircle2 className="w-3 h-3" /> {t.statusCompleted}
                      </span>
                    ) : status === "failed" ? (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] text-[10px] font-bold bg-[#3B1016] text-[#FFD0D2] border border-[#D13639]/60">
                        <XCircle className="w-3 h-3" /> {t.statusFailed}
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] text-[10px] font-bold bg-[#2A1F0B] text-[#F0E6D2] border border-[#C89B3C]/70">
                        <Clock className="w-3 h-3 text-[#C89B3C]" /> {t.statusPending}
                      </span>
                    )}

                    {s.isMacro && (
                      <span className="px-1.5 py-0.5 rounded-[2px] text-[10px] font-bold uppercase bg-[#071C28] text-[#CDFAFA] border border-[#0AC8B9]/60">
                        MACRO
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-1.5">
                    <span className="text-[10px] text-[#A09B8C] font-mono mr-1">
                      {s.trigger} · {s.latencyMs}ms
                    </span>
                    {onUpdateGoalStatus && (
                      <div className="flex items-center gap-1">
                        {status !== "completed" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "completed")}
                            className="p-1 rounded-[2px] bg-[#0E3629] hover:bg-[#16523F] text-[#6EE7B7] border border-[#2ED88B]/50"
                          >
                            <CheckCircle2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                        {status !== "failed" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "failed")}
                            className="p-1 rounded-[2px] bg-[#3B1016] hover:bg-[#541720] text-[#FFD0D2] border border-[#D13639]/50"
                          >
                            <XCircle className="w-3.5 h-3.5" />
                          </button>
                        )}
                        {status !== "pending" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "pending")}
                            className="hex-btn p-1 text-[#A09B8C] hover:text-[#F0E6D2]"
                          >
                            <RotateCcw className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                </div>

                {s.playerSaid && (
                  <div className="mb-1.5 flex items-center gap-1.5 px-2 py-1 rounded-[2px] bg-[#071C28]/85 border border-[#0AC8B9]/40 text-xs text-[#CDFAFA]">
                    <Mic className="w-3.5 h-3.5 text-[#0AC8B9] shrink-0" />
                    <span className="font-semibold text-[#C8AA6E]">
                      {t.youSaidLabel}:
                    </span>
                    <span className="italic">"{s.playerSaid}"</span>
                  </div>
                )}

                <p
                  className={`text-sm font-medium leading-snug whitespace-pre-line ${
                    status === "failed"
                      ? "line-through text-[#A09B8C]"
                      : "text-[#F0E6D2]"
                  }`}
                >
                  {s.chat}
                </p>

                {s.statusReason && (
                  <p className="mt-1 text-[11px] italic text-[#C8AA6E]">
                    {t.resultLabel} {s.statusReason}
                  </p>
                )}

                {s.buildHint && (
                  <div className="mt-2">
                    <BuildHintBadge hint={s.buildHint} />
                  </div>
                )}

                {s.tts && (
                  <div className="mt-2 flex items-center gap-1.5 text-xs">
                    <Volume2 className="w-3.5 h-3.5 text-[#0AC8B9] shrink-0" />
                    <span className="font-mono text-[#CDFAFA]">"{s.tts}"</span>
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
