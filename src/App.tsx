import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Swords, Trophy, Users } from "lucide-react";
import { TopBar } from "./components/TopBar";
import { HeroStatusCard } from "./components/HeroStatusCard";
import { StratFeed } from "./components/StratFeed";
import { TeamPanel } from "./components/TeamPanel";
import { EventTimeline } from "./components/EventTimeline";
import { SettingsModal } from "./components/SettingsModal";
import type {
  AppConfig,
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
  periodicStratSecs: 15,
  minimapIntervalSecs: 8,
  tabPromptIntervalSecs: 75,
  ttsEnabled: true,
  visionEnabled: true,
  overlayEnabled: true,
  ttsRate: 2,
  ttsProvider: "edge_vi_female",
};

type AppTab = "strat" | "players" | "summary";

export function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [status, setStatus] = useState<EngineStatus>({
    running: false,
    phase: "idle",
    tabStatus: "idle",
    agyBusy: false,
    visionBusy: false,
  });
  const [snapshot, setSnapshot] = useState<MatchSnapshot | null>(null);
  const [events, setEvents] = useState<TrackedEvent[]>([]);
  const [strats, setStrats] = useState<StratCall[]>([]);
  const [lastMinimap, setLastMinimap] = useState<VisionInsight | null>(null);
  const [lastTab, setLastTab] = useState<VisionInsight | null>(null);
  const [latestBuildHint, setLatestBuildHint] = useState<string | null>(null);
  const [summary, setSummary] = useState<MatchSummary | null>(null);
  const [overlayVisible, setOverlayVisible] = useState(false);
  const [overlayLocked, setOverlayLocked] = useState(true);
  const [activeTab, setActiveTab] = useState<AppTab>("strat");
  const [showSettings, setShowSettings] = useState(false);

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
        setSummary(boot.summary);
        setOverlayVisible(boot.status.running && boot.config.overlayEnabled);
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];

    listen<EngineStatus>("lol:engine_status", (e) => setStatus(e.payload)).then(
      (u) => unlisteners.push(u)
    );
    listen<MatchSnapshot>("lol:state", (e) => setSnapshot(e.payload)).then(
      (u) => unlisteners.push(u)
    );
    listen<TrackedEvent>("lol:event", (e) => {
      setEvents((prev) => [...prev.slice(-119), e.payload]);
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
    if (config.overlayEnabled) {
      setOverlayVisible(true);
      setOverlayLocked(true);
    }
  };

  const handleStop = async () => {
    await invoke("stop_coach");
    setOverlayVisible(false);
  };

  const handleToggleOverlayVisible = async () => {
    const next = !overlayVisible;
    await invoke("set_overlay_visible", { visible: next });
    setOverlayVisible(next);
    if (next) setOverlayLocked(true);
  };

  const handleToggleOverlayLocked = async () => {
    const next = !overlayLocked;
    await invoke("set_overlay_locked", { locked: next });
    setOverlayLocked(next);
    if (!next) setOverlayVisible(true);
  };

  const handleRequestTab = async () => {
    await invoke("request_tab_now");
  };

  const handleTriggerStrat = async () => {
    await invoke("trigger_strat_now");
  };

  const handleTestTts = async () => {
    const sample =
      config.ttsProvider !== "sapi_en"
        ? "Coach sẵn sàng, chúc bạn thắng trận!"
        : "Coach ready, good luck";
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
        summary: "Manual bottom-right 1/4 screen capture OK",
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
    <div className="min-h-screen h-screen flex flex-col bg-[#0a0e17] text-slate-100 overflow-hidden">
      <TopBar
        status={status}
        gameTime={snapshot?.gameTime}
        gameMode={snapshot?.gameMode}
        overlayVisible={overlayVisible}
        overlayLocked={overlayLocked}
        onStart={handleStart}
        onStop={handleStop}
        onRequestTab={handleRequestTab}
        onTriggerStrat={handleTriggerStrat}
        onToggleOverlayVisible={handleToggleOverlayVisible}
        onToggleOverlayLocked={handleToggleOverlayLocked}
        onTestTts={handleTestTts}
        onOpenSettings={() => setShowSettings(true)}
      />

      {/* Clean Tab Navigation Bar */}
      <nav className="flex items-center gap-2 px-4 py-2 bg-[#0d1320] border-b border-[#25314d] text-xs">
        <button
          onClick={() => setActiveTab("strat")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold border transition ${
            activeTab === "strat"
              ? "bg-[#c8aa6e]/20 border-[#c8aa6e] text-[#f0e6d2]"
              : "bg-[#111827] border-[#25314d] text-slate-400 hover:text-slate-200"
          }`}
        >
          <Swords className="w-3.5 h-3.5 text-[#c8aa6e]" /> Live Strat & Mục tiêu
          {pendingGoalsCount > 0 && (
            <span className="px-1.5 py-0.2 rounded-full bg-amber-500/20 text-amber-200 font-mono text-[10px]">
              {pendingGoalsCount}
            </span>
          )}
        </button>

        <button
          onClick={() => setActiveTab("players")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold border transition ${
            activeTab === "players"
              ? "bg-[#c8aa6e]/20 border-[#c8aa6e] text-[#f0e6d2]"
              : "bg-[#111827] border-[#25314d] text-slate-400 hover:text-slate-200"
          }`}
        >
          <Users className="w-3.5 h-3.5 text-sky-400" /> Players & Trang bị
          {totalPlayers > 0 && (
            <span className="px-1.5 py-0.2 rounded-full bg-sky-500/20 text-sky-200 font-mono text-[10px]">
              {snapshot?.allies.length ?? 0}v{snapshot?.enemies.length ?? 0}
            </span>
          )}
        </button>

        <button
          onClick={() => setActiveTab("summary")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold border transition ${
            activeTab === "summary"
              ? "bg-[#c8aa6e]/20 border-[#c8aa6e] text-[#f0e6d2]"
              : "bg-[#111827] border-[#25314d] text-slate-400 hover:text-slate-200"
          }`}
        >
          <Trophy className="w-3.5 h-3.5 text-[#c8aa6e]" /> Tổng kết trận
          {summary && (
            <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
          )}
        </button>
      </nav>

      {status.lastError && (
        <div className="px-4 py-1.5 bg-rose-950/60 border-b border-rose-500/40 text-xs text-rose-200 font-mono">
          Error: {status.lastError}
        </div>
      )}

      {activeTab === "strat" && (
        <main className="flex-1 min-h-0 grid grid-cols-1 xl:grid-cols-12 gap-3 p-3 overflow-hidden">
          <section className="xl:col-span-8 flex flex-col gap-3 min-h-0">
            <HeroStatusCard
              snapshot={snapshot}
              lastMinimap={lastMinimap}
              latestBuildHint={latestBuildHint}
              onTestMinimap={handleTestMinimap}
            />
            <StratFeed
              strats={strats}
              conversationId={status.conversationId}
              onUpdateGoalStatus={handleUpdateGoalStatus}
            />
          </section>

          <aside className="xl:col-span-4 flex flex-col gap-3 min-h-0 overflow-y-auto pr-0.5">
            <EventTimeline events={events} lastTab={lastTab} />
          </aside>
        </main>
      )}

      {activeTab === "players" && (
        <main className="flex-1 min-h-0 p-3 overflow-hidden">
          <TeamPanel
            allies={snapshot?.allies ?? []}
            enemies={snapshot?.enemies ?? []}
          />
        </main>
      )}

      {activeTab === "summary" && (
        <main className="flex-1 min-h-0 p-3 overflow-y-auto">
          {summary ? (
            <div className="max-w-3xl mx-auto rounded-2xl bg-[#111827] border border-[#c8aa6e]/50 shadow-xl overflow-hidden">
              <div className="flex items-center justify-between px-5 py-4 bg-[#161f33] border-b border-[#25314d]">
                <div className="flex items-center gap-3">
                  <Trophy className="w-5 h-5 text-[#c8aa6e]" />
                  <div>
                    <h2 className="text-base font-bold text-[#f0e6d2]">
                      Tổng kết trận · {summary.champion} ({summary.inGameName})
                    </h2>
                    <p className="text-xs text-slate-400 font-mono">
                      KDA {summary.kda} · {summary.cs} CS · Thời lượng{" "}
                      {summary.duration} · {summary.generatedAt}
                    </p>
                  </div>
                </div>
              </div>
              <div className="p-5 text-sm text-slate-200 leading-relaxed whitespace-pre-wrap">
                {summary.markdown}
              </div>
            </div>
          ) : (
            <div className="h-full flex items-center justify-center text-sm text-slate-500">
              Tổng kết sau trận sẽ tự động xuất hiện tại đây khi trận đấu kết thúc.
            </div>
          )}
        </main>
      )}

      {showSettings && (
        <SettingsModal
          config={config}
          onSave={handleSaveConfig}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
}

export default App;
