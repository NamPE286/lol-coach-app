import React from "react";
import {
  Award,
  Brain,
  CheckCircle2,
  Clock,
  Flame,
  Loader2,
  RefreshCw,
  ShieldAlert,
  Sparkles,
  Target,
  TrendingUp,
  Trophy,
  XCircle,
} from "lucide-react";
import type { MatchSummary, PlayerSnapshot } from "../types";
import { ItemIcon, ItemIconRow } from "./ItemIcon";
import { useDDragon } from "../utils/ddragon";

interface MatchOverviewProps {
  summary: MatchSummary;
  onRegenerate: () => void;
}

const MiniScoreboardColumn: React.FC<{
  title: string;
  players: PlayerSnapshot[];
  accent: string;
  headerBg: string;
}> = ({ title, players, accent, headerBg }) => (
  <div className="rounded-xl bg-[#111827] border border-[#25314d] p-3.5">
    <div
      className={`flex items-center justify-between px-3 py-1.5 rounded-lg mb-2.5 ${headerBg}`}
    >
      <span className={`text-xs font-bold uppercase tracking-wide ${accent}`}>
        {title}
      </span>
      <span className="text-[11px] font-mono text-slate-300">
        {players.length} tướng
      </span>
    </div>
    <div className="space-y-2">
      {players.map((p, idx) => (
        <div
          key={`${p.displayLabel}-${idx}`}
          className={`rounded-lg px-3 py-2 border text-xs ${
            p.isMe
              ? "bg-[#1a243b] border-[#c8aa6e]/60"
              : "bg-[#161f33]/75 border-[#25314d]"
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
            <div className="flex items-center gap-1.5 min-w-0">
              <span className="font-bold text-[#f0e6d2] truncate">
                {p.displayLabel}
              </span>
              <span className="px-1.5 py-0.2 rounded bg-[#0a0e17] border border-[#25314d] font-mono text-[10px] text-[#c8aa6e]">
                Lv{p.level} {p.position ? `· ${p.position}` : ""}
              </span>
            </div>
            <span className="font-mono text-xs text-slate-200 font-semibold shrink-0">
              {p.kills}/{p.deaths}/{p.assists} · {p.cs} CS
            </span>
          </div>
          <ItemIconRow items={p.items} size="sm" />
        </div>
      ))}
    </div>
  </div>
);

export const MatchOverview: React.FC<MatchOverviewProps> = ({
  summary,
  onRegenerate,
}) => {
  const { version, findItems } = useDDragon();
  const insight = summary.aiInsight;
  const totalGoals =
    summary.goalsCompleted + summary.goalsFailed + summary.goalsPending;
  const reviewItems = insight
    ? findItems(insight.itemizationReview, 4)
    : [];

  const gradeBadgeCls = (() => {
    const g = (insight?.grade || "").toUpperCase();
    if (g.startsWith("S"))
      return "from-amber-400 to-yellow-600 text-[#0a0e17] border-amber-300";
    if (g.startsWith("A"))
      return "from-emerald-400 to-teal-600 text-[#0a0e17] border-emerald-300";
    if (g.startsWith("B"))
      return "from-sky-400 to-blue-600 text-white border-sky-300";
    return "from-slate-500 to-slate-700 text-white border-slate-400";
  })();

  const sortedGoals = [...summary.goals].sort((a, b) => {
    const order: Record<string, number> = {
      pending: 0,
      completed: 1,
      failed: 2,
    };
    const oa = order[a.status || "pending"] ?? 0;
    const ob = order[b.status || "pending"] ?? 0;
    if (oa !== ob) return oa - ob;
    return (b.importance || 2) - (a.importance || 2);
  });

  return (
    <div className="max-w-6xl mx-auto space-y-4 pb-6">
      {/* 1. Match Overview Hero Card */}
      <section className="rounded-2xl bg-gradient-to-br from-[#131c2e] via-[#111827] to-[#0f1623] border border-[#c8aa6e]/50 p-5 shadow-xl">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-4">
            {insight?.grade ? (
              <div
                className={`w-14 h-14 rounded-2xl bg-gradient-to-br border-2 flex flex-col items-center justify-center shadow-lg shrink-0 ${gradeBadgeCls}`}
              >
                <span className="text-[9px] font-bold uppercase tracking-wider opacity-80">
                  GRADE
                </span>
                <span className="text-xl font-black leading-none">
                  {insight.grade}
                </span>
              </div>
            ) : (
              <div className="w-14 h-14 rounded-2xl bg-[#161f33] border border-[#c8aa6e]/40 flex items-center justify-center shrink-0">
                <Trophy className="w-7 h-7 text-[#c8aa6e]" />
              </div>
            )}

            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-lg font-extrabold text-[#f0e6d2]">
                  {summary.champion} ({summary.inGameName})
                </h2>
                <span className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-[#161f33] text-[#c8aa6e] border border-[#c8aa6e]/40">
                  {summary.gameMode || "MATCH"} · {summary.duration}
                </span>
              </div>

              {insight?.headline ? (
                <p className="mt-1 text-sm font-medium text-cyan-100">
                  {insight.headline}
                </p>
              ) : (
                <p className="mt-1 text-xs text-slate-400">
                  Tổng quan trận đấu & phân tích chiến thuật tự động
                </p>
              )}

              <div className="mt-3">
                <ItemIconRow
                  items={summary.myItems}
                  size="md"
                  showNames
                  emptyText="Không có trang bị cuối trận"
                />
              </div>
            </div>
          </div>

          <div className="flex flex-col items-end gap-2">
            <div className="flex items-center gap-2">
              <span className="px-2.5 py-1 rounded-lg bg-[#0a0e17] border border-[#25314d] text-[11px] font-mono text-slate-300">
                Model: <strong className="text-[#c8aa6e]">{summary.insightModel}</strong>
                {summary.insightLatencyMs
                  ? ` · ${(summary.insightLatencyMs / 1000).toFixed(1)}s`
                  : ""}
              </span>
              <button
                onClick={onRegenerate}
                disabled={summary.insightStatus === "generating"}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#c8aa6e] hover:bg-[#d9bc82] disabled:opacity-50 text-[#0a0e17] text-xs font-bold transition"
              >
                {summary.insightStatus === "generating" ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <RefreshCw className="w-3.5 h-3.5" />
                )}
                Phân tích lại
              </button>
            </div>
            <span className="text-[11px] text-slate-500 font-mono">
              Tạo lúc {summary.generatedAt}
            </span>
          </div>
        </div>

        {/* Stat KPIs */}
        <div className="mt-4 grid grid-cols-2 sm:grid-cols-5 gap-2.5">
          <div className="rounded-xl bg-[#0a0e17]/80 border border-[#25314d] p-3">
            <div className="text-[11px] text-slate-400">KDA</div>
            <div className="mt-0.5 text-base font-bold font-mono text-white">
              {summary.kda}
            </div>
          </div>
          <div className="rounded-xl bg-[#0a0e17]/80 border border-[#25314d] p-3">
            <div className="text-[11px] text-slate-400">Farm (CS)</div>
            <div className="mt-0.5 text-base font-bold font-mono text-white">
              {summary.cs}{" "}
              <span className="text-xs text-cyan-300">
                ({summary.csPerMin}/p)
              </span>
            </div>
          </div>
          <div className="rounded-xl bg-[#0a0e17]/80 border border-[#25314d] p-3">
            <div className="text-[11px] text-slate-400">Tham gia hạ gục</div>
            <div className="mt-0.5 text-base font-bold font-mono text-emerald-300">
              {summary.killParticipationPct}%
            </div>
          </div>
          <div className="rounded-xl bg-[#0a0e17]/80 border border-[#25314d] p-3">
            <div className="text-[11px] text-slate-400">Vàng dư cuối trận</div>
            <div className="mt-0.5 text-base font-bold font-mono text-amber-300">
              {summary.finalGold}g
            </div>
          </div>
          <div className="rounded-xl bg-[#0a0e17]/80 border border-[#25314d] p-3">
            <div className="text-[11px] text-slate-400">Mục tiêu Coach</div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#f0e6d2]">
              {summary.goalsCompleted}/{totalGoals}{" "}
              <span className="text-xs text-slate-400">làm được</span>
            </div>
          </div>
        </div>
      </section>

      {/* 2. Medium-High Model AI Deep Insight Panel */}
      <section className="rounded-2xl bg-[#111827] border border-[#25314d] p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold uppercase tracking-wide text-[#f0e6d2] flex items-center gap-2">
            <Brain className="w-4 h-4 text-cyan-400" /> AI Post-Match Insight
          </h3>
          {summary.insightStatus === "ready" && (
            <span className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-emerald-500/15 text-emerald-300 border border-emerald-500/40">
              Hoàn tất
            </span>
          )}
        </div>

        {summary.insightStatus === "generating" && (
          <div className="rounded-xl bg-[#0a0e17] border border-cyan-500/30 p-6 flex items-center gap-4">
            <Loader2 className="w-7 h-7 text-cyan-400 animate-spin shrink-0" />
            <div>
              <p className="text-sm font-semibold text-cyan-200">
                Đang phân tích toàn bộ dữ liệu trận & diễn biến bằng{" "}
                <span className="font-mono text-[#c8aa6e]">
                  {summary.insightModel}
                </span>
                ...
              </p>
              <p className="text-xs text-slate-400 mt-1">
                Bao gồm bảng điểm 10 người, mốc farm/vàng từng phút, rồng/baron/trụ,
                sự kiện trận đấu, vision minimap/TAB và lịch sử mục tiêu.
              </p>
            </div>
          </div>
        )}

        {summary.insightStatus === "error" && (
          <div className="rounded-xl bg-rose-950/40 border border-rose-500/50 p-4 flex items-center justify-between gap-3 text-xs text-rose-200">
            <span>
              Không tạo được AI Insight: {summary.insightError || "Unknown error"}
            </span>
            <button
              onClick={onRegenerate}
              className="px-3 py-1 rounded-lg bg-rose-500/25 hover:bg-rose-500/40 border border-rose-400/50 font-semibold shrink-0"
            >
              Thử lại
            </button>
          </div>
        )}

        {insight ? (
          <div className="space-y-4">
            {/* Phase Analysis */}
            {insight.phases.length > 0 && (
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {insight.phases.map((p, idx) => (
                  <div
                    key={`${p.phase}-${idx}`}
                    className="rounded-xl bg-[#161f33]/80 border border-[#25314d] p-3.5"
                  >
                    <div className="flex items-center justify-between gap-2 mb-1.5">
                      <span className="text-xs font-bold text-[#c8aa6e]">
                        {p.phase}
                      </span>
                      <span className="px-2 py-0.5 rounded text-[10px] font-bold bg-[#0a0e17] border border-[#25314d] text-slate-200">
                        {p.rating}
                      </span>
                    </div>
                    <p className="text-xs text-slate-200 leading-relaxed">
                      {p.summary}
                    </p>
                  </div>
                ))}
              </div>
            )}

            {/* Strengths & Mistakes */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div className="rounded-xl bg-emerald-950/20 border border-emerald-500/35 p-4">
                <h4 className="text-xs font-bold uppercase text-emerald-300 flex items-center gap-1.5 mb-2">
                  <Sparkles className="w-3.5 h-3.5" /> Điểm làm tốt
                </h4>
                <ul className="space-y-1.5 text-xs text-slate-200 list-disc pl-4">
                  {insight.strengths.map((s, i) => (
                    <li key={i} className="leading-relaxed">
                      {s}
                    </li>
                  ))}
                </ul>
              </div>

              <div className="rounded-xl bg-rose-950/20 border border-rose-500/35 p-4">
                <h4 className="text-xs font-bold uppercase text-rose-300 flex items-center gap-1.5 mb-2">
                  <ShieldAlert className="w-3.5 h-3.5" /> Sai lầm & Bước ngoặt
                </h4>
                <ul className="space-y-1.5 text-xs text-slate-200 list-disc pl-4">
                  {insight.mistakes.map((m, i) => (
                    <li key={i} className="leading-relaxed">
                      {m}
                    </li>
                  ))}
                </ul>
              </div>
            </div>

            {/* Goal Execution & Itemization */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {insight.goalExecution && (
                <div className="rounded-xl bg-[#161f33]/70 border border-[#25314d] p-4">
                  <h4 className="text-xs font-bold uppercase text-amber-300 flex items-center gap-1.5 mb-1.5">
                    <Target className="w-3.5 h-3.5" /> Đánh giá thực hiện mục tiêu
                  </h4>
                  <p className="text-xs text-slate-200 leading-relaxed">
                    {insight.goalExecution}
                  </p>
                </div>
              )}

              {insight.itemizationReview && (
                <div className="rounded-xl bg-[#161f33]/70 border border-[#25314d] p-4">
                  <h4 className="text-xs font-bold uppercase text-[#c8aa6e] flex items-center gap-1.5 mb-1.5">
                    <Award className="w-3.5 h-3.5" /> Đánh giá lên đồ
                  </h4>
                  <p className="text-xs text-slate-200 leading-relaxed">
                    {insight.itemizationReview}
                  </p>
                  {reviewItems.length > 0 && (
                    <div className="mt-2 flex flex-wrap gap-1.5">
                      {reviewItems.map((it) => (
                        <ItemIcon
                          key={it.id}
                          item={it}
                          size="sm"
                          version={version}
                        />
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Next Game Plan */}
            {insight.nextGamePlan.length > 0 && (
              <div className="rounded-xl bg-cyan-950/25 border border-cyan-500/40 p-4">
                <h4 className="text-xs font-bold uppercase text-cyan-300 flex items-center gap-1.5 mb-2">
                  <TrendingUp className="w-3.5 h-3.5" /> Kế hoạch ưu tiên cho trận sau
                </h4>
                <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
                  {insight.nextGamePlan.map((step, i) => (
                    <div
                      key={i}
                      className="rounded-lg bg-[#0a0e17]/80 border border-cyan-500/25 p-2.5 text-xs text-slate-100"
                    >
                      <span className="font-mono font-bold text-cyan-300 mr-1.5">
                        #{i + 1}
                      </span>
                      {step}
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : (
          summary.markdown && (
            <div className="rounded-xl bg-[#161f33]/60 border border-[#25314d] p-4 text-sm text-slate-200 whitespace-pre-wrap leading-relaxed">
              {summary.markdown}
            </div>
          )
        )}
      </section>

      {/* 3. Tactical Goals Scorecard */}
      {summary.goals.length > 0 && (
        <section className="rounded-2xl bg-[#111827] border border-[#25314d] p-5">
          <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
            <h3 className="text-sm font-bold uppercase tracking-wide text-[#f0e6d2] flex items-center gap-2">
              <Target className="w-4 h-4 text-[#c8aa6e]" /> Tổng hợp mục tiêu chiến thuật
            </h3>
            <div className="flex items-center gap-2 text-xs font-mono">
              <span className="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 border border-emerald-500/40">
                Làm được: {summary.goalsCompleted}
              </span>
              <span className="px-2 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/40">
                Không đạt: {summary.goalsFailed}
              </span>
              <span className="px-2 py-0.5 rounded bg-amber-500/20 text-amber-300 border border-amber-500/40">
                Chưa làm: {summary.goalsPending}
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-2 max-h-72 overflow-y-auto pr-1">
            {sortedGoals.map((g) => (
              <div
                key={g.id}
                className="rounded-lg bg-[#161f33]/75 border border-[#25314d] px-3 py-2 text-xs flex items-start justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 mb-0.5">
                    <span className="font-mono text-[10px] font-bold text-[#c8aa6e]">
                      {g.shortId} · {g.gameTime} · ★{g.importance}
                    </span>
                  </div>
                  <p className="text-slate-100 leading-snug">{g.chat}</p>
                  {g.statusReason && (
                    <p className="text-[11px] italic text-slate-400 mt-0.5">
                      {g.statusReason}
                    </p>
                  )}
                </div>
                {g.status === "completed" ? (
                  <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                ) : g.status === "failed" ? (
                  <XCircle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
                ) : (
                  <Clock className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                )}
              </div>
            ))}
          </div>
        </section>
      )}

      {/* 4. Full Match Scoreboard */}
      <section className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <MiniScoreboardColumn
          title="Đội mình (Allies)"
          players={summary.allies}
          accent="text-sky-300"
          headerBg="bg-sky-950/40 border border-sky-500/30"
        />
        <MiniScoreboardColumn
          title="Đội địch (Enemies)"
          players={summary.enemies}
          accent="text-rose-300"
          headerBg="bg-rose-950/40 border border-rose-500/30"
        />
      </section>

      {/* 5. Objectives, Minute Checkpoints & Events Chronology */}
      <section className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="rounded-2xl bg-[#111827] border border-[#25314d] p-4 space-y-3">
          <h3 className="text-xs font-bold uppercase tracking-wider text-[#f0e6d2] flex items-center gap-1.5">
            <Flame className="w-3.5 h-3.5 text-amber-400" /> Mục tiêu lớn & Tiến trình từng phút
          </h3>

          {summary.objectives.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {summary.objectives.map((o) => (
                <span
                  key={o.eventId}
                  className="px-2 py-1 rounded-md bg-[#161f33] border border-[#25314d] text-[11px] font-mono text-slate-200"
                >
                  <strong className="text-[#c8aa6e]">{o.gameTime}</strong>{" "}
                  {o.eventName} {o.detail ? `(${o.detail})` : ""}
                </span>
              ))}
            </div>
          )}

          {summary.timeline.length > 0 ? (
            <div className="max-h-56 overflow-y-auto space-y-1 pr-1">
              {summary.timeline.map((cp, idx) => (
                <div
                  key={`${cp.gameTime}-${idx}`}
                  className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded bg-[#0a0e17] border border-[#25314d]/70 text-[11px] font-mono"
                >
                  <span className="text-[#c8aa6e] font-bold">{cp.gameTime}</span>
                  <span className="text-slate-200">
                    Lv{cp.level} · {cp.kda} · {cp.cs} CS
                  </span>
                  <span className="text-amber-300">{cp.gold}g</span>
                </div>
              ))}
            </div>
          ) : (
            <p className="text-xs text-slate-500">
              Chưa có mốc tiến trình theo phút.
            </p>
          )}
        </div>

        <div className="rounded-2xl bg-[#111827] border border-[#25314d] p-4">
          <h3 className="text-xs font-bold uppercase tracking-wider text-[#f0e6d2] mb-2.5">
            Diễn biến trận đấu ({summary.events.length} sự kiện)
          </h3>
          {summary.events.length === 0 ? (
            <p className="text-xs text-slate-500">Không có sự kiện nào được ghi nhận.</p>
          ) : (
            <div className="max-h-64 overflow-y-auto space-y-1.5 pr-1">
              {[...summary.events].reverse().map((ev) => (
                <div
                  key={ev.id}
                  className="flex items-start gap-2 px-2.5 py-1.5 rounded bg-[#0a0e17] border border-[#25314d]/70 text-[11px]"
                >
                  <span className="font-mono text-[#c8aa6e] shrink-0">
                    {ev.gameTime}
                  </span>
                  <span className="text-slate-200">{ev.summary}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
};
