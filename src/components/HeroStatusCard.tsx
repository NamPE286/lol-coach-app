import React from "react";
import { Coins, Heart, Eye, RefreshCw } from "lucide-react";
import type { BuildPathItem, MatchSnapshot, VisionInsight } from "../types";
import { BuildHintBadge, BuildPathGrid, ItemIconRow } from "./ItemIcon";
import { ChampionAvatar } from "./ChampionAvatar";
import { getUiStrings } from "../i18n";

interface HeroStatusCardProps {
  snapshot: MatchSnapshot | null;
  lastMinimap: VisionInsight | null;
  latestBuildHint?: string | null;
  buildPath?: BuildPathItem[];
  uiLanguage: string;
  onTestMinimap: () => void;
}

export const HeroStatusCard: React.FC<HeroStatusCardProps> = ({
  snapshot,
  lastMinimap,
  latestBuildHint,
  buildPath = [],
  uiLanguage,
  onTestMinimap,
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

      <div className="hex-panel p-3 flex flex-col justify-between">
        <div className="flex items-center justify-between pb-1.5 mb-2 border-b border-[#463714]/80">
          <span className="font-lol-display flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-[#C8AA6E]">
            <Eye className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.minimapTitle}
          </span>
          <button
            onClick={onTestMinimap}
            className="hex-btn flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider px-2 py-0.5"
          >
            <RefreshCw className="w-3 h-3 text-[#C8AA6E]" /> {t.snapBtn}
          </button>
        </div>

        {lastMinimap?.previewB64 ? (
          <div className="space-y-1.5">
            <img
              src={`data:image/jpeg;base64,${lastMinimap.previewB64}`}
              alt="Minimap 1/4 crop"
              className="w-full h-24 object-cover rounded-[2px] border border-[#785A28]"
            />
            {lastMinimap.champions && lastMinimap.champions.length > 0 ? (
              <div className="flex flex-wrap gap-1">
                {lastMinimap.champions.slice(0, 5).map((c, idx) => {
                  const isMissing =
                    c.position.toLowerCase() === "unknown" ||
                    c.status.toLowerCase() === "missing";
                  const isDanger =
                    c.status.toLowerCase() === "ganking" ||
                    c.position.toLowerCase() === "river";
                  return (
                    <span
                      key={`${c.champion}-${idx}`}
                      title={`team=${c.team}, status=${c.status}`}
                      className={`px-1.5 py-0.5 rounded-[2px] text-[10px] font-mono border ${
                        isDanger
                          ? "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]"
                          : isMissing
                          ? "bg-[#010A13] text-[#A09B8C] border-[#463714]"
                          : "bg-[#071C28] text-[#CDFAFA] border-[#0AC8B9]/60"
                      }`}
                    >
                      {c.champion} · {c.position}
                    </span>
                  );
                })}
              </div>
            ) : (
              <p className="text-[11px] text-[#E4DBC8] line-clamp-2 leading-snug">
                {lastMinimap.summary || lastMinimap.waveState || "Minimap"}
              </p>
            )}
            <div className="flex items-center justify-between text-[10px] text-[#A09B8C] font-mono">
              <span>{lastMinimap.timestamp}</span>
              {lastMinimap.latencyMs > 0 && <span>{lastMinimap.latencyMs}ms</span>}
            </div>
          </div>
        ) : (
          <div className="h-28 rounded-[2px] border border-dashed border-[#463714] bg-[#010A13]/60 flex items-center justify-center text-xs text-[#A09B8C] text-center px-3">
            {t.minimapEmpty}
          </div>
        )}
      </div>
    </div>
  );
};
