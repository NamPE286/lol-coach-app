import React from "react";
import { Trophy, X } from "lucide-react";
import type { MatchSummary } from "../types";

interface SummaryModalProps {
  summary: MatchSummary;
  onClose: () => void;
}

export const SummaryModal: React.FC<SummaryModalProps> = ({
  summary,
  onClose,
}) => {
  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-2xl rounded-2xl bg-[#111827] border border-[#c8aa6e]/50 shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between px-5 py-3.5 bg-[#161f33] border-b border-[#25314d]">
          <div className="flex items-center gap-2.5">
            <Trophy className="w-5 h-5 text-[#c8aa6e]" />
            <div>
              <h2 className="text-sm font-bold text-[#f0e6d2]">
                Post-Match Summary · {summary.champion} ({summary.inGameName})
              </h2>
              <p className="text-xs text-slate-400 font-mono">
                KDA {summary.kda} · {summary.cs} CS · Duration {summary.duration}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-slate-700/50 text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 max-h-[70vh] overflow-y-auto text-sm text-slate-200 leading-relaxed whitespace-pre-wrap">
          {summary.markdown}
        </div>
      </div>
    </div>
  );
};
