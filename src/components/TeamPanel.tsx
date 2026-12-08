import React from "react";
import type { PlayerSnapshot } from "../types";

interface TeamPanelProps {
  allies: PlayerSnapshot[];
  enemies: PlayerSnapshot[];
}

const RosterList: React.FC<{
  title: string;
  players: PlayerSnapshot[];
  accent: string;
}> = ({ title, players, accent }) => (
  <div className="rounded-xl bg-[#111827] border border-[#25314d] p-3">
    <h3 className={`text-xs font-bold uppercase tracking-wider mb-2 ${accent}`}>
      {title}
    </h3>
    {players.length === 0 ? (
      <p className="text-xs text-slate-500">No players yet</p>
    ) : (
      <div className="space-y-1.5">
        {players.map((p, idx) => (
          <div
            key={`${p.displayLabel}-${idx}`}
            className={`rounded-lg px-2.5 py-1.5 border text-xs ${
              p.isMe
                ? "bg-[#1a243b] border-[#c8aa6e]/50"
                : "bg-[#161f33]/70 border-[#25314d]/80"
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 min-w-0">
                <span className="font-semibold text-slate-100 truncate">
                  {p.displayLabel}
                </span>
                <span className="text-[10px] font-mono text-slate-400 shrink-0">
                  Lv{p.level}
                </span>
                {p.isDead && (
                  <span className="px-1.5 py-0.2 rounded bg-rose-500/20 text-rose-300 text-[10px] font-mono shrink-0">
                    {p.respawnSecs}s
                  </span>
                )}
              </div>
              <span className="font-mono text-[11px] text-slate-200 shrink-0">
                {p.kills}/{p.deaths}/{p.assists} · {p.cs}cs
              </span>
            </div>
            {p.items.length > 0 && (
              <p className="mt-0.5 text-[10px] text-slate-400 truncate">
                {p.items.join(", ")}
              </p>
            )}
          </div>
        ))}
      </div>
    )}
  </div>
);

export const TeamPanel: React.FC<TeamPanelProps> = ({ allies, enemies }) => {
  return (
    <div className="space-y-3">
      <RosterList title="Enemies" players={enemies} accent="text-rose-400" />
      <RosterList title="Allies" players={allies} accent="text-sky-400" />
    </div>
  );
};
