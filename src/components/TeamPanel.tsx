import React from "react";
import type { PlayerSnapshot } from "../types";
import { ItemIconRow } from "./ItemIcon";
import { ChampionAvatar } from "./ChampionAvatar";
import { getUiStrings } from "../i18n";

interface TeamPanelProps {
  allies: PlayerSnapshot[];
  enemies: PlayerSnapshot[];
  uiLanguage: string;
}

const RosterList: React.FC<{
  title: string;
  players: PlayerSnapshot[];
  accent: string;
  headerCls: string;
  champsUnit: string;
  emptyText: string;
  noItemsText: string;
}> = ({
  title,
  players,
  accent,
  headerCls,
  champsUnit,
  emptyText,
  noItemsText,
}) => (
  <div className="hex-panel p-4 flex flex-col min-h-0">
    <div
      className={`flex items-center justify-between px-3.5 py-2 rounded-[2px] mb-3 ${headerCls}`}
    >
      <h3
        className={`font-lol-display text-xs font-bold uppercase tracking-[0.12em] ${accent}`}
      >
        {title}
      </h3>
      <span className="text-[11px] font-mono text-[#F0E6D2]">
        {players.length} {champsUnit}
      </span>
    </div>

    {players.length === 0 ? (
      <div className="py-12 text-center text-xs text-[#A09B8C] italic">
        {emptyText}
      </div>
    ) : (
      <div className="space-y-2.5 overflow-y-auto pr-1">
        {players.map((p, idx) => (
          <div
            key={`${p.displayLabel}-${idx}`}
            className={`rounded-[2px] px-3.5 py-2.5 border text-xs transition ${
              p.isMe
                ? "bg-gradient-to-r from-[#1E1A10]/90 to-[#091428] border-[#C89B3C] shadow-[inset_0_0_12px_rgba(200,155,60,0.14)]"
                : p.isAlly
                ? "hex-card border-l-2 border-l-[#0AC8B9]/70"
                : "hex-card border-l-2 border-l-[#D13639]/70"
            }`}
          >
            <div className="flex items-start gap-3">
              <ChampionAvatar
                champion={p.champion}
                level={p.level}
                isMe={p.isMe}
                isAlly={p.isAlly}
                isDead={p.isDead}
                respawnSecs={p.respawnSecs}
                size="md"
              />

              <div className="flex-1 min-w-0">
                <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="font-bold text-sm text-[#F0E6D2] truncate">
                      {p.displayLabel}
                    </span>
                    {p.position && (
                      <span className="px-1.5 py-0.2 rounded-[2px] bg-[#010A13] border border-[#785A28] text-[10px] font-mono text-[#C8AA6E] shrink-0">
                        {p.position}
                      </span>
                    )}
                    {p.isDead && (
                      <span className="px-1.5 py-0.2 rounded-[2px] bg-[#3B1016] text-[#FFD0D2] border border-[#D13639] text-[10px] font-mono font-bold shrink-0">
                        {p.respawnSecs}s
                      </span>
                    )}
                  </div>
                  <span className="font-mono text-xs font-semibold text-[#F0E6D2] shrink-0">
                    {p.kills}/{p.deaths}/{p.assists}{" "}
                    <span className="text-[#A09B8C]">·</span>{" "}
                    <span className="text-[#C8AA6E]">{p.cs} CS</span>
                  </span>
                </div>

                <ItemIconRow
                  items={p.items}
                  size="md"
                  slots={6}
                  showNames
                  emptyText={noItemsText}
                />
              </div>
            </div>
          </div>
        ))}
      </div>
    )}
  </div>
);

export const TeamPanel: React.FC<TeamPanelProps> = ({
  allies,
  enemies,
  uiLanguage,
}) => {
  const t = getUiStrings(uiLanguage);
  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 h-full min-h-0">
      <RosterList
        title={t.blueTeam}
        players={allies}
        accent="text-[#CDFAFA]"
        headerCls="bg-gradient-to-r from-[#072B36] to-[#091428] border border-[#0AC8B9]/60"
        champsUnit={t.champsCount}
        emptyText={t.noMatchData}
        noItemsText={t.noItemsYet}
      />
      <RosterList
        title={t.redTeam}
        players={enemies}
        accent="text-[#FFD0D2]"
        headerCls="bg-gradient-to-r from-[#360E15] to-[#091428] border border-[#D13639]/60"
        champsUnit={t.champsCount}
        emptyText={t.noMatchData}
        noItemsText={t.noItemsYet}
      />
    </div>
  );
};
