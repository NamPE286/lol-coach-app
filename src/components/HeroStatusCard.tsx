import React from "react";
import { Coins, Heart, Eye, RefreshCw } from "lucide-react";
import type { MatchSnapshot, VisionInsight } from "../types";
import { BuildHintBadge, ItemIconRow } from "./ItemIcon";

interface HeroStatusCardProps {
  snapshot: MatchSnapshot | null;
  lastMinimap: VisionInsight | null;
  latestBuildHint?: string | null;
  onTestMinimap: () => void;
}

export const HeroStatusCard: React.FC<HeroStatusCardProps> = ({
  snapshot,
  lastMinimap,
  latestBuildHint,
  onTestMinimap,
}) => {
  const me = snapshot?.me;
  const hpPct = snapshot?.hpPct ?? 0;
  const hpColor =
    hpPct <= 28
      ? "bg-rose-500"
      : hpPct <= 55
      ? "bg-amber-400"
      : "bg-emerald-500";

  return (
    <div className="grid grid-cols-1 lg:grid-cols-3 gap-3">
      {/* Left 2 cols: Personal Status + Item Icons + Build Direction */}
      <div className="lg:col-span-2 rounded-xl bg-[#111827] border border-[#25314d] p-4 flex flex-col justify-between">
        {me ? (
          <>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-lg font-bold text-[#f0e6d2]">
                    {me.displayLabel}
                  </span>
                  <span className="px-2 py-0.5 rounded text-[11px] font-semibold bg-[#1e293b] text-[#c8aa6e] border border-[#c8aa6e]/30">
                    Lv {me.level} · {me.position || "FLEX"}
                  </span>
                  {me.isDead && (
                    <span className="px-2 py-0.5 rounded text-[11px] font-bold bg-rose-500/20 text-rose-300 border border-rose-500/40">
                      DEAD ({me.respawnSecs}s)
                    </span>
                  )}
                </div>
                <div className="mt-1 flex items-center gap-4 text-xs text-slate-300 font-mono">
                  <span>
                    KDA:{" "}
                    <strong className="text-white">
                      {me.kills}/{me.deaths}/{me.assists}
                    </strong>
                  </span>
                  <span>
                    CS: <strong className="text-white">{me.cs}</strong>
                  </span>
                </div>
              </div>

              <div className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-amber-500/10 border border-amber-500/30">
                <Coins className="w-4 h-4 text-amber-400" />
                <span className="font-mono text-base font-bold text-amber-300">
                  {snapshot?.currentGold ?? 0}g
                </span>
              </div>
            </div>

            {/* HP Bar */}
            <div className="mt-3">
              <div className="flex items-center justify-between text-xs mb-1">
                <span className="flex items-center gap-1 text-slate-300">
                  <Heart className="w-3.5 h-3.5 text-rose-400" /> Health
                </span>
                <span className="font-mono text-slate-200">
                  {snapshot?.currentHp ?? 0} / {snapshot?.maxHp ?? 0} ({hpPct}%)
                </span>
              </div>
              <div className="w-full h-2.5 rounded-full bg-slate-800 overflow-hidden">
                <div
                  className={`h-full transition-all duration-300 ${hpColor}`}
                  style={{ width: `${Math.min(100, Math.max(0, hpPct))}%` }}
                />
              </div>
            </div>

            {/* Item Icons */}
            <div className="mt-3">
              <ItemIconRow
                items={me.items}
                size="md"
                showNames
                emptyText="Chưa mua trang bị"
              />
            </div>

            {latestBuildHint && (
              <div className="mt-2.5">
                <BuildHintBadge hint={latestBuildHint} />
              </div>
            )}
          </>
        ) : (
          <div className="py-6 text-center text-slate-400 text-sm">
            Waiting for League of Legends Live Client API (
            <span className="font-mono text-slate-300">127.0.0.1:2999</span>)...
          </div>
        )}
      </div>

      {/* Right col: 1/4 Bottom-Right Minimap Vision Preview & Champion Positions */}
      <div className="rounded-xl bg-[#111827] border border-[#25314d] p-3 flex flex-col justify-between">
        <div className="flex items-center justify-between mb-2">
          <span className="flex items-center gap-1.5 text-xs font-semibold text-slate-200">
            <Eye className="w-3.5 h-3.5 text-cyan-400" /> Minimap 1/4 Vision
          </span>
          <button
            onClick={onTestMinimap}
            className="flex items-center gap-1 text-[11px] px-2 py-0.5 rounded bg-[#161f33] hover:bg-[#1e2a45] border border-[#25314d] text-slate-300"
          >
            <RefreshCw className="w-3 h-3" /> Snap
          </button>
        </div>

        {lastMinimap?.previewB64 ? (
          <div className="space-y-1.5">
            <img
              src={`data:image/jpeg;base64,${lastMinimap.previewB64}`}
              alt="Minimap 1/4 crop"
              className="w-full h-24 object-cover rounded-lg border border-[#25314d]"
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
                      className={`px-1.5 py-0.5 rounded text-[10px] font-mono border ${
                        isDanger
                          ? "bg-rose-500/20 text-rose-200 border-rose-500/40"
                          : isMissing
                          ? "bg-slate-800 text-slate-400 border-slate-700"
                          : "bg-cyan-500/15 text-cyan-200 border-cyan-500/30"
                      }`}
                    >
                      {c.champion} · {c.position}
                    </span>
                  );
                })}
              </div>
            ) : (
              <p className="text-[11px] text-slate-300 line-clamp-2 leading-snug">
                {lastMinimap.summary || lastMinimap.waveState || "Minimap active"}
              </p>
            )}
            <div className="flex items-center justify-between text-[10px] text-slate-500 font-mono">
              <span>{lastMinimap.timestamp}</span>
              {lastMinimap.latencyMs > 0 && <span>{lastMinimap.latencyMs}ms</span>}
            </div>
          </div>
        ) : (
          <div className="h-28 rounded-lg border border-dashed border-[#25314d] flex items-center justify-center text-xs text-slate-500 text-center px-2">
            Bottom-right 1/4 minimap capture appears when in game or on Snap
          </div>
        )}
      </div>
    </div>
  );
};
