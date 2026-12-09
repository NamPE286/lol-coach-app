import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Award,
  Brain,
  Check,
  CheckCircle2,
  Clock,
  Copy,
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
import { ChampionAvatar } from "./ChampionAvatar";
import { useDDragon } from "../utils/ddragon";
import { getUiStrings } from "../i18n";

interface MatchOverviewProps {
  summary: MatchSummary;
  uiLanguage: string;
  onRegenerate: () => void;
}

const fmtK = (n?: number | null) => {
  if (typeof n !== "number") return null;
  return n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);
};

const MiniScoreboardColumn: React.FC<{
  title: string;
  players: PlayerSnapshot[];
  accent: string;
  headerCls: string;
  champsUnit: string;
  dmgLabel: string;
  takenLabel: string;
  visionLabel: string;
}> = ({
  title,
  players,
  accent,
  headerCls,
  champsUnit,
  dmgLabel,
  takenLabel,
  visionLabel,
}) => (
  <div className="hex-panel p-3.5">
    <div
      className={`flex items-center justify-between px-3 py-1.5 rounded-[2px] mb-2.5 ${headerCls}`}
    >
      <span
        className={`font-lol-display text-xs font-bold uppercase tracking-wider ${accent}`}
      >
        {title}
      </span>
      <span className="text-[11px] font-mono text-[#F0E6D2]">
        {players.length} {champsUnit}
      </span>
    </div>
    <div className="space-y-2">
      {players.map((p, idx) => (
        <div
          key={`${p.displayLabel}-${idx}`}
          className={`rounded-[2px] px-3 py-2 border text-xs ${
            p.isMe
              ? "bg-gradient-to-r from-[#1E1A10]/90 to-[#091428] border-[#C89B3C]"
              : "hex-card"
          }`}
        >
          <div className="flex items-start gap-2.5">
            <ChampionAvatar
              champion={p.champion}
              level={p.level}
              isMe={p.isMe}
              isAlly={p.isAlly}
              size="sm"
            />
            <div className="flex-1 min-w-0">
              <div className="flex flex-wrap items-center justify-between gap-2 mb-1.5">
                <div className="flex items-center gap-1.5 min-w-0">
                  <span className="font-bold text-[#F0E6D2] truncate">
                    {p.displayLabel}
                  </span>
                  {p.position && (
                    <span className="px-1.5 py-0.2 rounded-[2px] bg-[#010A13] border border-[#785A28] font-mono text-[10px] text-[#C8AA6E]">
                      {p.position}
                    </span>
                  )}
                </div>
                <span className="font-mono text-xs text-[#F0E6D2] font-semibold shrink-0">
                  {p.kills}/{p.deaths}/{p.assists} ·{" "}
                  <span className="text-[#C8AA6E]">{p.cs} CS</span>
                </span>
              </div>
              <ItemIconRow items={p.items} size="sm" slots={6} />
              {(p.damageToChampions != null ||
                p.goldEarned != null ||
                p.visionScore != null ||
                p.damageTaken != null) && (
                <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[10px] font-mono text-[#A09B8C]">
                  {p.damageToChampions != null && (
                    <span>
                      {dmgLabel}:{" "}
                      <strong className="text-[#FFD0D2]">
                        {fmtK(p.damageToChampions)}
                      </strong>
                    </span>
                  )}
                  {p.goldEarned != null && (
                    <span>
                      Gold:{" "}
                      <strong className="text-[#C89B3C]">
                        {fmtK(p.goldEarned)}
                      </strong>
                    </span>
                  )}
                  {p.visionScore != null && (
                    <span>
                      {visionLabel}:{" "}
                      <strong className="text-[#0AC8B9]">{p.visionScore}</strong>
                    </span>
                  )}
                  {p.damageTaken != null && (
                    <span>
                      {takenLabel}:{" "}
                      <strong className="text-[#F0E6D2]">
                        {fmtK(p.damageTaken)}
                      </strong>
                    </span>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>
      ))}
    </div>
  </div>
);

export const MatchOverview: React.FC<MatchOverviewProps> = ({
  summary,
  uiLanguage,
  onRegenerate,
}) => {
  const t = getUiStrings(uiLanguage);
  const { version, findItems } = useDDragon();
  const [copied, setCopied] = useState(false);
  const insight = summary.aiInsight;
  const totalGoals =
    summary.goalsCompleted + summary.goalsFailed + summary.goalsPending;
  const reviewItems = insight
    ? findItems(insight.itemizationReview, 4)
    : [];

  const handleCopyPrompt = async () => {
    try {
      const promptText = await invoke<string>("get_post_match_prompt");
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(promptText);
      } else {
        const ta = document.createElement("textarea");
        ta.value = promptText;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2500);
    } catch {
      // Ignore clipboard failure
    }
  };

  const gradeBadgeCls = (() => {
    const g = (insight?.grade || "").toUpperCase();
    if (g.startsWith("S"))
      return "from-[#F0E6D2] via-[#C89B3C] to-[#785A28] text-[#010A13] border-[#F0E6D2]";
    if (g.startsWith("A"))
      return "from-[#CDFAFA] via-[#0AC8B9] to-[#066B63] text-[#010A13] border-[#CDFAFA]";
    if (g.startsWith("B"))
      return "from-[#7DD3FC] via-[#0284C7] to-[#0C4A6E] text-white border-[#7DD3FC]";
    return "from-[#463714] to-[#1E2328] text-[#F0E6D2] border-[#785A28]";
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
      <section className="hex-panel-gold p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-4">
            <div className="relative flex items-center gap-3 shrink-0">
              {insight?.grade ? (
                <div className="relative w-14 h-14 flex items-center justify-center">
                  <div
                    className={`w-11 h-11 rotate-45 rounded-[2px] bg-gradient-to-br border-2 flex items-center justify-center shadow-[0_0_16px_rgba(200,155,60,0.45)] ${gradeBadgeCls}`}
                  >
                    <div className="-rotate-45 text-center leading-none">
                      <div className="text-[8px] font-bold uppercase opacity-75">
                        {t.gradeLabel}
                      </div>
                      <div className="font-lol-display text-xl font-extrabold">
                        {insight.grade}
                      </div>
                    </div>
                  </div>
                </div>
              ) : (
                <div className="w-12 h-12 rotate-45 rounded-[2px] bg-[#010A13] border border-[#C89B3C] flex items-center justify-center">
                  <Trophy className="-rotate-45 w-6 h-6 text-[#C89B3C]" />
                </div>
              )}

              <ChampionAvatar
                champion={summary.champion}
                isMe
                isAlly
                size="lg"
              />
            </div>

            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="font-lol-display text-xl font-bold text-[#F0E6D2] tracking-wide">
                  {summary.champion} ({summary.inGameName})
                </h2>
                {summary.matchResult && (
                  <span
                    className={`px-2.5 py-0.5 rounded-[2px] text-[10px] font-extrabold uppercase tracking-wider border ${
                      summary.matchResult === "WIN"
                        ? "bg-[#07262B] text-[#6EE7B7] border-[#2ED88B]"
                        : "bg-[#3B1016] text-[#FFD0D2] border-[#D13639]"
                    }`}
                  >
                    {summary.matchResult === "WIN"
                      ? t.victoryLabel
                      : t.defeatLabel}
                  </span>
                )}
                <span className="px-2.5 py-0.5 rounded-[2px] text-[10px] font-bold uppercase tracking-wider bg-[#010A13] text-[#C8AA6E] border border-[#785A28]">
                  {summary.gameMode || "MATCH"} · {summary.duration}
                </span>
                {summary.eogEnriched && (
                  <span className="px-2 py-0.5 rounded-[2px] text-[10px] font-mono bg-[#07262B] text-[#0AC8B9] border border-[#0AC8B9]/50">
                    LCU {summary.allies.length + summary.enemies.length}/10
                  </span>
                )}
              </div>

              {insight?.headline ? (
                <p className="mt-1 text-sm font-medium text-[#CDFAFA]">
                  {insight.headline}
                </p>
              ) : (
                <p className="mt-1 text-xs text-[#A09B8C]">
                  {t.tabOverview}
                </p>
              )}

              <div className="mt-3">
                <ItemIconRow
                  items={summary.myItems}
                  size="md"
                  slots={6}
                  showNames
                  emptyText={t.noItemsYet}
                />
              </div>
            </div>
          </div>

          <div className="flex flex-col items-end gap-2">
            <div className="flex items-center gap-2">
              <span className="px-2.5 py-1 rounded-[2px] bg-[#010A13] border border-[#785A28] text-[11px] font-mono text-[#A09B8C]">
                Model: <strong className="text-[#C8AA6E]">{summary.insightModel}</strong>
                {summary.insightLatencyMs
                  ? ` · ${(summary.insightLatencyMs / 1000).toFixed(1)}s`
                  : ""}
              </span>
              <button
                onClick={handleCopyPrompt}
                className="hex-btn flex items-center gap-1.5 px-3 py-1.5 text-xs uppercase tracking-wider cursor-pointer"
              >
                {copied ? (
                  <Check className="w-3.5 h-3.5 text-[#2ED88B]" />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-[#0AC8B9]" />
                )}
                {copied ? t.promptCopied : t.copyPrompt}
              </button>
              <button
                onClick={onRegenerate}
                disabled={summary.insightStatus === "generating"}
                className="hex-btn-gold flex items-center gap-1.5 px-3.5 py-1.5 text-xs uppercase tracking-wider cursor-pointer"
              >
                {summary.insightStatus === "generating" ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : summary.insightStatus === "idle" && !insight ? (
                  <Sparkles className="w-3.5 h-3.5" />
                ) : (
                  <RefreshCw className="w-3.5 h-3.5" />
                )}
                {summary.insightStatus === "idle" && !insight
                  ? t.generateReview
                  : t.reanalyze}
              </button>
            </div>
            <span className="text-[11px] text-[#A09B8C] font-mono">
              {t.generatedAt} {summary.generatedAt}
            </span>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-2 sm:grid-cols-5 gap-2.5">
          <div className="rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/70 p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#A09B8C]">
              KDA
            </div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#F0E6D2]">
              {summary.kda}
            </div>
          </div>
          <div className="rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/70 p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#A09B8C]">
              {t.csLabel}
            </div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#F0E6D2]">
              {summary.cs}{" "}
              <span className="text-xs text-[#0AC8B9]">
                ({summary.csPerMin}/m)
              </span>
            </div>
          </div>
          <div className="rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/70 p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#A09B8C]">
              {t.kpLabel}
            </div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#2ED88B]">
              {summary.killParticipationPct}%
            </div>
          </div>
          <div className="rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/70 p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#A09B8C]">
              {summary.eogEnriched ? t.totalGoldLabel : t.goldLabel}
            </div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#C89B3C]">
              {summary.finalGold.toLocaleString()}g
            </div>
          </div>
          <div className="rounded-[2px] bg-[#010A13]/85 border border-[#785A28]/70 p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#A09B8C]">
              {t.coachGoalsLabel}
            </div>
            <div className="mt-0.5 text-base font-bold font-mono text-[#F0E6D2]">
              {summary.goalsCompleted}/{totalGoals}{" "}
              <span className="text-xs text-[#A09B8C]">{t.doneShort}</span>
            </div>
          </div>
        </div>
      </section>

      <section className="hex-panel p-5 space-y-4">
        <div className="flex items-center justify-between pb-2 border-b border-[#463714]/80">
          <h3 className="font-lol-display text-sm font-bold uppercase tracking-[0.1em] text-[#C8AA6E] flex items-center gap-2">
            <Brain className="w-4 h-4 text-[#0AC8B9]" /> {t.aiInsightTitle}
          </h3>
          {summary.insightStatus === "ready" && (
            <span className="px-2.5 py-0.5 rounded-[2px] text-[10px] font-bold uppercase tracking-wider bg-[#07262B] text-[#CDFAFA] border border-[#0AC8B9]/60">
              {t.insightReady}
            </span>
          )}
        </div>

        {summary.insightStatus === "idle" && !insight && (
          <div className="rounded-[2px] bg-[#010A13]/90 border border-[#785A28]/80 p-5 flex flex-wrap items-center justify-between gap-4">
            <p className="text-xs text-[#F0E6D2] max-w-2xl leading-relaxed">
              {t.insightIdleDesc}
            </p>
            <div className="flex items-center gap-2 shrink-0">
              <button
                onClick={handleCopyPrompt}
                className="hex-btn flex items-center gap-1.5 px-3.5 py-1.5 text-xs uppercase tracking-wider cursor-pointer"
              >
                {copied ? (
                  <Check className="w-3.5 h-3.5 text-[#2ED88B]" />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-[#0AC8B9]" />
                )}
                {copied ? t.promptCopied : t.copyPrompt}
              </button>
              <button
                onClick={onRegenerate}
                className="hex-btn-gold flex items-center gap-1.5 px-4 py-1.5 text-xs uppercase tracking-wider cursor-pointer"
              >
                <Sparkles className="w-3.5 h-3.5" />
                {t.generateReview}
              </button>
            </div>
          </div>
        )}

        {summary.insightStatus === "generating" && (
          <div className="rounded-[2px] bg-[#010A13] border border-[#0AC8B9]/50 p-6 flex items-center gap-4">
            <Loader2 className="w-7 h-7 text-[#0AC8B9] animate-spin shrink-0" />
            <div>
              <p className="text-sm font-semibold text-[#CDFAFA]">
                {t.insightGenerating}{" "}
                <span className="font-mono text-[#C89B3C]">
                  {summary.insightModel}
                </span>
                ...
              </p>
            </div>
          </div>
        )}

        {summary.insightStatus === "error" && (
          <div className="rounded-[2px] bg-[#3B1016]/80 border border-[#D13639] p-4 flex items-center justify-between gap-3 text-xs text-[#FFD0D2]">
            <span>
              {t.insightErrorPrefix} {summary.insightError || "Unknown error"}
            </span>
            <button
              onClick={onRegenerate}
              className="hex-btn-stop px-3 py-1 font-semibold shrink-0"
            >
              {t.retry}
            </button>
          </div>
        )}

        {insight ? (
          <div className="space-y-4">
            {insight.phases.length > 0 && (
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {insight.phases.map((p, idx) => (
                  <div key={`${p.phase}-${idx}`} className="hex-card p-3.5">
                    <div className="flex items-center justify-between gap-2 mb-1.5">
                      <span className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C89B3C]">
                        {p.phase}
                      </span>
                      <span className="px-2 py-0.5 rounded-[2px] text-[10px] font-bold bg-[#010A13] border border-[#785A28] text-[#F0E6D2]">
                        {p.rating}
                      </span>
                    </div>
                    <p className="text-xs text-[#E4DBC8] leading-relaxed">
                      {p.summary}
                    </p>
                  </div>
                ))}
              </div>
            )}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div className="rounded-[2px] bg-[#071D17]/75 border border-[#1E6E52] border-l-2 border-l-[#2ED88B] p-4">
                <h4 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#6EE7B7] flex items-center gap-1.5 mb-2">
                  <Sparkles className="w-3.5 h-3.5" /> {t.strengthsTitle}
                </h4>
                <ul className="space-y-1.5 text-xs text-[#F0E6D2] list-disc pl-4">
                  {insight.strengths.map((s, i) => (
                    <li key={i} className="leading-relaxed">
                      {s}
                    </li>
                  ))}
                </ul>
              </div>

              <div className="rounded-[2px] bg-[#1D090E]/75 border border-[#6E1E26] border-l-2 border-l-[#D13639] p-4">
                <h4 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#FFD0D2] flex items-center gap-1.5 mb-2">
                  <ShieldAlert className="w-3.5 h-3.5" /> {t.mistakesTitle}
                </h4>
                <ul className="space-y-1.5 text-xs text-[#F0E6D2] list-disc pl-4">
                  {insight.mistakes.map((m, i) => (
                    <li key={i} className="leading-relaxed">
                      {m}
                    </li>
                  ))}
                </ul>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {insight.goalExecution && (
                <div className="hex-card p-4">
                  <h4 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C89B3C] flex items-center gap-1.5 mb-1.5">
                    <Target className="w-3.5 h-3.5" /> {t.goalEvalTitle}
                  </h4>
                  <p className="text-xs text-[#E4DBC8] leading-relaxed">
                    {insight.goalExecution}
                  </p>
                </div>
              )}

              {insight.itemizationReview && (
                <div className="hex-card p-4">
                  <h4 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C8AA6E] flex items-center gap-1.5 mb-1.5">
                    <Award className="w-3.5 h-3.5" /> {t.itemEvalTitle}
                  </h4>
                  <p className="text-xs text-[#E4DBC8] leading-relaxed">
                    {insight.itemizationReview}
                  </p>
                  {reviewItems.length > 0 && (
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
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

            {insight.nextGamePlan.length > 0 && (
              <div className="rounded-[2px] bg-[#071C28]/80 border border-[#0AC8B9]/55 p-4">
                <h4 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#CDFAFA] flex items-center gap-1.5 mb-2.5">
                  <TrendingUp className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.nextGameTitle}
                </h4>
                <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
                  {insight.nextGamePlan.map((step, i) => (
                    <div
                      key={i}
                      className="rounded-[2px] bg-[#010A13]/90 border border-[#785A28]/70 p-2.5 text-xs text-[#F0E6D2]"
                    >
                      <span className="font-mono font-bold text-[#0AC8B9] mr-1.5">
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
            <div className="hex-card p-4 text-sm text-[#F0E6D2] whitespace-pre-wrap leading-relaxed">
              {summary.markdown}
            </div>
          )
        )}
      </section>

      {summary.goals.length > 0 && (
        <section className="hex-panel p-5">
          <div className="flex flex-wrap items-center justify-between gap-2 pb-2.5 mb-3 border-b border-[#463714]/80">
            <h3 className="font-lol-display text-sm font-bold uppercase tracking-[0.09em] text-[#C8AA6E] flex items-center gap-2">
              <Target className="w-4 h-4 text-[#C89B3C]" /> {t.goalsScorecardTitle}
            </h3>
            <div className="flex items-center gap-2 text-xs font-mono">
              <span className="px-2 py-0.5 rounded-[2px] bg-[#0E3629] text-[#6EE7B7] border border-[#2ED88B]/50">
                {t.filterCompleted}: {summary.goalsCompleted}
              </span>
              <span className="px-2 py-0.5 rounded-[2px] bg-[#3B1016] text-[#FFD0D2] border border-[#D13639]/50">
                {t.filterFailed}: {summary.goalsFailed}
              </span>
              <span className="px-2 py-0.5 rounded-[2px] bg-[#2A1F0B] text-[#F0E6D2] border border-[#C89B3C]/50">
                {t.filterPending}: {summary.goalsPending}
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-2 max-h-72 overflow-y-auto pr-1">
            {sortedGoals.map((g) => (
              <div
                key={g.id}
                className="hex-card px-3 py-2 text-xs flex items-start justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 mb-0.5">
                    <span className="font-mono text-[10px] font-bold text-[#C89B3C]">
                      {g.shortId} · {g.gameTime} · ★{g.importance}
                    </span>
                  </div>
                  <p className="text-[#F0E6D2] leading-snug">{g.chat}</p>
                  {g.statusReason && (
                    <p className="text-[11px] italic text-[#A09B8C] mt-0.5">
                      {g.statusReason}
                    </p>
                  )}
                </div>
                {g.status === "completed" ? (
                  <CheckCircle2 className="w-4 h-4 text-[#2ED88B] shrink-0 mt-0.5" />
                ) : g.status === "failed" ? (
                  <XCircle className="w-4 h-4 text-[#D13639] shrink-0 mt-0.5" />
                ) : (
                  <Clock className="w-4 h-4 text-[#C89B3C] shrink-0 mt-0.5" />
                )}
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <MiniScoreboardColumn
          title={t.blueTeam}
          players={summary.allies}
          accent="text-[#CDFAFA]"
          headerCls="bg-gradient-to-r from-[#072B36] to-[#091428] border border-[#0AC8B9]/60"
          champsUnit={t.champsCount}
          dmgLabel={t.dmgShort}
          takenLabel={t.takenShort}
          visionLabel={t.visionShort}
        />
        <MiniScoreboardColumn
          title={t.redTeam}
          players={summary.enemies}
          accent="text-[#FFD0D2]"
          headerCls="bg-gradient-to-r from-[#360E15] to-[#091428] border border-[#D13639]/60"
          champsUnit={t.champsCount}
          dmgLabel={t.dmgShort}
          takenLabel={t.takenShort}
          visionLabel={t.visionShort}
        />
      </section>

      <section className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="hex-panel p-4 space-y-3">
          <h3 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C8AA6E] flex items-center gap-1.5">
            <Flame className="w-3.5 h-3.5 text-[#C89B3C]" /> {t.objectivesTimelineTitle}
          </h3>

          {summary.objectives.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {summary.objectives.map((o) => (
                <span
                  key={o.eventId}
                  className="px-2 py-1 rounded-[2px] bg-[#010A13] border border-[#785A28] text-[11px] font-mono text-[#F0E6D2]"
                >
                  <strong className="text-[#C89B3C]">{o.gameTime}</strong>{" "}
                  {o.eventName} {o.detail ? `(${o.detail})` : ""}
                </span>
              ))}
            </div>
          )}

          {summary.timeline.length > 0 && (
            <div className="max-h-56 overflow-y-auto space-y-1 pr-1">
              {summary.timeline.map((cp, idx) => (
                <div
                  key={`${cp.gameTime}-${idx}`}
                  className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-[2px] bg-[#010A13] border border-[#463714]/80 text-[11px] font-mono"
                >
                  <span className="text-[#C89B3C] font-bold">{cp.gameTime}</span>
                  <span className="text-[#F0E6D2]">
                    Lv{cp.level} · {cp.kda} · {cp.cs} CS
                  </span>
                  <span className="text-[#C8AA6E]">{cp.gold}g</span>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="hex-panel p-4">
          <h3 className="font-lol-display text-xs font-bold uppercase tracking-wider text-[#C8AA6E] mb-2.5">
            {t.eventsChronologyTitle} ({summary.events.length} {t.eventsUnit})
          </h3>
          {summary.events.length === 0 ? (
            <p className="text-xs text-[#A09B8C] italic">{t.noEventsYet}</p>
          ) : (
            <div className="max-h-64 overflow-y-auto space-y-1.5 pr-1">
              {[...summary.events].reverse().map((ev) => (
                <div
                  key={ev.id}
                  className="flex items-start gap-2 px-2.5 py-1.5 rounded-[2px] bg-[#010A13] border border-[#463714]/80 text-[11px]"
                >
                  <span className="font-mono text-[#C89B3C] shrink-0">
                    {ev.gameTime}
                  </span>
                  <span className="text-[#F0E6D2]">{ev.summary}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
};
