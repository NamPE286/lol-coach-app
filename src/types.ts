export interface AppConfig {
  playerName: string;
  stratModel: string;
  visionModel: string;
  periodicStratSecs: number;
  minimapIntervalSecs: number;
  tabPromptIntervalSecs: number;
  ttsEnabled: boolean;
  visionEnabled: boolean;
  overlayEnabled: boolean;
  ttsRate: number;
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
  items: string[];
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

export interface VisionInsight {
  id: string;
  kind: "minimap" | "tab" | string;
  gameTime: string;
  timestamp: string;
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

export interface MatchSummary {
  champion: string;
  inGameName: string;
  kda: string;
  cs: number;
  duration: string;
  markdown: string;
  generatedAt: string;
}

export interface EngineStatus {
  running: boolean;
  phase: "idle" | "waiting" | "in_game" | "ended" | string;
  conversationId?: string | null;
  tabStatus: "idle" | "waiting" | "captured" | string;
  agyBusy: boolean;
  visionBusy: boolean;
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
