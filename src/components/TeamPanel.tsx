import React from "react";
import type { PlayerSnapshot } from "../types";
import { ItemIconRow } from "./ItemIcon";

interface TeamPanelProps {
  allies: PlayerSnapshot[];
  enemies: PlayerSnapshot[];
}

const RosterList: React.FC<{
  title: string;
  players: PlayerSnapshot[];
  accent: string;
  headerBg: string;
}> = ({ title, players, accent, headerBg }) => (
  <div className="rounded-xl bg-[#111827] border border-[#25314d] p-4 flex flex-col min-h-0">
    <div className={`flex items-center justify-between px-3 py-2 rounded-lg mb-3 ${headerBg}`}>
      <h3 className={`text-xs font-bold uppercase tracking-wider ${accent}`}>
        {title}
      </h3>
      <span className="text-[11px] font-mono text-slate-300">
        {players.length} tướng
      </span>
    </div>

    {players.length === 0 ? (
      <div className="py-10 text-center text-xs text-slate-500">
        Chưa có dữ liệu trận đấu (Live Client API 127.0.0.1:2999)
      </div>
    ) : (
      <div className="space-y-2.5 overflow-y-auto pr-1">
        {players.map((p, idx) => (
          <div
            key={`${p.displayLabel}-${idx}`}
            className={`rounded-xl px-3.5 py-2.5 border text-xs transition ${
              p.isMe
                ? "bg-[#1a243b] border-[#c8aa6e]/60 shadow"
                : "bg-[#161f33]/80 border-[#25314d]"
            }`}
          >
            <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
              <div className="flex items-center gap-2 min-w-0">
                <span className="font-bold text-sm text-[#f0e6d2] truncate">
                  {p.displayLabel}
                </span>
                <span className="px-1.5 py-0.5 rounded bg-[#0a0e17] border border-[#25314d] text-[10px] font-mono text-[#c8aa6e] shrink-0">
                  Lv{p.level} {p.position ? `· ${p.position}` : ""}
                </span>
                {p.isDead && (
                  <span className="px-1.5 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/40 text-[10px] font-mono font-bold shrink-0">
                    DEAD {p.respawnSecs}s
                  </span>
                )}
              </div>
              <span className="font-mono text-xs font-semibold text-slate-200 shrink-0">
                {p.kills}/{p.deaths}/{p.assists} · {p.cs} CS
              </span>
            </div>

            <ItemIconRow
              items={p.items}
              size="md"
              showNames
              emptyText="Chưa có trang bị"
            />
          </div>
        ))}
      </div>
    )}
  </div>
);

export const TeamPanel: React.FC<TeamPanelProps> = ({ allies, enemies }) => {
  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 h-full min-h-0">
      <RosterList
        title="Đội mình (Allies)"
        players={allies}
        accent="text-sky-300"
        headerBg="bg-sky-950/40 border border-sky-500/30"
      />
      <RosterList
        title="Đội địch (Enemies)"
        players={enemies}
        accent="text-rose-300"
        headerBg="bg-rose-950/40 border border-rose-500/30"
      />
    </div>
  );
};
