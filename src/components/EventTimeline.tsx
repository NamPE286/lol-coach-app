import React from "react";
import { Radio } from "lucide-react";
import type { TrackedEvent, VisionInsight } from "../types";
import { getUiStrings } from "../i18n";

interface EventTimelineProps {
  events: TrackedEvent[];
  lastTab: VisionInsight | null;
  uiLanguage: string;
}

export const EventTimeline: React.FC<EventTimelineProps> = ({
  events,
  lastTab,
  uiLanguage,
}) => {
  const t = getUiStrings(uiLanguage);

  const colorFor = (sev: string) => {
    switch (sev) {
      case "danger":
        return "text-[#FFD0D2] border-l-[#D13639] bg-[#D13639]/10";
      case "opportunity":
        return "text-[#CDFAFA] border-l-[#0AC8B9] bg-[#0AC8B9]/10";
      case "warn":
        return "text-[#F0E6D2] border-l-[#C89B3C] bg-[#C89B3C]/10";
      default:
        return "text-[#E4DBC8] border-l-[#785A28] bg-[#0A1428]/80";
    }
  };

  return (
    <div className="hex-panel p-3.5 flex flex-col min-h-0 flex-1">
      <div className="flex items-center justify-between pb-2 mb-2.5 border-b border-[#463714]/80">
        <h3 className="font-lol-display text-xs font-bold uppercase tracking-[0.1em] text-[#C8AA6E] flex items-center gap-1.5">
          <Radio className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.eventFeedTitle}
        </h3>
        <span className="text-[10px] text-[#A09B8C] font-mono">
          {events.length} {t.eventsUnit}
        </span>
      </div>

      {lastTab && (
        <div className="mb-3 p-2.5 rounded-[2px] bg-[#071C28]/90 border border-[#0AC8B9]/50 text-[11px]">
          <div className="flex items-center justify-between text-[#0AC8B9] font-bold uppercase tracking-wider mb-1">
            <span>
              {t.tabBoardLabel} ({lastTab.gameTime})
            </span>
            <span className="font-mono text-[10px] text-[#CDFAFA]">
              {lastTab.latencyMs}ms
            </span>
          </div>
          {lastTab.objectiveTimers && (
            <p className="text-[#F0E6D2] font-medium">
              Timers: {lastTab.objectiveTimers}
            </p>
          )}
          <p className="text-[#A09B8C] mt-0.5 leading-snug">{lastTab.summary}</p>
        </div>
      )}

      <div className="space-y-1.5 overflow-y-auto pr-1 flex-1">
        {events.length === 0 ? (
          <p className="text-xs text-[#A09B8C] py-6 text-center italic">
            {t.noEventsYet}
          </p>
        ) : (
          [...events].reverse().map((ev) => (
            <div
              key={ev.id}
              className={`pl-2.5 pr-2 py-1.5 border border-[#463714]/60 border-l-2 rounded-[2px] text-xs ${colorFor(
                ev.severity
              )}`}
            >
              <span className="font-mono text-[10px] text-[#C8AA6E] mr-1.5">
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
