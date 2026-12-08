import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Trophy } from "lucide-react";
import { TopBar } from "./components/TopBar";
import { HeroStatusCard } from "./components/HeroStatusCard";
import { StratFeed } from "./components/StratFeed";
import { TeamPanel } from "./components/TeamPanel";
import { EventTimeline } from "./components/EventTimeline";
import { SummaryModal } from "./components/SummaryModal";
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
  ttsRate: 2,
};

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
  const [summary, setSummary] = useState<MatchSummary | null>(null);
  const [showSummary, setShowSummary] = useState(false);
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
        setSummary(boot.summary);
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
      setStrats((prev) => [e.payload, ...prev.slice(0, 59)]);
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
      setShowSummary(true);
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

  const handleRequestTab = async () => {
    await invoke("request_tab_now");
  };

  const handleTriggerStrat = async () => {
    await invoke("trigger_strat_now");
  };

  const handleTestTts = async () => {
    await invoke("test_tts", { text: "Coach ready, good luck" });
  };

  const handleTestMinimap = async () => {
    try {
      const b64 = await invoke<string>("test_minimap_capture");
      setLastMinimap({
        id: "manual",
        kind: "minimap",
        gameTime: snapshot?.gameTime ?? "00:00",
        timestamp: new Date().toLocaleTimeString(),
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

  return (
    <div className="min-h-screen h-screen flex flex-col bg-[#0a0e17] text-slate-100 overflow-hidden">
      <TopBar
        status={status}
        gameTime={snapshot?.gameTime}
        gameMode={snapshot?.gameMode}
        onStart={handleStart}
        onStop={handleStop}
        onRequestTab={handleRequestTab}
        onTriggerStrat={handleTriggerStrat}
        onTestTts={handleTestTts}
        onOpenSettings={() => setShowSettings(true)}
      />

      {status.lastError && (
        <div className="px-4 py-1.5 bg-rose-950/60 border-b border-rose-500/40 text-xs text-rose-200 font-mono">
          Error: {status.lastError}
        </div>
      )}

      {summary && !showSummary && (
        <div className="px-4 py-1.5 bg-[#161f33] border-b border-[#c8aa6e]/40 flex items-center justify-between text-xs">
          <span className="text-[#f0e6d2] flex items-center gap-1.5">
            <Trophy className="w-3.5 h-3.5 text-[#c8aa6e]" /> Post-game summary
            ready for {summary.champion} ({summary.inGameName})
          </span>
          <button
            onClick={() => setShowSummary(true)}
            className="px-2.5 py-0.5 rounded bg-[#c8aa6e] text-[#0a0e17] font-bold"
          >
            View Summary
          </button>
        </div>
      )}

      <main className="flex-1 min-h-0 grid grid-cols-1 xl:grid-cols-12 gap-3 p-3 overflow-hidden">
        <section className="xl:col-span-8 flex flex-col gap-3 min-h-0">
          <HeroStatusCard
            snapshot={snapshot}
            lastMinimap={lastMinimap}
            onTestMinimap={handleTestMinimap}
          />
          <StratFeed strats={strats} conversationId={status.conversationId} />
        </section>

        <aside className="xl:col-span-4 flex flex-col gap-3 min-h-0 overflow-y-auto pr-0.5">
          <TeamPanel
            allies={snapshot?.allies ?? []}
            enemies={snapshot?.enemies ?? []}
          />
          <EventTimeline events={events} lastTab={lastTab} />
        </aside>
      </main>

      {showSummary && summary && (
        <SummaryModal summary={summary} onClose={() => setShowSummary(false)} />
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
