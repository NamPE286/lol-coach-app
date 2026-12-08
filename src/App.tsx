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
import { SettingsModal } from "./components/SettingsModal";
import { getUiStrings } from "./i18n";
import type {
  AppConfig,
  BuildPathItem,
  ChampSelectAdvice,
  ChampSelectSnapshot,
  EngineStatus,
  MatchSnapshot,
  MatchSummary,
  StratCall,
  TrackedEvent,
  UiBootstrapState,
  VisionInsight,
} from "./types";

const DEFAULT_CONFIG: AppConfig = {
  playerName: "NamPE15",
  stratModel: "gemini-4-hydrogen-low",
  visionModel: "gemini-4-hydrogen-low",
  champSelectModel: "gemini-4-hydrogen-low",
  insightModel: "gemini-4-neon-xhigh",
  periodicStratSecs: 15,
  minimapIntervalSecs: 8,
  tabPromptIntervalSecs: 75,
  ttsEnabled: true,
  visionEnabled: true,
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
    tabStatus: "idle",
    agyBusy: false,
    visionBusy: false,
    lolWindow: null,
    overlayVisible: false,
    overlayLocked: true,
    detectedGameLanguage: "en",
    voiceStatus: "idle",
  });
  const [snapshot, setSnapshot] = useState<MatchSnapshot | null>(null);
  const [events, setEvents] = useState<TrackedEvent[]>([]);
  const [strats, setStrats] = useState<StratCall[]>([]);
  const [lastMinimap, setLastMinimap] = useState<VisionInsight | null>(null);
  const [lastTab, setLastTab] = useState<VisionInsight | null>(null);
  const [latestBuildHint, setLatestBuildHint] = useState<string | null>(null);
  const [buildPath, setBuildPath] = useState<BuildPathItem[]>([]);
  const [champSelect, setChampSelect] = useState<ChampSelectSnapshot | null>(null);
  const [champSelectAdvice, setChampSelectAdvice] = useState<ChampSelectAdvice | null>(null);
  const [summary, setSummary] = useState<MatchSummary | null>(null);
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
        setLastMinimap(boot.lastMinimap);
        setLastTab(boot.lastTab);
        setLatestBuildHint(boot.latestBuildHint ?? null);
        setBuildPath(boot.buildPath || []);
        setChampSelect(boot.champSelect ?? null);
        setChampSelectAdvice(boot.champSelectAdvice ?? null);
        setSummary(boot.summary);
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
    listen<VisionInsight>("lol:vision", (e) => {
      if (e.payload.kind === "tab") {
        setLastTab(e.payload);
      } else {
        setLastMinimap(e.payload);
      }
    }).then((u) => unlisteners.push(u));
    listen<MatchSummary>("lol:summary", (e) => {
      setSummary(e.payload);
      setActiveTab("summary");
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

  const handleRequestTab = async () => {
    await invoke("request_tab_now");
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

  const handleUpdateGoalStatus = async (
    id: string,
    nextStatus: "pending" | "completed" | "failed"
  ) => {
    await invoke("update_goal_status", {
      id,
      status: nextStatus,
      reason: null,
    });
  };

  const handleRegenerateInsight = async () => {
    await invoke("regenerate_match_insight");
  };

  const handleTestMinimap = async () => {
    try {
      const b64 = await invoke<string>("test_minimap_capture");
      setLastMinimap({
        id: "manual",
        kind: "minimap",
        gameTime: snapshot?.gameTime ?? "00:00",
        timestamp: new Date().toLocaleTimeString(),
        champions: [],
        visibleEnemies: [],
        missingEnemies: [],
        waveState: "Manual 1/4 screen capture test",
        opportunity: "none",
        danger: "none",
        objectiveTimers: "",
        summary: t.en
          ? "Bottom-right 1/4 capture OK"
          : "Chụp 1/4 góc dưới phải thành công",
        latencyMs: 0,
        previewB64: b64,
      });
    } catch (err) {
      console.error(err);
    }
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
        ttsProvider={config.ttsProvider}
        ttsLanguage={config.ttsLanguage}
        uiLanguage={config.uiLanguage}
        voiceEnabled={config.voiceEnabled}
        voicePttKey={config.voicePttKey}
        onStart={handleStart}
        onStop={handleStop}
        onRequestTab={handleRequestTab}
        onTriggerStrat={handleTriggerStrat}
        onToggleOverlayVisible={handleToggleOverlayVisible}
        onToggleOverlayLocked={handleToggleOverlayLocked}
        onChangeTtsProvider={handleChangeTtsProvider}
        onTestTts={handleTestTts}
        onOpenSettings={() => setShowSettings(true)}
      />

      {/* LoL Hextech Client Navigation Bar */}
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
                lastMinimap={lastMinimap}
                latestBuildHint={latestBuildHint}
                buildPath={buildPath}
                uiLanguage={config.uiLanguage}
                onTestMinimap={handleTestMinimap}
              />
            )}
            <StratFeed
              strats={strats}
              conversationId={status.conversationId}
              uiLanguage={config.uiLanguage}
              onUpdateGoalStatus={handleUpdateGoalStatus}
            />
          </section>

          <aside className="xl:col-span-4 flex flex-col gap-3 min-h-0 overflow-y-auto pr-0.5">
            <EventTimeline
              events={events}
              lastTab={lastTab}
              uiLanguage={config.uiLanguage}
            />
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
        <main className="flex-1 min-h-0 p-3 overflow-y-auto">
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
                  {t.waitingEndDesc}
                </p>
              </div>
            </div>
          )}
        </main>
      )}

      {showSettings && (
        <SettingsModal
          config={config}
          detectedGameLanguage={status.detectedGameLanguage}
          onSave={handleSaveConfig}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
}

export default App;
