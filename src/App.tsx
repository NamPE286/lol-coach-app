import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Loader2, Swords, Trophy, Users } from "lucide-react";
import { TopBar } from "./components/TopBar";
import { HeroStatusCard } from "./components/HeroStatusCard";
import { ChampSelectPanel } from "./components/ChampSelectPanel";
import { StratFeed } from "./components/StratFeed";
import { TeamPanel } from "./components/TeamPanel";
import { EventTimeline } from "./components/EventTimeline";
import { MatchOverview } from "./components/MatchOverview";
import { MatchHistorySidebar } from "./components/MatchHistorySidebar";
import { SettingsModal } from "./components/SettingsModal";
import { getUiStrings } from "./i18n";
import type {
  AppConfig,
  BuildPathItem,
  ChampSelectAdvice,
  ChampSelectSnapshot,
  EngineStatus,
  GameDbStatus,
  MatchHistoryEntry,
  MatchSnapshot,
  MatchSummary,
  StratCall,
  TrackedEvent,
  UiBootstrapState,
} from "./types";

const DEFAULT_CONFIG: AppConfig = {
  playerName: "NamPE15",
  stratModel: "gemini-4-hydrogen-low",
  champSelectModel: "gemini-4-hydrogen-low",
  insightModel: "gemini-4-neon-xhigh",
  periodicStratSecs: 45,
  coachEnabled: true,
  ttsEnabled: true,
  overlayEnabled: true,
  ttsRate: 2,
  ttsProvider: "edge_vi_male",
  uiLanguage: "vi",
  gameLanguage: "auto",
  ttsLanguage: "vi",
  voiceEnabled: true,
  voicePttKey: "mouse3",
  overlayPeekOnNewQuest: true,
};

type AppTab = "strat" | "players" | "summary";

export function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [status, setStatus] = useState<EngineStatus>({
    running: true,
    phase: "waiting",
    agyBusy: false,
    lolWindow: null,
    overlayVisible: false,
    overlayLocked: true,
    detectedGameLanguage: "en",
    voiceStatus: "idle",
  });
  const [snapshot, setSnapshot] = useState<MatchSnapshot | null>(null);
  const [events, setEvents] = useState<TrackedEvent[]>([]);
  const [strats, setStrats] = useState<StratCall[]>([]);
  const [latestBuildHint, setLatestBuildHint] = useState<string | null>(null);
  const [buildPath, setBuildPath] = useState<BuildPathItem[]>([]);
  const [champSelect, setChampSelect] = useState<ChampSelectSnapshot | null>(null);
  const [champSelectAdvice, setChampSelectAdvice] = useState<ChampSelectAdvice | null>(null);
  const [summary, setSummary] = useState<MatchSummary | null>(null);
  const [matchHistory, setMatchHistory] = useState<MatchHistoryEntry[]>([]);
  const [gameDb, setGameDb] = useState<GameDbStatus | undefined>(undefined);
  const [activeTab, setActiveTab] = useState<AppTab>("strat");
  const [showSettings, setShowSettings] = useState(false);

  const t = getUiStrings(config.uiLanguage);

  useEffect(() => {
    invoke<UiBootstrapState>("get_initial_state")
      .then((boot) => {
        setConfig(boot.config);
        setStatus(boot.status);
        setSnapshot(boot.snapshot);
        setEvents(boot.events);
        setStrats(boot.strats);
        setLatestBuildHint(boot.latestBuildHint ?? null);
        setBuildPath(boot.buildPath || []);
        setChampSelect(boot.champSelect ?? null);
        setChampSelectAdvice(boot.champSelectAdvice ?? null);
        setSummary(boot.summary);
        setMatchHistory(boot.matchHistory || []);
        setGameDb(boot.gameDb);
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];

    listen<EngineStatus>("lol:engine_status", (e) => {
      setStatus(e.payload);
      if (e.payload.phase === "champ_select" || e.payload.phase === "loading") {
        setActiveTab("strat");
      }
    }).then((u) => unlisteners.push(u));
    listen<AppConfig>("lol:config_updated", (e) => setConfig(e.payload)).then(
      (u) => unlisteners.push(u)
    );
    listen<MatchSnapshot>("lol:state", (e) => setSnapshot(e.payload)).then(
      (u) => unlisteners.push(u)
    );
    listen<TrackedEvent>("lol:event", (e) => {
      setEvents((prev) => [...prev.slice(-199), e.payload]);
    }).then((u) => unlisteners.push(u));
    listen<StratCall>("lol:strat", (e) => {
      setStrats((prev) => {
        if (prev.some((s) => s.id === e.payload.id)) return prev;
        return [e.payload, ...prev.slice(0, 59)];
      });
      if (e.payload.buildHint) {
        setLatestBuildHint(e.payload.buildHint);
      }
    }).then((u) => unlisteners.push(u));
    listen<StratCall[]>("lol:strats_sync", (e) => {
      setStrats(e.payload);
    }).then((u) => unlisteners.push(u));
    listen<BuildPathItem[]>("lol:build_path", (e) => {
      setBuildPath(e.payload || []);
    }).then((u) => unlisteners.push(u));
    listen<ChampSelectSnapshot | null>("lol:champ_select", (e) => {
      setChampSelect(e.payload ?? null);
    }).then((u) => unlisteners.push(u));
    listen<ChampSelectAdvice | null>("lol:champ_select_advice", (e) => {
      setChampSelectAdvice(e.payload ?? null);
    }).then((u) => unlisteners.push(u));
    listen<MatchSummary | null>("lol:summary", (e) => {
      setSummary(e.payload ?? null);
      if (e.payload) {
        setActiveTab("summary");
      }
    }).then((u) => unlisteners.push(u));
    listen<MatchHistoryEntry[]>("lol:match_history", (e) => {
      setMatchHistory(e.payload || []);
    }).then((u) => unlisteners.push(u));
    listen<GameDbStatus>("lol:game_db_status", (e) => {
      setGameDb(e.payload);
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((u) => u());
    };
  }, []);

  const handleStart = async () => {
    await invoke("start_coach");
  };

  const handleStop = async () => {
    await invoke("stop_coach");
  };

  const handleToggleOverlayVisible = async () => {
    const next = !status.overlayVisible;
    await invoke("set_overlay_visible", { visible: next });
  };

  const handleToggleOverlayLocked = async () => {
    const next = !status.overlayLocked;
    await invoke("set_overlay_locked", { locked: next });
  };

  const handleTriggerStrat = async () => {
    await invoke("trigger_strat_now");
  };

  const handleChangeTtsProvider = async (provider: string) => {
    const nextCfg = { ...config, ttsProvider: provider };
    const saved = await invoke<AppConfig>("update_config", { config: nextCfg });
    setConfig(saved);
    const useVi = saved.ttsLanguage === "vi" && provider !== "sapi_en";
    const preview = useVi
      ? "Đã đổi giọng đọc coach thành công"
      : "Coach voice updated";
    await invoke("test_tts", { text: preview });
  };

  const handleTestTts = async () => {
    const useVi =
      config.ttsLanguage === "vi" && config.ttsProvider !== "sapi_en";
    const sample = useVi
      ? "Coach sẵn sàng, chúc bạn thắng trận!"
      : "Coach ready, good luck!";
    await invoke("test_tts", { text: sample });
  };

  const handleToggleTts = async () => {
    const nextCfg = { ...config, ttsEnabled: !config.ttsEnabled };
    const saved = await invoke<AppConfig>("update_config", { config: nextCfg });
    setConfig(saved);
  };

  const handleToggleCoach = async () => {
    const nextCfg = { ...config, coachEnabled: !config.coachEnabled };
    const saved = await invoke<AppConfig>("update_config", { config: nextCfg });
    setConfig(saved);
  };

  const handleSelectHistoryMatch = async (id: string) => {
    const detail = await invoke<MatchSummary>("get_match_history_detail", {
      id,
    });
    setSummary(detail);
    setActiveTab("summary");
  };

  const handleDeleteHistoryMatch = async (id: string) => {
    const nextList = await invoke<MatchHistoryEntry[]>(
      "delete_match_history",
      { id }
    );
    setMatchHistory(nextList);
  };

  const handleSyncGameDb = async () => {
    const nextDb = await invoke<GameDbStatus>("sync_game_db", { force: true });
    setGameDb(nextDb);
  };

  const handleRefreshQuests = async () => {
    await invoke("refresh_quests");
  };

  const handleRegenerateInsight = async () => {
    await invoke("regenerate_match_insight");
  };

  const handleSaveConfig = async (cfg: AppConfig) => {
    const saved = await invoke<AppConfig>("update_config", { config: cfg });
    setConfig(saved);
    setShowSettings(false);
  };

  const pendingGoalsCount = strats.filter(
    (s) => (s.status || "pending") === "pending"
  ).length;
  const totalPlayers =
    (snapshot?.allies.length ?? 0) + (snapshot?.enemies.length ?? 0);

  return (
    <div className="min-h-screen h-screen flex flex-col hex-bg text-[#F0E6D2] overflow-hidden">
      <TopBar
        status={status}
        gameTime={snapshot?.gameTime}
        gameMode={snapshot?.gameMode}
        overlayVisible={status.overlayVisible}
        overlayLocked={status.overlayLocked}
        coachEnabled={config.coachEnabled ?? true}
        ttsEnabled={config.ttsEnabled}
        ttsProvider={config.ttsProvider}
        ttsLanguage={config.ttsLanguage}
        uiLanguage={config.uiLanguage}
        voiceEnabled={config.voiceEnabled}
        voicePttKey={config.voicePttKey}
        onStart={handleStart}
        onStop={handleStop}
        onTriggerStrat={handleTriggerStrat}
        onToggleCoach={handleToggleCoach}
        onToggleOverlayVisible={handleToggleOverlayVisible}
        onToggleOverlayLocked={handleToggleOverlayLocked}
        onToggleTts={handleToggleTts}
        onChangeTtsProvider={handleChangeTtsProvider}
        onTestTts={handleTestTts}
        onOpenSettings={() => setShowSettings(true)}
      />

      {/* Navigation Bar */}
      <nav className="flex items-stretch gap-1 px-4 bg-[#050D1A]/95 border-b border-[#785A28]/60 text-xs">
        <button
          onClick={() => setActiveTab("strat")}
          className={`flex items-center gap-2 px-4 py-2.5 font-lol-display font-bold uppercase tracking-[0.09em] ${
            activeTab === "strat" ? "hex-tab-active" : "hex-tab"
          }`}
        >
          <Swords className="w-3.5 h-3.5 text-[#C89B3C]" /> {t.tabLiveStrat}
          {pendingGoalsCount > 0 && (
            <span className="px-1.5 py-0.2 rounded-[2px] bg-[#C89B3C]/20 border border-[#C89B3C]/50 text-[#F0E6D2] font-mono text-[10px]">
              {pendingGoalsCount}
            </span>
          )}
        </button>

        <button
          onClick={() => setActiveTab("players")}
          className={`flex items-center gap-2 px-4 py-2.5 font-lol-display font-bold uppercase tracking-[0.09em] ${
            activeTab === "players" ? "hex-tab-active" : "hex-tab"
          }`}
        >
          <Users className="w-3.5 h-3.5 text-[#0AC8B9]" /> {t.tabPlayers}
          {totalPlayers > 0 && (
            <span className="px-1.5 py-0.2 rounded-[2px] bg-[#0AC8B9]/15 border border-[#0AC8B9]/40 text-[#CDFAFA] font-mono text-[10px]">
              {snapshot?.allies.length ?? 0}v{snapshot?.enemies.length ?? 0}
            </span>
          )}
        </button>

        <button
          onClick={() => setActiveTab("summary")}
          className={`flex items-center gap-2 px-4 py-2.5 font-lol-display font-bold uppercase tracking-[0.09em] ${
            activeTab === "summary" ? "hex-tab-active" : "hex-tab"
          }`}
        >
          <Trophy className="w-3.5 h-3.5 text-[#C89B3C]" /> {t.tabOverview}
          {summary?.insightStatus === "generating" ? (
            <Loader2 className="w-3.5 h-3.5 text-[#0AC8B9] animate-spin" />
          ) : summary?.insightStatus === "ready" ? (
            <span className="w-2 h-2 rounded-full bg-[#0AC8B9] shadow-[0_0_6px_#0AC8B9]" />
          ) : matchHistory.length > 0 ? (
            <span className="px-1.5 py-0.2 rounded-[2px] bg-[#010A13] border border-[#785A28]/70 text-[#C8AA6E] font-mono text-[10px]">
              {matchHistory.length}
            </span>
          ) : null}
        </button>
      </nav>

      {status.lolWindow?.found &&
        status.lolWindow.windowMode === "fullscreen_exclusive" && (
          <div className="px-4 py-1.5 bg-[#3B1016]/90 border-b border-[#D13639]/80 text-xs text-[#FFD0D2] flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 text-[#C89B3C] shrink-0" />
            <span>
              {t.en
                ? `LoL (${status.lolWindow.width}×${status.lolWindow.height}) is running in Fullscreen Exclusive — Windows blocks overlays on Fullscreen Exclusive. Set LoL → Video → Window Mode to Borderless!`
                : `Phát hiện LoL (${status.lolWindow.width}×${status.lolWindow.height}) đang chạy Fullscreen Exclusive — Windows chặn mọi overlay đè lên chế độ này. Hãy vào LoL → Video → Window Mode chọn Borderless (Không viền) để Overlay hiện trong game!`}
            </span>
          </div>
        )}

      {!config.coachEnabled && (
        <div className="px-4 py-1.5 bg-[#071C28]/90 border-b border-[#0AC8B9]/50 text-xs text-[#CDFAFA]">
          {t.trackerOnlyBanner}
        </div>
      )}

      {status.lastError && (
        <div className="px-4 py-1.5 bg-[#3B1016]/90 border-b border-[#D13639]/70 text-xs text-[#FFD0D2] font-mono">
          Error: {status.lastError}
        </div>
      )}

      {activeTab === "strat" && (
        <main className="flex-1 min-h-0 grid grid-cols-1 xl:grid-cols-12 gap-3 p-3 overflow-hidden">
          <section className="xl:col-span-8 flex flex-col gap-3 min-h-0">
            {status.phase === "champ_select" && champSelect ? (
              <ChampSelectPanel
                champSelect={champSelect}
                advice={champSelectAdvice}
                uiLanguage={config.uiLanguage}
              />
            ) : (
              <HeroStatusCard
                snapshot={snapshot}
                latestBuildHint={latestBuildHint}
                buildPath={buildPath}
                uiLanguage={config.uiLanguage}
              />
            )}
            <StratFeed
              strats={strats}
              conversationId={status.conversationId}
              uiLanguage={config.uiLanguage}
              onRefreshQuests={handleRefreshQuests}
            />
          </section>

          <aside className="xl:col-span-4 flex flex-col gap-3 min-h-0 overflow-y-auto pr-0.5">
            <EventTimeline events={events} uiLanguage={config.uiLanguage} />
          </aside>
        </main>
      )}

      {activeTab === "players" && (
        <main className="flex-1 min-h-0 p-3 overflow-hidden">
          <TeamPanel
            allies={snapshot?.allies ?? []}
            enemies={snapshot?.enemies ?? []}
            uiLanguage={config.uiLanguage}
          />
        </main>
      )}

      {activeTab === "summary" && (
        <main className="flex-1 min-h-0 p-3 flex flex-col lg:flex-row gap-3 overflow-hidden">
          <MatchHistorySidebar
            entries={matchHistory}
            activeId={summary?.id}
            uiLanguage={config.uiLanguage}
            onSelect={handleSelectHistoryMatch}
            onDelete={handleDeleteHistoryMatch}
          />
          <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
            {summary ? (
              <MatchOverview
                summary={summary}
                uiLanguage={config.uiLanguage}
                onRegenerate={handleRegenerateInsight}
              />
            ) : (
              <div className="h-full flex flex-col items-center justify-center text-center px-4">
                <div className="hex-panel-gold px-8 py-6 max-w-md">
                  <Trophy className="w-8 h-8 text-[#C89B3C] mx-auto mb-2" />
                  <p className="font-lol-display text-sm font-bold uppercase tracking-wider text-[#F0E6D2]">
                    {t.waitingEndTitle}
                  </p>
                  <p className="text-xs text-[#A09B8C] mt-1">
                    {matchHistory.length > 0 ? t.selectMatchHint : t.waitingEndDesc}
                  </p>
                </div>
              </div>
            )}
          </div>
        </main>
      )}

      <footer className="px-4 py-1.5 bg-[#040A14]/95 border-t border-[#463714]/70 text-[10px] text-[#A09B8C] text-center leading-tight shrink-0">
        {t.riotDisclaimer}
      </footer>

      {showSettings && (
        <SettingsModal
          config={config}
          detectedGameLanguage={status.detectedGameLanguage}
          gameDb={gameDb}
          onSyncGameDb={handleSyncGameDb}
          onSave={handleSaveConfig}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
}

export default App;
