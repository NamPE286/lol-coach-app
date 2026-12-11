export const TTS_VOICE_OPTIONS = [
  {
    id: "edge_vi_male",
    lang: "vi",
    shortLabel: "Nam Minh (Bắc · Nam)",
    label: "Edge Neural VI — Nam Minh (Giọng Bắc · Nam, ~230ms)",
  },
  {
    id: "edge_vi_female",
    lang: "vi",
    shortLabel: "Hoài My (Nam · Nữ)",
    label: "Edge Neural VI — Hoài My (Giọng Nam · Nữ, ~230ms)",
  },
  {
    id: "edge_multi_emma",
    lang: "vi",
    shortLabel: "Emma (Đa ngôn ngữ · Nữ)",
    label: "Edge Multilingual — Emma (VI + EN · Female)",
  },
  {
    id: "edge_multi_andrew",
    lang: "vi",
    shortLabel: "Andrew (Đa ngôn ngữ · Nam)",
    label: "Edge Multilingual — Andrew (VI + EN · Male)",
  },
  {
    id: "edge_en_brian",
    lang: "en",
    shortLabel: "Brian (US · Male)",
    label: "Edge Neural EN — Brian Multilingual (US · Male)",
  },
  {
    id: "edge_en_ava",
    lang: "en",
    shortLabel: "Ava (US · Female)",
    label: "Edge Neural EN — Ava Multilingual (US · Female)",
  },
  {
    id: "edge_en_andrew",
    lang: "en",
    shortLabel: "Andrew (US · Male)",
    label: "Edge Neural EN — Andrew Multilingual (US · Male)",
  },
  {
    id: "edge_en_emma",
    lang: "en",
    shortLabel: "Emma (US · Female)",
    label: "Edge Neural EN — Emma Multilingual (US · Female)",
  },
  {
    id: "sapi_en",
    lang: "en",
    shortLabel: "SAPI5 (Offline · EN)",
    label: "Windows SAPI5 Offline (English, <50ms)",
  },
] as const;

export interface AgyModelOption {
  id: string;
  label: string;
}

export interface AppConfig {
  playerName: string;
  stratModel: string;
  champSelectModel: string;
  insightModel: string;
  periodicStratSecs: number;
  coachEnabled: boolean;
  ttsEnabled: boolean;
  overlayEnabled: boolean;
  ttsRate: number;
  ttsProvider: string;
  uiLanguage: "vi" | "en" | string;
  gameLanguage: "auto" | "en" | "vi" | string;
  ttsLanguage: "vi" | "en" | string;
  voiceEnabled: boolean;
  voicePttKey: string;
  overlayPeekOnNewQuest: boolean;
}

export interface ChampSelectSlot {
  cellId: number;
  position: string;
  champion: string;
  hover: string;
  isMe: boolean;
  pickOrder: number;
  isPicking: boolean;
}

export interface ChampSelectSnapshot {
  phaseTimer: string;
  timeLeftSecs: number;
  localCellId: number;
  myPosition: string;
  myChampion: string;
  myHover: string;
  myTurn: "ban" | "pick" | "none" | string;
  allies: ChampSelectSlot[];
  enemies: ChampSelectSlot[];
  allyBans: string[];
  enemyBans: string[];
  stateFingerprint: string;
}

export interface ChampSuggestion {
  champion: string;
  role: string;
  reason: string;
}

export interface ChampSelectAdvice {
  timestamp: string;
  headline: string;
  suggestedPicks: ChampSuggestion[];
  suggestedBans: string[];
  swapStrategy: string;
  compAnalysis: string;
  tts: string;
  latencyMs: number;
}

export interface BuildPathItem {
  name: string;
  tag: string;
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
  goldEarned?: number | null;
  damageToChampions?: number | null;
  damageTaken?: number | null;
  visionScore?: number | null;
  wardsPlaced?: number | null;
  turretDamage?: number | null;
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
  playerSaid?: string | null;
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
  id?: string;
  playedAt?: string;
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
  insightStatus: "idle" | "generating" | "ready" | "error" | string;
  insightModel: string;
  insightLatencyMs?: number | null;
  insightError?: string | null;
  aiInsight?: PostMatchInsight | null;
  markdown: string;
  generatedAt: string;
  matchResult?: string | null;
  eogEnriched?: boolean;
}

export interface GameDbStatus {
  version: string;
  championsCount: number;
  itemsCount: number;
  syncedAt?: string | null;
  dbPath: string;
  syncing: boolean;
}

export interface MatchHistoryEntry {
  id: string;
  playedAt: string;
  champion: string;
  inGameName: string;
  gameMode: string;
  matchResult?: string | null;
  kda: string;
  cs: number;
  csPerMin: number;
  duration: string;
  eogEnriched: boolean;
  insightStatus: string;
  insightModel: string;
  insightGrade?: string | null;
  insightHeadline?: string | null;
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
  agyBusy: boolean;
  lolWindow?: LolWindowInfo | null;
  overlayVisible: boolean;
  overlayLocked: boolean;
  detectedGameLanguage: "en" | "vi" | string;
  voiceStatus: "idle" | "recording" | "thinking" | "error" | string;
  lastError?: string | null;
}

export interface UiBootstrapState {
  config: AppConfig;
  status: EngineStatus;
  snapshot: MatchSnapshot | null;
  events: TrackedEvent[];
  strats: StratCall[];
  latestBuildHint?: string | null;
  buildPath: BuildPathItem[];
  champSelect?: ChampSelectSnapshot | null;
  champSelectAdvice?: ChampSelectAdvice | null;
  summary: MatchSummary | null;
  gameDb?: GameDbStatus;
  matchHistory?: MatchHistoryEntry[];
}
