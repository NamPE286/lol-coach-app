import React from "react";
import { Radio } from "lucide-react";
import type { TrackedEvent, VisionInsight } from "../types";

interface EventTimelineProps {
  events: TrackedEvent[];
  lastTab: VisionInsight | null;
}

export const EventTimeline: React.FC<EventTimelineProps> = ({
  events,
  lastTab,
}) => {
  const colorFor = (sev: string) => {
    switch (sev) {
      case "danger":
        return "text-rose-300 border-l-rose-500";
      case "opportunity":
        return "text-emerald-300 border-l-emerald-500";
      case "warn":
        return "text-amber-300 border-l-amber-400";
      default:
        return "text-slate-300 border-l-slate-500";
    }
  };

  return (
    <div className="rounded-xl bg-[#111827] border border-[#25314d] p-3 flex flex-col min-h-0 flex-1">
      <div className="flex items-center justify-between mb-2">
        <h3 className="text-xs font-bold uppercase tracking-wider text-[#c8aa6e] flex items-center gap-1.5">
          <Radio className="w-3.5 h-3.5" /> Event Feed & TAB
        </h3>
        <span className="text-[10px] text-slate-500 font-mono">
          {events.length} events
        </span>
      </div>

      {lastTab && (
        <div className="mb-2.5 p-2 rounded-lg bg-cyan-950/30 border border-cyan-500/30 text-[11px]">
          <div className="flex items-center justify-between text-cyan-300 font-semibold mb-0.5">
            <span>TAB Scoreboard ({lastTab.gameTime})</span>
            <span className="font-mono text-[10px]">{lastTab.latencyMs}ms</span>
          </div>
          {lastTab.objectiveTimers && (
            <p className="text-slate-200">Timers: {lastTab.objectiveTimers}</p>
          )}
          <p className="text-slate-300">{lastTab.summary}</p>
        </div>
      )}

      <div className="space-y-1.5 overflow-y-auto pr-1 flex-1 max-h-72">
        {events.length === 0 ? (
          <p className="text-xs text-slate-500 py-4 text-center">
            No tracked events yet
          </p>
        ) : (
          [...events].reverse().map((ev) => (
            <div
              key={ev.id}
              className={`pl-2.5 py-1 border-l-2 bg-[#161f33]/50 rounded-r text-xs ${colorFor(
                ev.severity
              )}`}
            >
              <span className="font-mono text-[10px] text-slate-400 mr-1.5">
                [{ev.gameTime}]
              </span>
              <span>{ev.summary}</span>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
