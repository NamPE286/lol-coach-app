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
  RotateCcw,
  Star,
} from "lucide-react";
import type { StratCall } from "../types";
import { BuildHintBadge } from "./ItemIcon";

interface StratFeedProps {
  strats: StratCall[];
  conversationId?: string | null;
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

const IMPORTANCE_LABELS: Record<number, { text: string; cls: string }> = {
  5: {
    text: "★5 KHẨN CẤP",
    cls: "bg-rose-500/25 text-rose-200 border-rose-400/50",
  },
  4: {
    text: "★4 CƠ HỘI",
    cls: "bg-emerald-500/25 text-emerald-200 border-emerald-400/50",
  },
  3: {
    text: "★3 QUAN TRỌNG",
    cls: "bg-amber-500/25 text-amber-200 border-amber-400/50",
  },
  2: {
    text: "★2 THƯỜNG",
    cls: "bg-cyan-500/20 text-cyan-200 border-cyan-400/40",
  },
  1: {
    text: "★1 NHẸ",
    cls: "bg-slate-700/50 text-slate-300 border-slate-600",
  },
};

export const StratFeed: React.FC<StratFeedProps> = ({
  strats,
  conversationId,
  onUpdateGoalStatus,
}) => {
  const [filter, setFilter] = useState<GoalFilter>("all");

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
        return <Flame className="w-4 h-4 text-rose-400 shrink-0" />;
      case "opportunity":
        return <Sparkles className="w-4 h-4 text-emerald-400 shrink-0" />;
      case "warn":
        return <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />;
      default:
        return <Info className="w-4 h-4 text-cyan-400 shrink-0" />;
    }
  };

  const cardContainerStyle = (s: StratCall) => {
    if (s.status === "completed") {
      return "border-emerald-500/40 bg-emerald-950/20 opacity-85";
    }
    if (s.status === "failed") {
      return "border-rose-500/35 bg-rose-950/15 opacity-70";
    }
    switch (s.priority) {
      case "danger":
        return "border-rose-500/70 bg-rose-950/35 shadow-sm shadow-rose-950/40";
      case "opportunity":
        return "border-emerald-500/70 bg-emerald-950/30 shadow-sm shadow-emerald-950/40";
      case "warn":
        return "border-amber-500/60 bg-amber-950/25";
      default:
        return "border-[#25314d] bg-[#161f33]/80";
    }
  };

  return (
    <div className="rounded-xl bg-[#111827] border border-[#25314d] p-4 flex flex-col min-h-0 flex-1">
      <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="text-sm font-bold tracking-wide text-[#f0e6d2] uppercase flex items-center gap-1.5">
            <Star className="w-4 h-4 text-[#c8aa6e]" /> Mục tiêu chiến thuật
          </h2>
          <div className="flex items-center gap-1 text-[11px]">
            {(
              [
                { id: "all", label: `Tất cả (${counts.all})` },
                { id: "pending", label: `Chưa làm (${counts.pending})` },
                { id: "completed", label: `Làm được (${counts.completed})` },
                { id: "failed", label: `Không đạt (${counts.failed})` },
              ] as Array<{ id: GoalFilter; label: string }>
            ).map((tab) => (
              <button
                key={tab.id}
                onClick={() => setFilter(tab.id)}
                className={`px-2 py-0.5 rounded-md border font-medium transition ${
                  filter === tab.id
                    ? "bg-[#c8aa6e]/20 border-[#c8aa6e] text-[#f0e6d2]"
                    : "bg-[#161f33] border-[#25314d] text-slate-400 hover:text-slate-200"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>
        {conversationId && (
          <span
            className="text-[10px] font-mono text-slate-500 truncate max-w-[180px]"
            title={conversationId}
          >
            conv: {conversationId.slice(0, 8)}...
          </span>
        )}
      </div>

      <div className="space-y-2.5 overflow-y-auto pr-1 flex-1">
        {sortedStrats.length === 0 ? (
          <div className="py-12 text-center text-slate-500 text-sm">
            Các mục tiêu chiến thuật (đã sort theo độ quan trọng) sẽ hiển thị khi trận bắt đầu.
          </div>
        ) : (
          sortedStrats.map((s) => {
            const impMeta =
              IMPORTANCE_LABELS[s.importance || 2] ?? IMPORTANCE_LABELS[2];
            const status = s.status || "pending";
            return (
              <div
                key={s.id}
                className={`rounded-xl border p-3 transition ${cardContainerStyle(s)}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {priorityIcon(s.priority)}
                    <span className="px-1.5 py-0.5 rounded bg-[#0a0e17] border border-[#25314d] font-mono text-[10px] font-bold text-slate-300">
                      {s.shortId || "G"}
                    </span>
                    <span className="font-mono text-xs font-bold text-[#c8aa6e]">
                      {s.gameTime}
                    </span>
                    <span
                      className={`px-2 py-0.5 rounded text-[10px] font-bold border ${impMeta.cls}`}
                    >
                      {impMeta.text}
                    </span>

                    {status === "completed" ? (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[10px] font-bold bg-emerald-500/25 text-emerald-200 border border-emerald-400/50">
                        <CheckCircle2 className="w-3 h-3" /> LÀM ĐƯỢC
                      </span>
                    ) : status === "failed" ? (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[10px] font-bold bg-rose-500/20 text-rose-300 border border-rose-500/40">
                        <XCircle className="w-3 h-3" /> KHÔNG ĐẠT
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[10px] font-bold bg-amber-500/20 text-amber-200 border border-amber-400/40">
                        <Clock className="w-3 h-3" /> CHƯA LÀM
                      </span>
                    )}

                    {s.isMacro && (
                      <span className="px-1.5 py-0.5 rounded text-[10px] font-bold uppercase bg-cyan-500/20 text-cyan-200 border border-cyan-400/40">
                        MACRO
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-1.5">
                    <span className="text-[10px] text-slate-400 font-mono mr-1">
                      {s.trigger} · {s.latencyMs}ms
                    </span>
                    {onUpdateGoalStatus && (
                      <div className="flex items-center gap-1">
                        {status !== "completed" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "completed")}
                            title="Đánh dấu Làm được"
                            className="p-1 rounded bg-emerald-600/20 hover:bg-emerald-600/40 text-emerald-300 border border-emerald-500/30"
                          >
                            <CheckCircle2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                        {status !== "failed" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "failed")}
                            title="Đánh dấu Không đạt"
                            className="p-1 rounded bg-rose-600/20 hover:bg-rose-600/40 text-rose-300 border border-rose-500/30"
                          >
                            <XCircle className="w-3.5 h-3.5" />
                          </button>
                        )}
                        {status !== "pending" && (
                          <button
                            onClick={() => onUpdateGoalStatus(s.id, "pending")}
                            title="Đặt lại Chưa làm"
                            className="p-1 rounded bg-slate-700/40 hover:bg-slate-700 text-slate-300 border border-slate-600"
                          >
                            <RotateCcw className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                </div>

                <p
                  className={`text-sm font-medium leading-snug whitespace-pre-line ${
                    status === "failed"
                      ? "line-through text-slate-400"
                      : "text-slate-100"
                  }`}
                >
                  {s.chat}
                </p>

                {s.statusReason && (
                  <p className="mt-1 text-[11px] italic text-slate-300">
                    Kết quả: {s.statusReason}
                  </p>
                )}

                {s.buildHint && (
                  <div className="mt-2">
                    <BuildHintBadge hint={s.buildHint} />
                  </div>
                )}

                {s.tts && (
                  <div className="mt-2 flex items-center gap-1.5 text-xs text-slate-300">
                    <Volume2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                    <span className="font-mono text-emerald-200">"{s.tts}"</span>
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
