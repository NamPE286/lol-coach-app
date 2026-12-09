import React from "react";
import { Check, Coins, Compass, Heart } from "lucide-react";
import type { BuildPathItem, MatchSnapshot } from "../types";
import { BuildHintBadge, BuildPathGrid, ItemIconRow } from "./ItemIcon";
import { ChampionAvatar } from "./ChampionAvatar";
import { getUiStrings } from "../i18n";

interface HeroStatusCardProps {
  snapshot: MatchSnapshot | null;
  latestBuildHint?: string | null;
  buildPath?: BuildPathItem[];
  uiLanguage: string;
}

export const HeroStatusCard: React.FC<HeroStatusCardProps> = ({
  snapshot,
  latestBuildHint,
  buildPath = [],
  uiLanguage,
}) => {
  const t = getUiStrings(uiLanguage);
  const me = snapshot?.me;
  const hpPct = snapshot?.hpPct ?? 0;
  const hpBarColor =
    hpPct <= 28
      ? "bg-gradient-to-r from-[#8E1C20] to-[#D13639]"
      : hpPct <= 55
      ? "bg-gradient-to-r from-[#946B1E] to-[#C89B3C]"
      : "bg-gradient-to-r from-[#1A7F5A] to-[#2ED88B]";

  return (
    <div className="grid grid-cols-1 lg:grid-cols-3 gap-3">
      <div className="lg:col-span-2 hex-panel-gold p-4 flex flex-col justify-between">
        {me ? (
          <>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3.5 min-w-0">
                <ChampionAvatar
                  champion={me.champion}
                  level={me.level}
                  isMe
                  isAlly
                  isDead={me.isDead}
                  respawnSecs={me.respawnSecs}
                  size="lg"
                />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-lol-display text-lg font-bold text-[#F0E6D2] tracking-wide truncate">
                      {me.displayLabel}
                    </span>
                    <span className="px-2 py-0.5 rounded-[2px] text-[10px] font-bold uppercase tracking-wider bg-[#010A13] text-[#C8AA6E] border border-[#785A28]">
                      {me.position || "FLEX"}
                    </span>
                    {me.isDead && (
                      <span className="px-2 py-0.5 rounded-[2px] text-[10px] font-bold bg-[#3B1016] text-[#FFD0D2] border border-[#D13639]">
                        {t.respawn} {me.respawnSecs}s
                      </span>
                    )}
                  </div>
                  <div className="mt-1 flex items-center gap-4 text-xs text-[#A09B8C] font-mono">
                    <span>
                      KDA:{" "}
                      <strong className="text-[#F0E6D2]">
                        {me.kills}/{me.deaths}/{me.assists}
                      </strong>
                    </span>
                    <span>
                      CS: <strong className="text-[#F0E6D2]">{me.cs}</strong>
                    </span>
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2 px-3 py-1.5 rounded-[2px] bg-[#010A13]/90 border border-[#C89B3C]/70 shadow-[inset_0_0_8px_rgba(200,155,60,0.18)]">
                <Coins className="w-4 h-4 text-[#C89B3C]" />
                <span className="font-mono text-base font-bold text-[#F0E6D2]">
                  {snapshot?.currentGold ?? 0}g
                </span>
              </div>
            </div>

            <div className="mt-3.5">
              <div className="flex items-center justify-between text-[11px] mb-1">
                <span className="flex items-center gap-1 font-semibold uppercase tracking-wider text-[#A09B8C]">
                  <Heart className="w-3.5 h-3.5 text-[#2ED88B]" /> {t.health}
                </span>
                <span className="font-mono text-[#F0E6D2]">
                  {snapshot?.currentHp ?? 0} / {snapshot?.maxHp ?? 0} ({hpPct}%)
                </span>
              </div>
              <div className="relative w-full h-3 rounded-[2px] bg-[#010A13] border border-[#785A28] overflow-hidden">
                <div
                  className={`h-full transition-all duration-300 ${hpBarColor}`}
                  style={{ width: `${Math.min(100, Math.max(0, hpPct))}%` }}
                />
                <div className="pointer-events-none absolute inset-0 hex-hp-segments" />
              </div>
            </div>

            <div className="mt-3">
              <ItemIconRow
                items={me.items}
                size="md"
                slots={6}
                showNames
                emptyText={t.noItemsYet}
              />
            </div>

            {buildPath.length > 0 ? (
              <div className="mt-2.5">
                <BuildPathGrid
                  items={buildPath}
                  ownedItems={me.items}
                  buildHint={latestBuildHint}
                  uiLanguage={uiLanguage}
                />
              </div>
            ) : (
              latestBuildHint && (
                <div className="mt-2.5">
                  <BuildHintBadge hint={latestBuildHint} />
                </div>
              )
            )}
          </>
        ) : (
          <div className="py-7 text-center">
            <p className="font-lol-display text-sm font-bold uppercase tracking-widest text-[#C8AA6E]">
              {t.waitingApi}
            </p>
            <p className="mt-1 text-xs text-[#A09B8C]">
              Live Client Data API (
              <span className="font-mono text-[#F0E6D2]">127.0.0.1:2999</span>)
            </p>
          </div>
        )}
      </div>

      <div className="hex-panel p-3.5 flex flex-col justify-between">
        <div className="flex items-center justify-between pb-1.5 mb-2 border-b border-[#463714]/80">
          <span className="font-lol-display flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-[#C8AA6E]">
            <Compass className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.macroScopeTitle}
          </span>
          <span className="px-1.5 py-0.5 rounded-[2px] bg-[#07262B] border border-[#0AC8B9]/50 font-mono text-[9px] text-[#CDFAFA] uppercase">
            TOS SAFE
          </span>
        </div>

        <ul className="space-y-2 text-[11.5px] text-[#E4DBC8] flex-1 flex flex-col justify-center">
          {t.macroScopeItems.map((line, idx) => (
            <li key={idx} className="flex items-start gap-2 leading-snug">
              <Check className="w-3.5 h-3.5 text-[#0AC8B9] shrink-0 mt-0.5" />
              <span>{line}</span>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
};
