import React from "react";
import { Award, Clock, Database, Trash2 } from "lucide-react";
import type { MatchHistoryEntry } from "../types";
import { ChampionAvatar } from "./ChampionAvatar";
import { getUiStrings } from "../i18n";

interface MatchHistorySidebarProps {
  entries: MatchHistoryEntry[];
  activeId?: string | null;
  uiLanguage: string;
  onSelect: (id: string) => void;
  onDelete: (id: string) => void;
}

export const MatchHistorySidebar: React.FC<MatchHistorySidebarProps> = ({
  entries,
  activeId,
  uiLanguage,
  onSelect,
  onDelete,
}) => {
  const t = getUiStrings(uiLanguage);

  return (
    <aside className="hex-panel p-3 flex flex-col min-h-0 lg:w-72 xl:w-80 shrink-0">
      <div className="flex items-center justify-between pb-2 mb-2.5 border-b border-[#463714]/80">
        <h3 className="font-lol-display text-xs font-bold uppercase tracking-[0.09em] text-[#C8AA6E] flex items-center gap-1.5">
          <Database className="w-3.5 h-3.5 text-[#0AC8B9]" />
          {t.matchHistoryTitle}
        </h3>
        <span className="px-2 py-0.5 rounded-[2px] bg-[#010A13] border border-[#785A28]/80 font-mono text-[10px] text-[#F0E6D2]">
          {entries.length} {t.matchesCount}
        </span>
      </div>

      {entries.length === 0 ? (
        <div className="py-8 px-3 text-center text-xs text-[#A09B8C] leading-relaxed">
          {t.noSavedMatches}
        </div>
      ) : (
        <div className="space-y-2 overflow-y-auto pr-1 flex-1">
          {entries.map((m) => {
            const isActive = activeId === m.id;
            const win = m.matchResult === "WIN";
            const loss = m.matchResult === "LOSS";
            return (
              <div
                key={m.id}
                onClick={() => onSelect(m.id)}
                className={`group rounded-[2px] border p-2.5 cursor-pointer transition ${
                  isActive
                    ? "bg-[#1B1609]/95 border-[#C89B3C] shadow-[0_0_10px_rgba(200,155,60,0.28)]"
                    : "hex-card hover:border-[#C8AA6E]/80"
                }`}
              >
                <div className="flex items-start gap-2.5">
                  <ChampionAvatar
                    champion={m.champion}
                    isMe
                    isAlly
                    size="sm"
                  />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center justify-between gap-1">
                      <span className="font-bold text-xs text-[#F0E6D2] truncate">
                        {m.champion || "Match"}
                      </span>
                      <div className="flex items-center gap-1 shrink-0">
                        {m.insightGrade && (
                          <span className="px-1.5 py-0.2 rounded-[2px] bg-[#07262B] border border-[#0AC8B9]/60 text-[10px] font-bold text-[#CDFAFA] flex items-center gap-0.5">
                            <Award className="w-2.5 h-2.5" />
                            {m.insightGrade}
                          </span>
                        )}
                        <button
                          type="button"
                          title={t.deleteMatchTooltip}
                          onClick={(e) => {
                            e.stopPropagation();
                            onDelete(m.id);
                          }}
                          className="opacity-65 group-hover:opacity-100 p-1 rounded-[2px] text-[#A09B8C] hover:text-[#FFD0D2] hover:bg-[#3B1016] transition cursor-pointer"
                        >
                          <Trash2 className="w-3 h-3" />
                        </button>
                      </div>
                    </div>

                    <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[10px] font-mono">
                      {(win || loss) && (
                        <span
                          className={`px-1 py-0.2 rounded-[2px] font-bold border ${
                            win
                              ? "bg-[#082219] text-[#6EE7B7] border-[#2ED88B]/60"
                              : "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]/60"
                          }`}
                        >
                          {win ? t.victoryLabel : t.defeatLabel}
                        </span>
                      )}
                      <span className="text-[#F0E6D2] font-semibold">
                        {m.kda}
                      </span>
                      <span className="text-[#C8AA6E]">{m.cs} CS</span>
                      <span className="text-[#A09B8C] flex items-center gap-0.5">
                        <Clock className="w-2.5 h-2.5" />
                        {m.duration}
                      </span>
                    </div>

                    {m.insightHeadline ? (
                      <p className="mt-1 text-[10px] text-[#CDFAFA] line-clamp-1">
                        {m.insightHeadline}
                      </p>
                    ) : (
                      <p className="mt-1 text-[10px] text-[#A09B8C] font-mono">
                        {m.playedAt} · {m.gameMode}
                      </p>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </aside>
  );
};
