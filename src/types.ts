export const TTS_VOICE_OPTIONS = [
  {
    id: "edge_vi_male",
    shortLabel: "Nam Minh (Bắc · Nam)",
    label: "Edge Neural VI — Nam Minh (Giọng Bắc · Nam, ~230ms)",
  },
  {
    id: "edge_vi_female",
    shortLabel: "Hoài My (Nam · Nữ)",
    label: "Edge Neural VI — Hoài My (Giọng Nam · Nữ, ~230ms)",
  },
  {
    id: "edge_multi_emma",
    shortLabel: "Emma (Đa ngôn ngữ · Nữ)",
    label: "Edge Multilingual — Emma (Việt + Anh chuẩn · Nữ)",
  },
  {
    id: "edge_multi_andrew",
    shortLabel: "Andrew (Đa ngôn ngữ · Nam)",
    label: "Edge Multilingual — Andrew (Việt + Anh chuẩn · Nam)",
  },
  {
    id: "sapi_en",
    shortLabel: "SAPI5 (Offline · EN)",
    label: "Windows SAPI5 Offline (Tiếng Anh, <50ms)",
  },
] as const;

export interface AppConfig {
  playerName: string;
  stratModel: string;
  visionModel: string;
  insightModel: string;
  periodicStratSecs: number;
  minimapIntervalSecs: number;
  tabPromptIntervalSecs: number;
  ttsEnabled: boolean;
  visionEnabled: boolean;
  overlayEnabled: boolean;
  ttsRate: number;
  ttsProvider: string;
}

export interface ItemSnapshot {
  id: number;
  name: string;
}

export interface PlayerSnapshot {
  inGameName: string;
  champion: string;
  displayLabel: string;
  team: string;
  isAlly: boolean;
  isMe: boolean;
  position: string;
  level: number;
  kills: number;
  deaths: number;
  assists: number;
  cs: number;
  isDead: boolean;
  respawnSecs: number;
  items: ItemSnapshot[];
}

export interface ObjectiveSummary {
  eventId: number;
  gameTime: string;
  eventName: string;
  detail: string;
}

export interface MatchSnapshot {
  inGame: boolean;
  gameTimeSecs: number;
  gameTime: string;
  gameMode: string;
  me: PlayerSnapshot | null;
  currentHp: number;
  maxHp: number;
  hpPct: number;
  currentGold: number;
  allies: PlayerSnapshot[];
  enemies: PlayerSnapshot[];
  recentObjectives: ObjectiveSummary[];
}

export interface TrackedEvent {
  id: string;
  gameTime: string;
  kind: string;
  severity: "info" | "opportunity" | "warn" | "danger" | string;
  summary: string;
  urgentLlm: boolean;
}

export interface MinimapChampionSpot {
  champion: string;
  position: string;
  team: string;
  status: string;
}

export interface VisionInsight {
  id: string;
  kind: "minimap" | "tab" | string;
  gameTime: string;
  timestamp: string;
  champions: MinimapChampionSpot[];
  visibleEnemies: string[];
  missingEnemies: string[];
  waveState: string;
  opportunity: string;
  danger: string;
  objectiveTimers: string;
  summary: string;
  latencyMs: number;
  previewB64?: string | null;
}

export interface StratCall {
  id: string;
  shortId: string;
  importance: number;
  status: "pending" | "completed" | "failed" | string;
  statusReason?: string | null;
  createdGameSecs: number;
  gameTime: string;
  timestamp: string;
  trigger: string;
  priority: "info" | "opportunity" | "warn" | "danger" | string;
  tts: string;
  chat: string;
  buildHint?: string | null;
  isMacro: boolean;
  latencyMs: number;
  conversationId?: string | null;
}

export interface TimelineCheckpoint {
  gameTime: string;
  gameTimeSecs: number;
  level: number;
  kda: string;
  cs: number;
  gold: number;
  hpPct: number;
  items: string[];
}

export interface PhaseAnalysis {
  phase: string;
  rating: string;
  summary: string;
}

export interface PostMatchInsight {
  grade: string;
  headline: string;
  phases: PhaseAnalysis[];
  strengths: string[];
  mistakes: string[];
  goalExecution: string;
  itemizationReview: string;
  nextGamePlan: string[];
}

export interface MatchSummary {
  champion: string;
  inGameName: string;
  gameMode: string;
  kda: string;
  cs: number;
  csPerMin: number;
  finalGold: number;
  killParticipationPct: number;
  duration: string;
  durationSecs: number;
  myItems: ItemSnapshot[];
  allies: PlayerSnapshot[];
  enemies: PlayerSnapshot[];
  objectives: ObjectiveSummary[];
  events: TrackedEvent[];
  goals: StratCall[];
  goalsCompleted: number;
  goalsFailed: number;
  goalsPending: number;
  timeline: TimelineCheckpoint[];
  insightStatus: "generating" | "ready" | "error" | string;
  insightModel: string;
  insightLatencyMs?: number | null;
  insightError?: string | null;
  aiInsight?: PostMatchInsight | null;
  markdown: string;
  generatedAt: string;
}

export interface LolWindowInfo {
  found: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  windowMode: "borderless" | "windowed" | "fullscreen_exclusive" | "unknown" | string;
  isMinimized: boolean;
}

export interface EngineStatus {
  running: boolean;
  phase: "idle" | "waiting" | "in_game" | "ended" | string;
  conversationId?: string | null;
  tabStatus: "idle" | "waiting" | "captured" | string;
  agyBusy: boolean;
  visionBusy: boolean;
  lolWindow?: LolWindowInfo | null;
  overlayVisible: boolean;
  overlayLocked: boolean;
  lastError?: string | null;
}

export interface UiBootstrapState {
  config: AppConfig;
  status: EngineStatus;
  snapshot: MatchSnapshot | null;
  events: TrackedEvent[];
  strats: StratCall[];
  lastMinimap: VisionInsight | null;
  lastTab: VisionInsight | null;
  latestBuildHint?: string | null;
  summary: MatchSummary | null;
}
