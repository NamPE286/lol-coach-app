import React from "react";
import { ArrowLeftRight, Ban, Clock, Loader2, Shield, Sparkles, Swords } from "lucide-react";
import type { ChampSelectAdvice, ChampSelectSnapshot } from "../types";
import { ChampionAvatar } from "./ChampionAvatar";
import { getUiStrings } from "../i18n";

interface ChampSelectPanelProps {
  champSelect: ChampSelectSnapshot;
  advice: ChampSelectAdvice | null;
  uiLanguage: string;
}

export const ChampSelectPanel: React.FC<ChampSelectPanelProps> = ({
  champSelect,
  advice,
  uiLanguage,
}) => {
  const t = getUiStrings(uiLanguage);

  return (
    <div className="hex-panel-gold p-4 space-y-3">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-[#785A28]/70">
        <div className="flex items-center gap-2.5">
          <Swords className="w-4 h-4 text-[#C89B3C]" />
          <h2 className="font-lol-display text-sm font-bold uppercase tracking-[0.12em] text-[#F0E6D2]">
            {t.champSelectTitle}
          </h2>
          {champSelect.phaseTimer && (
            <span className="px-2 py-0.5 rounded-[2px] bg-[#010A13] border border-[#785A28] font-mono text-[10px] text-[#C8AA6E] uppercase">
              {champSelect.phaseTimer}
            </span>
          )}
          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[2px] bg-[#091428] border border-[#463714] font-mono text-[10px] text-[#F0E6D2]">
            <Clock className="w-3 h-3 text-[#0AC8B9]" /> {champSelect.timeLeftSecs}s
          </span>
        </div>

        <div className="flex items-center gap-2">
          {champSelect.myPosition && (
            <span className="px-2 py-0.5 rounded-[2px] bg-[#07262B] border border-[#0AC8B9]/60 font-mono text-[10px] font-bold text-[#CDFAFA]">
              {champSelect.myPosition}
            </span>
          )}
          {champSelect.myTurn === "ban" && (
            <span className="px-2.5 py-0.5 rounded-[2px] bg-[#3B1016] border border-[#D13639] text-[#FFD0D2] font-bold text-[10px] uppercase animate-pulse">
              {t.yourTurnBan}
            </span>
          )}
          {champSelect.myTurn === "pick" && (
            <span className="px-2.5 py-0.5 rounded-[2px] bg-[#2A1F0B] border border-[#C89B3C] text-[#F0E6D2] font-bold text-[10px] uppercase animate-pulse">
              {t.yourTurnPick}
            </span>
          )}
        </div>
      </div>

      {/* 5v5 Draft Roster + Bans */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <div className="rounded-[2px] bg-[#061523]/90 border border-[#0AC8B9]/40 p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-[#0AC8B9]">
            <span>{t.allyDraft}</span>
            {champSelect.allyBans.length > 0 && (
              <span className="font-mono text-[#A09B8C] flex items-center gap-1">
                <Ban className="w-3 h-3 text-[#D13639]" /> {champSelect.allyBans.join(", ")}
              </span>
            )}
          </div>
          <div className="space-y-1">
            {champSelect.allies.map((slot) => {
              const displayChamp = slot.champion || slot.hover || "?";
              return (
                <div
                  key={`ally-${slot.cellId}-${slot.pickOrder}`}
                  className={`flex items-center justify-between gap-2 px-2 py-1 rounded-[2px] border text-xs ${
                    slot.isMe
                      ? "bg-[#1C1608]/90 border-[#C89B3C]"
                      : slot.isPicking
                      ? "bg-[#092434]/90 border-[#0AC8B9]"
                      : "bg-[#010A13]/70 border-[#463714]/70"
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="font-mono text-[10px] text-[#C8AA6E] w-4">
                      #{slot.pickOrder}
                    </span>
                    <ChampionAvatar
                      champion={displayChamp === "?" ? "" : displayChamp}
                      isMe={slot.isMe}
                      isAlly
                      size="sm"
                    />
                    <span className="truncate font-semibold text-[#F0E6D2]">
                      {slot.champion
                        ? slot.champion
                        : slot.hover
                        ? `${slot.hover} (Hover)`
                        : "..."}
                    </span>
                  </div>
                  <span className="px-1.5 py-0.5 rounded-[2px] bg-[#091428] border border-[#463714] font-mono text-[9px] text-[#C8AA6E]">
                    {slot.position || "FLEX"}
                  </span>
                </div>
              );
            })}
          </div>
        </div>

        <div className="rounded-[2px] bg-[#16080C]/85 border border-[#D13639]/40 p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-[#FFD0D2]">
            <span>{t.enemyDraft}</span>
            {champSelect.enemyBans.length > 0 && (
              <span className="font-mono text-[#A09B8C] flex items-center gap-1">
                <Ban className="w-3 h-3 text-[#D13639]" /> {champSelect.enemyBans.join(", ")}
              </span>
            )}
          </div>
          <div className="space-y-1">
            {champSelect.enemies.map((slot) => (
              <div
                key={`enemy-${slot.cellId}-${slot.pickOrder}`}
                className={`flex items-center justify-between gap-2 px-2 py-1 rounded-[2px] border text-xs ${
                  slot.isPicking
                    ? "bg-[#310E14]/90 border-[#D13639]"
                    : "bg-[#010A13]/70 border-[#463714]/70"
                }`}
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span className="font-mono text-[10px] text-[#A09B8C] w-4">
                    #{slot.pickOrder}
                  </span>
                  <ChampionAvatar
                    champion={slot.champion}
                    isAlly={false}
                    size="sm"
                  />
                  <span className="truncate font-semibold text-[#F0E6D2]">
                    {slot.champion || "..."}
                  </span>
                </div>
                {slot.position && (
                  <span className="px-1.5 py-0.5 rounded-[2px] bg-[#091428] border border-[#463714] font-mono text-[9px] text-[#A09B8C]">
                    {slot.position}
                  </span>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Coach Draft Advice */}
      {advice ? (
        <div className="space-y-2.5 pt-1">
          {advice.headline && (
            <div className="px-3 py-2 rounded-[2px] bg-[#071C28] border border-[#0AC8B9]/60 text-xs font-semibold text-[#CDFAFA] flex items-center justify-between gap-2">
              <span className="flex items-center gap-1.5">
                <Sparkles className="w-3.5 h-3.5 text-[#C89B3C] shrink-0" />
                {advice.headline}
              </span>
              <span className="font-mono text-[10px] text-[#A09B8C] shrink-0">
                {advice.timestamp} · {advice.latencyMs}ms
              </span>
            </div>
          )}

          {advice.suggestedPicks.length > 0 && (
            <div>
              <div className="text-[10px] font-bold uppercase tracking-wider text-[#C89B3C] mb-1.5">
                {t.suggestedPicksTitle}
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                {advice.suggestedPicks.map((p, i) => (
                  <div
                    key={`${p.champion}-${i}`}
                    className="flex items-start gap-2.5 p-2 rounded-[2px] bg-[#091428]/95 border border-[#C89B3C]/70"
                  >
                    <ChampionAvatar champion={p.champion} isAlly size="sm" />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 flex-wrap">
                        <span className="font-bold text-xs text-[#F0E6D2]">
                          {p.champion}
                        </span>
                        {p.role && (
                          <span className="px-1 py-0.2 rounded-[2px] bg-[#1E1708] border border-[#C89B3C] text-[9px] font-bold text-[#C8AA6E] uppercase">
                            {p.role}
                          </span>
                        )}
                      </div>
                      <p className="text-[11px] text-[#E4DBC8] leading-snug mt-0.5">
                        {p.reason}
                      </p>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            {advice.swapStrategy && (
              <div className="p-2.5 rounded-[2px] bg-[#1F1707]/90 border border-[#C89B3C]/80">
                <div className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-[#C89B3C] mb-1">
                  <ArrowLeftRight className="w-3.5 h-3.5" /> {t.swapStrategyTitle}
                </div>
                <p className="text-xs text-[#F0E6D2] leading-snug">
                  {advice.swapStrategy}
                </p>
              </div>
            )}

            {(advice.compAnalysis || advice.suggestedBans.length > 0) && (
              <div className="p-2.5 rounded-[2px] bg-[#061523]/90 border border-[#785A28]/70 space-y-1.5">
                {advice.suggestedBans.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                    <span className="font-bold uppercase tracking-wider text-[10px] text-[#FFD0D2] flex items-center gap-1">
                      <Ban className="w-3 h-3 text-[#D13639]" /> {t.suggestedBansTitle}:
                    </span>
                    {advice.suggestedBans.map((b, i) => (
                      <span
                        key={`${b}-${i}`}
                        className="px-1.5 py-0.5 rounded-[2px] bg-[#3B1016] border border-[#D13639]/70 text-[#FFD0D2] font-semibold"
                      >
                        {b}
                      </span>
                    ))}
                  </div>
                )}
                {advice.compAnalysis && (
                  <div>
                    <div className="flex items-center gap-1 text-[10px] font-bold uppercase tracking-wider text-[#0AC8B9] mb-0.5">
                      <Shield className="w-3 h-3" /> {t.compAnalysisTitle}
                    </div>
                    <p className="text-xs text-[#E4DBC8] leading-snug">
                      {advice.compAnalysis}
                    </p>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      ) : (
        <div className="flex items-center gap-2 px-3 py-2 rounded-[2px] bg-[#091428]/80 border border-[#463714] text-xs text-[#C8AA6E]">
          <Loader2 className="w-3.5 h-3.5 text-[#0AC8B9] animate-spin" />
          <span>{t.analyzingDraft}</span>
        </div>
      )}
    </div>
  );
};
