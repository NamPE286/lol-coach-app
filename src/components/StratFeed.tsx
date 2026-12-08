import React from "react";
import {
  Volume2,
  Sparkles,
  AlertTriangle,
  Flame,
  Info,
  Compass,
} from "lucide-react";
import type { StratCall } from "../types";

interface StratFeedProps {
  strats: StratCall[];
  conversationId?: string | null;
}

export const StratFeed: React.FC<StratFeedProps> = ({
  strats,
  conversationId,
}) => {
  const badgeStyle = (priority: string) => {
    switch (priority) {
      case "danger":
        return {
          border: "border-rose-500/60 bg-rose-950/30",
          pill: "bg-rose-500/20 text-rose-300 border-rose-500/40",
          icon: <Flame className="w-4 h-4 text-rose-400" />,
        };
      case "opportunity":
        return {
          border: "border-emerald-500/60 bg-emerald-950/25",
          pill: "bg-emerald-500/20 text-emerald-300 border-emerald-500/40",
          icon: <Sparkles className="w-4 h-4 text-emerald-400" />,
        };
      case "warn":
        return {
          border: "border-amber-500/60 bg-amber-950/25",
          pill: "bg-amber-500/20 text-amber-300 border-amber-500/40",
          icon: <AlertTriangle className="w-4 h-4 text-amber-400" />,
        };
      default:
        return {
          border: "border-[#25314d] bg-[#161f33]/70",
          pill: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30",
          icon: <Info className="w-4 h-4 text-cyan-400" />,
        };
    }
  };

  return (
    <div className="rounded-xl bg-[#111827] border border-[#25314d] p-4 flex flex-col min-h-0 flex-1">
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <h2 className="text-sm font-bold tracking-wide text-[#f0e6d2] uppercase">
            Live Strat Calls
          </h2>
          <span className="text-[11px] px-2 py-0.5 rounded bg-[#161f33] text-slate-400 border border-[#25314d]">
            Event-driven + 15s periodic
          </span>
        </div>
        {conversationId && (
          <span
            className="text-[10px] font-mono text-slate-500 truncate max-w-[220px]"
            title={conversationId}
          >
            conv: {conversationId.slice(0, 8)}...
          </span>
        )}
      </div>

      <div className="space-y-2.5 overflow-y-auto pr-1 flex-1">
        {strats.length === 0 ? (
          <div className="py-12 text-center text-slate-500 text-sm">
            Strategy callouts will stream here once the match starts.
          </div>
        ) : (
          strats.map((s) => {
            const st = badgeStyle(s.priority);
            return (
              <div
                key={s.id}
                className={`rounded-xl border p-3 transition ${st.border}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
                  <div className="flex items-center gap-2">
                    {st.icon}
                    <span className="font-mono text-xs font-bold text-[#c8aa6e]">
                      {s.gameTime}
                    </span>
                    <span
                      className={`px-2 py-0.5 rounded text-[10px] font-bold uppercase border ${st.pill}`}
                    >
                      {s.priority}
                    </span>
                    {s.isMacro && (
                      <span className="px-2 py-0.5 rounded text-[10px] font-bold uppercase bg-cyan-500/20 text-cyan-200 border border-cyan-400/40">
                        MACRO (SCREEN 2)
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-2 text-[11px] text-slate-400 font-mono">
                    <span>{s.trigger}</span>
                    <span>· {s.latencyMs}ms</span>
                  </div>
                </div>

                <p className="text-sm font-medium text-slate-100 leading-snug whitespace-pre-line">
                  {s.chat}
                </p>

                {s.buildHint && (
                  <div className="mt-2 inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#c8aa6e]/15 border border-[#c8aa6e]/40 text-xs text-[#f0e6d2]">
                    <Compass className="w-3.5 h-3.5 text-[#c8aa6e] shrink-0" />
                    <span>{s.buildHint}</span>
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
