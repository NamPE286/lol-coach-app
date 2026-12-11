use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub player_name: String,
    pub strat_model: String,
    #[serde(default = "default_champ_select_model")]
    pub champ_select_model: String,
    #[serde(default = "default_insight_model")]
    pub insight_model: String,
    pub periodic_strat_secs: u64,
    #[serde(default = "default_coach_enabled")]
    pub coach_enabled: bool,
    pub tts_enabled: bool,
    pub overlay_enabled: bool,
    pub tts_rate: i32,
    #[serde(default = "default_tts_provider")]
    pub tts_provider: String,
    #[serde(default = "default_ui_language")]
    pub ui_language: String, // "vi" | "en"
    #[serde(default = "default_game_language")]
    pub game_language: String, // "auto" | "en" | "vi"
    #[serde(default = "default_tts_language")]
    pub tts_language: String, // "vi" | "en"
    #[serde(default = "default_voice_enabled")]
    pub voice_enabled: bool,
    #[serde(default = "default_voice_ptt_key")]
    pub voice_ptt_key: String,
    #[serde(default = "default_overlay_peek_on_new_quest")]
    pub overlay_peek_on_new_quest: bool,
}

fn default_tts_provider() -> String {
    "edge_vi_male".to_string()
}

fn default_ui_language() -> String {
    "vi".to_string()
}

fn default_game_language() -> String {
    "auto".to_string()
}

fn default_tts_language() -> String {
    "vi".to_string()
}

fn default_voice_enabled() -> bool {
    true
}

fn default_coach_enabled() -> bool {
    true
}

fn default_voice_ptt_key() -> String {
    "mouse3".to_string()
}

fn default_overlay_peek_on_new_quest() -> bool {
    true
}

fn default_voice_status() -> String {
    "idle".to_string()
}

fn default_detected_game_lang() -> String {
    "en".to_string()
}

fn default_champ_select_model() -> String {
    "gemini-4-hydrogen-low".to_string()
}

fn default_insight_model() -> String {
    "gemini-4-neon-xhigh".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            player_name: "NamPE15".to_string(),
            strat_model: "gemini-4-hydrogen-low".to_string(),
            champ_select_model: default_champ_select_model(),
            insight_model: default_insight_model(),
            periodic_strat_secs: 45,
            coach_enabled: default_coach_enabled(),
            tts_enabled: true,
            overlay_enabled: true,
            tts_rate: 2,
            tts_provider: default_tts_provider(),
            ui_language: default_ui_language(),
            game_language: default_game_language(),
            tts_language: default_tts_language(),
            voice_enabled: default_voice_enabled(),
            voice_ptt_key: default_voice_ptt_key(),
            overlay_peek_on_new_quest: default_overlay_peek_on_new_quest(),
        }
    }
}

// ---------- LoL Live Client Data API Raw Schemas ----------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AllGameData {
    #[serde(default)]
    pub active_player: ActivePlayer,
    #[serde(default)]
    pub all_players: Vec<PlayerEntry>,
    #[serde(default)]
    pub events: EventsWrapper,
    #[serde(default)]
    pub game_data: GameData,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlayer {
    #[serde(default)]
    pub riot_id: Option<String>,
    #[serde(default)]
    pub riot_id_game_name: Option<String>,
    #[serde(default)]
    pub summoner_name: Option<String>,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub current_gold: f64,
    #[serde(default)]
    pub champion_stats: ChampionStats,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ChampionStats {
    #[serde(default)]
    pub current_health: f64,
    #[serde(default)]
    pub max_health: f64,
    #[serde(default)]
    pub attack_damage: f64,
    #[serde(default)]
    pub ability_power: f64,
    #[serde(default)]
    pub armor: f64,
    #[serde(default)]
    pub magic_resist: f64,
    #[serde(default)]
    pub move_speed: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEntry {
    #[serde(default)]
    pub champion_name: String,
    #[serde(default)]
    pub riot_id: Option<String>,
    #[serde(default)]
    pub riot_id_game_name: Option<String>,
    #[serde(default)]
    pub summoner_name: Option<String>,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub is_dead: bool,
    #[serde(default)]
    pub respawn_timer: f64,
    #[serde(default)]
    pub scores: PlayerScores,
    #[serde(default)]
    pub items: Vec<PlayerItem>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct PlayerScores {
    #[serde(default)]
    pub kills: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub assists: u32,
    #[serde(default)]
    pub creep_score: u32,
    #[serde(default)]
    pub ward_score: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct PlayerItem {
    #[serde(default, rename = "itemID")]
    pub item_id: u32,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub price: u32,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct GameData {
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub game_time: f64,
    #[serde(default)]
    pub map_name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EventsWrapper {
    #[serde(default, rename = "Events")]
    pub events: Vec<RawGameEvent>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct RawGameEvent {
    #[serde(default, rename = "EventID")]
    pub event_id: u64,
    #[serde(default, rename = "EventName")]
    pub event_name: String,
    #[serde(default, rename = "EventTime")]
    pub event_time: f64,
    #[serde(default, rename = "KillerName")]
    pub killer_name: Option<String>,
    #[serde(default, rename = "VictimName")]
    pub victim_name: Option<String>,
    #[serde(default, rename = "DragonType")]
    pub dragon_type: Option<String>,
    #[serde(default, rename = "TurretKilled")]
    pub turret_killed: Option<String>,
    #[serde(default, rename = "InhibKilled")]
    pub inhib_killed: Option<String>,
}

// ---------- Normalized Frontend / Coach Payloads ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemSnapshot {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub in_game_name: String,
    pub champion: String,
    pub display_label: String,
    pub team: String,
    pub is_ally: bool,
    pub is_me: bool,
    pub position: String,
    pub level: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub cs: u32,
    pub is_dead: bool,
    pub respawn_secs: u32,
    pub items: Vec<ItemSnapshot>,
    #[serde(default)]
    pub gold_earned: Option<u32>,
    #[serde(default)]
    pub damage_to_champions: Option<u32>,
    #[serde(default)]
    pub damage_taken: Option<u32>,
    #[serde(default)]
    pub vision_score: Option<u32>,
    #[serde(default)]
    pub wards_placed: Option<u32>,
    #[serde(default)]
    pub turret_damage: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveSummary {
    pub event_id: u64,
    pub game_time: String,
    pub event_name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchSnapshot {
    pub in_game: bool,
    pub game_time_secs: u64,
    pub game_time: String,
    pub game_mode: String,
    pub me: Option<PlayerSnapshot>,
    pub current_hp: u32,
    pub max_hp: u32,
    pub hp_pct: u32,
    pub current_gold: u32,
    pub allies: Vec<PlayerSnapshot>,
    pub enemies: Vec<PlayerSnapshot>,
    pub recent_objectives: Vec<ObjectiveSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedEvent {
    pub id: String,
    pub game_time: String,
    pub kind: String,
    pub severity: String, // "info" | "opportunity" | "warn" | "danger"
    pub summary: String,
    pub urgent_llm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StratCall {
    pub id: String,
    pub short_id: String,
    pub importance: u8,
    pub status: String, // "pending" | "completed" | "failed"
    pub status_reason: Option<String>,
    pub created_game_secs: u64,
    pub game_time: String,
    pub timestamp: String,
    pub trigger: String,
    pub priority: String, // "info" | "opportunity" | "warn" | "danger"
    pub tts: String,
    pub chat: String,
    pub build_hint: Option<String>,
    pub is_macro: bool,
    pub latency_ms: u64,
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub player_said: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimelineCheckpoint {
    pub game_time: String,
    pub game_time_secs: u64,
    pub level: u32,
    pub kda: String,
    pub cs: u32,
    pub gold: u32,
    pub hp_pct: u32,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PhaseAnalysis {
    pub phase: String,
    pub rating: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PostMatchInsight {
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub phases: Vec<PhaseAnalysis>,
    #[serde(default)]
    pub strengths: Vec<String>,
    #[serde(default)]
    pub mistakes: Vec<String>,
    #[serde(default, alias = "goal_execution")]
    pub goal_execution: String,
    #[serde(default, alias = "itemization_review")]
    pub itemization_review: String,
    #[serde(default, alias = "next_game_plan")]
    pub next_game_plan: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MatchSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub played_at: String,
    pub champion: String,
    pub in_game_name: String,
    pub game_mode: String,
    pub kda: String,
    pub cs: u32,
    pub cs_per_min: f64,
    pub final_gold: u32,
    pub kill_participation_pct: u32,
    pub duration: String,
    pub duration_secs: u64,
    pub my_items: Vec<ItemSnapshot>,
    pub allies: Vec<PlayerSnapshot>,
    pub enemies: Vec<PlayerSnapshot>,
    pub objectives: Vec<ObjectiveSummary>,
    pub events: Vec<TrackedEvent>,
    pub goals: Vec<StratCall>,
    pub goals_completed: usize,
    pub goals_failed: usize,
    pub goals_pending: usize,
    pub timeline: Vec<TimelineCheckpoint>,
    pub insight_status: String, // "idle" | "generating" | "ready" | "error"
    pub insight_model: String,
    pub insight_latency_ms: Option<u64>,
    pub insight_error: Option<String>,
    pub ai_insight: Option<PostMatchInsight>,
    pub markdown: String,
    pub generated_at: String,
    #[serde(default)]
    pub match_result: Option<String>, // "WIN" | "LOSS"
    #[serde(default)]
    pub eog_enriched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LolWindowInfo {
    pub found: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub window_mode: String, // "borderless" | "windowed" | "fullscreen_exclusive" | "unknown"
    pub is_minimized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub running: bool,
    pub phase: String, // "idle" | "waiting" | "in_game" | "ended"
    pub conversation_id: Option<String>,
    pub agy_busy: bool,
    pub lol_window: Option<LolWindowInfo>,
    pub overlay_visible: bool,
    pub overlay_locked: bool,
    #[serde(default = "default_detected_game_lang")]
    pub detected_game_language: String,
    #[serde(default = "default_voice_status")]
    pub voice_status: String, // "idle" | "recording" | "thinking" | "error"
    pub last_error: Option<String>,
}

impl Default for EngineStatus {
    fn default() -> Self {
        Self {
            running: false,
            phase: "idle".to_string(),
            conversation_id: None,
            agy_busy: false,
            lol_window: None,
            overlay_visible: false,
            overlay_locked: true,
            detected_game_language: default_detected_game_lang(),
            voice_status: default_voice_status(),
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgyModelOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuildPathItem {
    pub name: String,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSlot {
    pub cell_id: i64,
    pub position: String,
    pub champion: String,
    pub hover: String,
    pub is_me: bool,
    pub pick_order: u32,
    pub is_picking: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSnapshot {
    pub phase_timer: String,
    pub time_left_secs: u32,
    pub local_cell_id: i64,
    pub my_position: String,
    pub my_champion: String,
    pub my_hover: String,
    pub my_turn: String, // "ban" | "pick" | "none"
    pub allies: Vec<ChampSelectSlot>,
    pub enemies: Vec<ChampSelectSlot>,
    pub ally_bans: Vec<String>,
    pub enemy_bans: Vec<String>,
    pub state_fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChampSuggestion {
    #[serde(default)]
    pub champion: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectAdvice {
    pub timestamp: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub suggested_picks: Vec<ChampSuggestion>,
    #[serde(default)]
    pub suggested_bans: Vec<String>,
    #[serde(default)]
    pub swap_strategy: String,
    #[serde(default)]
    pub comp_analysis: String,
    #[serde(default)]
    pub tts: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiBootstrapState {
    pub config: AppConfig,
    pub status: EngineStatus,
    pub snapshot: Option<MatchSnapshot>,
    pub events: Vec<TrackedEvent>,
    pub strats: Vec<StratCall>,
    pub latest_build_hint: Option<String>,
    #[serde(default)]
    pub build_path: Vec<BuildPathItem>,
    #[serde(default)]
    pub champ_select: Option<ChampSelectSnapshot>,
    #[serde(default)]
    pub champ_select_advice: Option<ChampSelectAdvice>,
    pub summary: Option<MatchSummary>,
    #[serde(default)]
    pub game_db: GameDbStatus,
    #[serde(default)]
    pub match_history: Vec<MatchHistoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameDbStatus {
    pub version: String,
    pub champions_count: usize,
    pub items_count: usize,
    pub synced_at: Option<String>,
    pub db_path: String,
    pub syncing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchHistoryEntry {
    pub id: String,
    pub played_at: String,
    pub champion: String,
    pub in_game_name: String,
    pub game_mode: String,
    pub match_result: Option<String>,
    pub kda: String,
    pub cs: u32,
    pub cs_per_min: f64,
    pub duration: String,
    pub eog_enriched: bool,
    pub insight_status: String,
    pub insight_model: String,
    pub insight_grade: Option<String>,
    pub insight_headline: Option<String>,
}
