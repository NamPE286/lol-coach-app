use crate::models::{
    AgyModelOption, BuildPathItem, ChampSelectAdvice, ChampSelectSnapshot, ChampSuggestion,
    MatchSnapshot, MatchSummary, PostMatchInsight, StratCall, TrackedEvent,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn effort_for_model(model: &str) -> &'static str {
    let lower = model.trim().to_lowercase();
    if lower.ends_with("-xhigh") {
        "xhigh"
    } else if lower.ends_with("-high") {
        "high"
    } else if lower.ends_with("-medium") {
        "medium"
    } else {
        "low"
    }
}

pub fn default_agy_models() -> Vec<AgyModelOption> {
    [
        ("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)"),
        ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
        ("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)"),
        ("gemini-4-hydrogen-xhigh", "Gemini 4 Hydrogen (XHigh)"),
        ("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-4-carbon-medium", "Gemini 4 Carbon (Medium)"),
        ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        ("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
        ("gemini-4-neon-medium", "Gemini 4 Neon (Medium)"),
        ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
        ("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
        ("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
        ("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
        ("gemini-pro-orchestrator-argon", "Orchestrator (Argon)"),
        ("claude-sonnet-5-5-low", "Claude Sonnet 5.5 (Low)"),
        ("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)"),
        ("claude-sonnet-5-5-high", "Claude Sonnet 5.5 (High)"),
        ("claude-opus-5-5-low", "Claude Opus 5.5 (Low)"),
        ("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)"),
        ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
    ]
    .into_iter()
    .map(|(id, label)| AgyModelOption {
        id: id.to_string(),
        label: label.to_string(),
    })
    .collect()
}

pub fn parse_agy_models_output(raw: &str) -> Vec<AgyModelOption> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((id_part, label_part)) = trimmed.split_once('\t') {
            let id = id_part.trim().to_string();
            let label = label_part.trim().to_string();
            if id.is_empty() || id.contains(' ') {
                continue;
            }
            if seen.insert(id.clone()) {
                out.push(AgyModelOption {
                    label: if label.is_empty() { id.clone() } else { label },
                    id,
                });
            }
        }
    }
    out
}

pub async fn fetch_agy_models() -> Result<Vec<AgyModelOption>, String> {
    let mut cmd = Command::new("agy");
    cmd.arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(Duration::from_secs(12), cmd.output())
        .await
        .map_err(|_| "agy models timed out (12s)".to_string())?
        .map_err(|e| format!("Failed to run agy models: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("agy models exited {}: {}", output.status, stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed = parse_agy_models_output(&stdout);
    if parsed.is_empty() {
        return Err("No models returned from agy models".to_string());
    }
    Ok(parsed)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GoalStatusUpdate {
    pub id: String,
    pub status: String, // "completed" | "failed"
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RawBuildPathEntry {
    Obj(BuildPathItem),
    NameOnly(String),
}

fn deserialize_build_path<'de, D>(deserializer: D) -> Result<Vec<BuildPathItem>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<Vec<RawBuildPathEntry>>::deserialize(deserializer)?.unwrap_or_default();
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for entry in raw {
        let (name, tag) = match entry {
            RawBuildPathEntry::Obj(b) => (b.name.trim().to_string(), b.tag.trim().to_string()),
            RawBuildPathEntry::NameOnly(s) => (s.trim().to_string(), String::new()),
        };
        if name.is_empty() {
            continue;
        }
        let key = name.to_lowercase();
        if !seen.insert(key) {
            continue;
        }
        out.push(BuildPathItem { name, tag });
        if out.len() >= 6 {
            break;
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Deserialize)]
pub struct StratLlmPayload {
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default)]
    pub importance: u8,
    #[serde(default)]
    pub tts: String,
    #[serde(default)]
    pub chat: String,
    #[serde(default)]
    pub build_hint: String,
    #[serde(default, deserialize_with = "deserialize_build_path")]
    pub build_path: Vec<BuildPathItem>,
    #[serde(default)]
    pub is_macro: bool,
    #[serde(default)]
    pub player_said: String,
    #[serde(default)]
    pub goal_updates: Vec<GoalStatusUpdate>,
}

fn default_priority() -> String {
    "info".to_string()
}

pub fn sanitize_prompt_name(raw: &str) -> String {
    raw.chars()
        .filter(|&c| {
            !c.is_control()
                && !matches!(c, '`' | '"' | '\'' | '{' | '}' | '[' | ']')
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(32)
        .collect()
}

fn safe_player_label(p: &crate::models::PlayerSnapshot) -> String {
    let champ = sanitize_prompt_name(&p.champion);
    let ign = sanitize_prompt_name(&p.in_game_name);
    if ign.is_empty() {
        sanitize_prompt_name(&p.display_label)
    } else if champ.is_empty() {
        ign
    } else {
        format!("{champ} ({ign})")
    }
}

#[derive(Debug, Clone, Serialize)]
struct StreamUserMsg<'a> {
    event: &'a str,
    message: StreamMsgBody<'a>,
}

#[derive(Debug, Clone, Serialize)]
struct StreamMsgBody<'a> {
    content: &'a str,
}

/// Persistent single-conversation Antigravity CLI process per LoL match.
/// Reuses the warmed-up process via `--input-format stream-json --output-format stream-json`.
pub struct MatchConversation {
    model: String,
    conversation_id: Option<String>,
    child: Child,
    stdin: ChildStdin,
    stdout_lines: tokio::io::Lines<BufReader<ChildStdout>>,
}

#[derive(Debug, Clone)]
pub struct AgyTurnOutput {
    pub conversation_id: Option<String>,
    pub response: String,
    pub latency_ms: u64,
}

impl MatchConversation {
    pub async fn spawn(model: &str, resume_id: Option<&str>) -> Result<Self, String> {
        let mut cmd = Command::new("agy");
        cmd.arg("--input-format")
            .arg("stream-json")
            .arg("--output-format")
            .arg("stream-json")
            .arg("--model")
            .arg(model)
            .arg("--effort")
            .arg(effort_for_model(model))
            .arg("--disable-slash-commands")
            .arg("--dangerously-skip-permissions")
            .arg("--add-dir")
            .arg(crate::voice::voice_temp_dir());

        if let Some(cid) = resume_id {
            cmd.arg("--conversation").arg(cid);
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn agy headless session: {e}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open agy stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open agy stdout".to_string())?;

        let mut lines = BufReader::new(stdout).lines();
        let mut init_cid = resume_id.map(str::to_string);

        // Read the initial `init` event (non-blocking with short timeout; if delayed, send_turn catches it)
        if let Ok(Ok(Some(first_line))) =
            tokio::time::timeout(Duration::from_secs(5), lines.next_line()).await
        {
            if let Ok(v) = serde_json::from_str::<Value>(&first_line) {
                if v.get("event").and_then(|e| e.as_str()) == Some("init") {
                    if let Some(cid) = v.get("conversation_id").and_then(|c| c.as_str()) {
                        init_cid = Some(cid.to_string());
                    }
                }
            }
        }

        Ok(Self {
            model: model.to_string(),
            conversation_id: init_cid,
            child,
            stdin,
            stdout_lines: lines,
        })
    }

    pub fn conversation_id(&self) -> Option<String> {
        self.conversation_id.clone()
    }

    pub async fn send_turn(&mut self, prompt: &str) -> Result<AgyTurnOutput, String> {
        let started = Instant::now();
        let payload = StreamUserMsg {
            event: "user",
            message: StreamMsgBody { content: prompt },
        };
        let mut line = serde_json::to_string(&payload)
            .map_err(|e| format!("Serialize stream-json prompt failed: {e}"))?;
        line.push('\n');

        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("Write to agy stdin failed: {e}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| format!("Flush agy stdin failed: {e}"))?;

        let read_fut = async {
            while let Some(raw_line) = self
                .stdout_lines
                .next_line()
                .await
                .map_err(|e| format!("Read agy stdout failed: {e}"))?
            {
                let trimmed = raw_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                match v.get("event").and_then(|e| e.as_str()) {
                    Some("init") => {
                        if let Some(cid) = v.get("conversation_id").and_then(|c| c.as_str()) {
                            self.conversation_id = Some(cid.to_string());
                        }
                    }
                    Some("result") => {
                        let res = v.get("result").unwrap_or(&Value::Null);
                        if let Some(cid) = res.get("conversation_id").and_then(|c| c.as_str()) {
                            if !cid.is_empty() {
                                self.conversation_id = Some(cid.to_string());
                            }
                        }
                        let status = res.get("status").and_then(|s| s.as_str()).unwrap_or("");
                        if status != "SUCCESS" {
                            let err = res
                                .get("error")
                                .and_then(|e| e.as_str())
                                .unwrap_or("agy turn failed");
                            return Err(err.to_string());
                        }
                        let response = res
                            .get("response")
                            .and_then(|r| r.as_str())
                            .unwrap_or("")
                            .to_string();
                        return Ok(AgyTurnOutput {
                            conversation_id: self.conversation_id.clone(),
                            response,
                            latency_ms: started.elapsed().as_millis() as u64,
                        });
                    }
                    _ => {}
                }
            }
            Err("agy stdout closed unexpectedly".to_string())
        };

        tokio::time::timeout(Duration::from_secs(30), read_fut)
            .await
            .map_err(|_| "agy turn timed out (30s)".to_string())?
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub async fn close(mut self) {
        drop(self.stdin);
        let _ = self.child.kill().await;
    }
}

pub fn format_live_objectives_context(snap: &MatchSnapshot) -> String {
    if snap.game_mode.eq_ignore_ascii_case("ARAM") {
        return String::new();
    }
    let parse_secs = |mmss: &str| -> u64 {
        let mut p = mmss.split(':');
        let m = p.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let s = p.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        m * 60 + s
    };

    let mut dragon_kills = 0u32;
    let mut last_dragon_secs: Option<u64> = None;
    let mut last_baron_secs: Option<u64> = None;
    let mut grubs_taken = false;
    let mut herald_taken = false;
    let mut atakhan_taken = false;
    let mut recent_list = Vec::new();

    for o in &snap.recent_objectives {
        let os = parse_secs(&o.game_time);
        match o.event_name.as_str() {
            "DragonKill" => {
                dragon_kills += 1;
                last_dragon_secs = Some(last_dragon_secs.map_or(os, |p| p.max(os)));
            }
            "BaronKill" => {
                last_baron_secs = Some(last_baron_secs.map_or(os, |p| p.max(os)));
            }
            "HordeKill" => grubs_taken = true,
            "HeraldKill" => herald_taken = true,
            "AtakhanKill" => atakhan_taken = true,
            _ => {}
        }
        recent_list.push(format!("{} {} ({})", o.game_time, o.event_name, o.detail));
    }

    let g = snap.game_time_secs;
    let mut windows = Vec::new();

    if dragon_kills == 0 {
        if g < 300 {
            windows.push(format!("Dragon #1 (~05:00, {}s)", 300u64.saturating_sub(g)));
        } else {
            windows.push("Dragon #1 UP NOW".to_string());
        }
    } else if let Some(kd) = last_dragon_secs {
        let respawn = if dragon_kills >= 4 { 360 } else { 300 };
        let next_t = kd + respawn;
        let label = if dragon_kills >= 4 { "Elder Dragon" } else { "Next Dragon" };
        if g < next_t {
            windows.push(format!(
                "{label} (~{:02}:{:02}, in {}s)",
                next_t / 60,
                next_t % 60,
                next_t - g
            ));
        } else {
            windows.push(format!("{label} UP NOW"));
        }
    }

    if !grubs_taken && g <= 880 {
        if g < 480 {
            windows.push(format!("Voidgrubs/Sâu (~08:00, {}s)", 480u64.saturating_sub(g)));
        } else {
            windows.push("Voidgrubs UP NOW".to_string());
        }
    }
    if g < 840 && g >= 600 {
        windows.push(format!("Plates Fall (14:00, {}s)", 840 - g));
    }
    if !herald_taken && g <= 1180 {
        if g < 900 {
            windows.push(format!("Rift Herald/Sứ Giả (~15:00, {}s)", 900u64.saturating_sub(g)));
        } else {
            windows.push("Rift Herald UP NOW".to_string());
        }
    }
    if !atakhan_taken && g >= 900 && g <= 1480 {
        if g < 1200 {
            windows.push(format!("Atakhan (~20:00, {}s)", 1200u64.saturating_sub(g)));
        } else {
            windows.push("Atakhan UP NOW".to_string());
        }
    }
    if let Some(kb) = last_baron_secs {
        let next_b = kb + 360;
        if g < next_b {
            windows.push(format!(
                "Baron Respawn (~{:02}:{:02}, in {}s)",
                next_b / 60,
                next_b % 60,
                next_b - g
            ));
        } else {
            windows.push("Baron UP NOW".to_string());
        }
    } else if g >= 1200 {
        if g < 1500 {
            windows.push(format!("Baron (~25:00, {}s)", 1500u64.saturating_sub(g)));
        } else {
            windows.push("Baron UP NOW".to_string());
        }
    }

    let taken_summary = if recent_list.is_empty() {
        "None yet".to_string()
    } else {
        recent_list.into_iter().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(", ")
    };

    format!(
        "OBJECTIVES_CONTEXT: DragonsTaken={dragon_kills} | Upcoming/Active=[{}] | Recent=[{taken_summary}]",
        windows.join("; ")
    )
}

pub fn build_strat_prompt(
    is_first_turn: bool,
    trigger: &str,
    snap: &MatchSnapshot,
    events: &[TrackedEvent],
    active_goals: &[StratCall],
    current_build_path: &[BuildPathItem],
    latency_note: Option<&str>,
    voice_audio_path: Option<&Path>,
    ui_lang: &str,
    game_lang: &str,
    tts_lang: &str,
    grounded_db: Option<&str>,
) -> String {
    let mut parts = Vec::new();
    if is_first_turn {
        let game_terms_rule = if game_lang.eq_ignore_ascii_case("vi") {
            "1. Always write champion names as `Champ (InGameName)`. Keep ALL in-game League of Legends terms (items, abilities, summoner spells, objectives, shop Recommended tags) in VIETNAMESE matching the Vietnamese LoL client (e.g. Chùy Phản Kích, Giáp Thiên Nhiên, Tốc Biến, Rồng, Khuyên dùng -> Chống SMPT: Giáp Thiên Nhiên)."
        } else {
            "1. Always write champion names as `Champ (InGameName)`. Keep ALL in-game League of Legends terms (items, abilities, summoner spells, objectives, shop Recommended tags) in ENGLISH (e.g. Stridebreaker, Force of Nature, Flash, Dragon, Recommended -> Anti-AP (Magic Resist): Force of Nature)."
        };

        let shop_hint_rule = if game_lang.eq_ignore_ascii_case("vi") {
            "5. SHOP RECOMMENDED DIRECTION (`build_hint`) & DYNAMIC SITUATIONAL BUILD PATH (`build_path` — INCLUDING SELLING & SWAPPING ITEMS):\n\
   - `build_hint`: Actively adapt to live match threats (enemy carry xanh, đội hình nhiều SMPT/STVL, nhiều hồi máu, nhiều khống chế, hoặc cuối trận đủ 6 món). Fill `build_hint` with the LoL Shop direction + VIETNAMESE item name. You CAN and SHOULD advise SELLING an existing owned item (starter item, sub-optimal Boots, early snowball item, or weak slot) to swap into a better situational item when needed (e.g. \"Bán Giày Cuồng Nộ -> Đổi Giày Thủy Ngân (địch nhiều CC)\" or \"Bán Khiên Doran / Đổi Áo Choàng Bóng Tối -> Giáp Thiên Thần (cuối trận)\"). Leave `\"\"` only if current build needs no adjustment.\n\
   - `build_path`: A 5-6 COMPLETED/MAJOR item situational roadmap in purchase order (Core 1, Tier-2 Boots, Core 2, Core 3, Situational 4-5 — NO starter items). Actively UPDATE `build_path` whenever enemy KDA/items warrant counter-building OR selling/replacing a completed item! Use EXACT Vietnamese LoL client completed item names and short tags (`\"Cốt lõi\"`, `\"Giày\"`, `\"Đổi đồ\"`, `\"Chống SMPT\"`, `\"Giảm Hồi Máu\"`, `\"Xuyên Giáp\"`, `\"Cuối trận\"`). Output `\"build_path\":[]` ONLY if keeping `CURRENT_BUILD_PATH` unchanged."
        } else {
            "5. SHOP RECOMMENDED DIRECTION (`build_hint`) & DYNAMIC SITUATIONAL BUILD PATH (`build_path` — INCLUDING SELLING & SWAPPING ITEMS):\n\
   - `build_hint`: Actively adapt to live match threats (fed AP/AD carry, heavy healing/shields, armor stacking, heavy CC, or full-build late game). Fill `build_hint` with the LoL Shop direction + ENGLISH item name. You CAN and SHOULD advise SELLING an existing owned item (starter item, sub-optimal Tier-2 Boots, early snowball item, or weak slot) to swap into a stronger counter item when needed (e.g. \"Sell Berserker's Greaves -> Swap to Mercury's Treads (heavy CC)\" or \"Sell starter / weak slot -> Guardian Angel (late game)\"). Leave `\"\"` only if current build needs no adjustment.\n\
   - `build_path`: A 5-6 COMPLETED/MAJOR item situational roadmap in purchase order (Core 1, Tier-2 Boots, Core 2, Core 3, Situational 4-5 — NO starter items). Actively UPDATE `build_path` whenever enemy KDA/items warrant counter-building OR selling/replacing a completed item! Use EXACT English completed item names and short tags (`\"Core\"`, `\"Boots\"`, `\"Swap\"`, `\"Anti-AP\"`, `\"Anti-Heal\"`, `\"Armor Pen\"`, `\"Late Swap\"`). Output `\"build_path\":[]` ONLY if keeping `CURRENT_BUILD_PATH` unchanged."
        };

        let chat_lang = if ui_lang.eq_ignore_ascii_case("en") {
            "ENGLISH"
        } else {
            "VIETNAMESE"
        };

        let tts_rule = if tts_lang.eq_ignore_ascii_case("vi") {
            format!(
                "6. TTS & CHAT RULES: ALWAYS write a calm 5-12 word VIETNAMESE spoken summary in `tts` (e.g. \"Cân nhắc đẩy lính tạo ưu tiên rồi kiểm soát mục tiêu\", \"Có thể về tiêu vàng trước khi xoay ra mục tiêu\"). NEVER output placeholder text like \"Xem tin nhắn coach\" or \"Check coach message\". \
Keep `chat` as ONE ultra-short {chat_lang} line (<= 14 words, <= 85 characters) for the compact in-game quest card — crisp, scannable, NO multi-sentence paragraphs."
            )
        } else {
            format!(
                "6. TTS & CHAT RULES: ALWAYS write a calm 5-12 word ENGLISH spoken summary in `tts` (e.g. \"Consider wave priority before resetting or rotating\", \"Options: side-lane pressure or early objective setup\"). NEVER output placeholder text like \"Check coach message\" or \"Xem tin nhắn coach\". \
Keep `chat` as ONE ultra-short {chat_lang} line (<= 14 words, <= 85 characters) for the compact in-game quest card — crisp, scannable, NO multi-sentence paragraphs."
            )
        };

        let goal_reason_lang = if ui_lang.eq_ignore_ascii_case("en") {
            "concise English `reason`"
        } else {
            "concise Vietnamese `reason`"
        };

        parts.push(format!(
            "You are a calm League of Legends MACRO COACH offering high-level strategic hints and decision options — NEVER a micro shotcaller or minimap radar.\n\
RULES:\n\
{game_terms_rule}\n\
2. STRICT MACRO-ONLY & FORBIDDEN ALERTS: Never repeat raw LoL announcements (Dragon spawned, Enemy slain, Turret destroyed, etc.). STRICTLY FORBIDDEN:\n\
   - NO gank alerts, NO enemy jungler location guesses, NO missing-enemy alerts, and NO minimap tracking.\n\
   - NO enemy ultimate or summoner spell cooldown tracking or estimates.\n\
   - NO level or item power-spike alerts.\n\
   - NO direct micro or combat orders (NEVER say \"Dive now\", \"All-in\", \"Fight top\", \"Kill X\", \"Back off now\", or \"Recall right now\").\n\
3. HIGH-LEVEL HINTS & PROACTIVE OBJECTIVE MACRO: Focus on wave/tempo, reset timing, side-lane pressure vs grouping, and **proactively planning 30-60s BEFORE major objectives** (Dragon / Rồng, Voidgrubs / Sâu Hư Không, Rift Herald / Sứ Giả Khe Nứt, Atakhan, Baron, and Turret Plates @14:00). Check `OBJECTIVES_CONTEXT` every turn: guide wave priority on mid/adjacent lanes, resetting 45s early to spend gold, vision setup, or cross-map trade options when behind. Give gentle hints or 2-3 strategic choices — NEVER give direct micro combat orders.\n\
4. Reply STRICTLY as ONE raw JSON object (no markdown fences): \
{{\"priority\":\"info|opportunity|warn|danger\",\"importance\":3,\"tts\":\"...\",\"chat\":\"...\",\"build_hint\":\"...\",\"build_path\":[{{\"name\":\"...\",\"tag\":\"...\"}}],\"player_said\":\"\",\"is_macro\":false,\"goal_updates\":[{{\"id\":\"G1\",\"status\":\"completed|failed\",\"reason\":\"...\"}}]}}\n\
{shop_hint_rule}\n\
{tts_rule}\n\
7. MACRO GOAL TRACKING (`importance` & `goal_updates`): Track high-level macro goals with `importance` 1-5. Aggressively review `ACTIVE_GOALS` against current `TIME` and live state — emit `goal_updates` with a {goal_reason_lang} using `status:\"completed\"` when achieved OR `status:\"failed\"` (e.g. \"Không còn phù hợp\" / \"No longer relevant\") for ANY goal whose timing window has passed or is superseded by new macro priorities. Keep active pending quests clean (max 3). Leave `\"goal_updates\":[]` only if all active goals remain timely.\n\
8. RESET & FOUNTAIN AWARENESS: Check `NEW_EVENTS` (`RecallCompleted`, `ShopPurchased`) and live HP/Gold. If the player already reset or is in fountain, focus on `build_hint` and post-base lane/objective macro priorities instead of suggesting another reset."
        ));
    }

    let fmt_items = |items: &[crate::models::ItemSnapshot]| -> String {
        items
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let me_line = snap
        .me
        .as_ref()
        .map(|m| {
            format!(
                "{} {} Lv{} HP:{}/{}({}%) Gold:{}g KDA:{}/{}/{} CS:{} Dead:{}({}) Items:[{}]",
                safe_player_label(m),
                m.position,
                m.level,
                snap.current_hp,
                snap.max_hp,
                snap.hp_pct,
                snap.current_gold,
                m.kills,
                m.deaths,
                m.assists,
                m.cs,
                m.is_dead,
                m.respawn_secs,
                fmt_items(&m.items)
            )
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let allies_line = snap
        .allies
        .iter()
        .map(|p| {
            format!(
                "{} Lv{} {}/{}/{} {}{}",
                safe_player_label(p),
                p.level,
                p.kills,
                p.deaths,
                p.assists,
                if p.is_dead {
                    format!("[DEAD {}s] ", p.respawn_secs)
                } else {
                    String::new()
                },
                fmt_items(&p.items)
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");

    let enemies_line = snap
        .enemies
        .iter()
        .map(|p| {
            format!(
                "{} Lv{} {}/{}/{} {}{}",
                safe_player_label(p),
                p.level,
                p.kills,
                p.deaths,
                p.assists,
                if p.is_dead {
                    format!("[DEAD {}s] ", p.respawn_secs)
                } else {
                    String::new()
                },
                fmt_items(&p.items)
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");

    parts.push(format!(
        "TRIGGER:{trigger} | TIME:{} | MODE:{}\nME: {me_line}\nALLIES: {allies_line}\nENEMIES: {enemies_line}",
        snap.game_time, snap.game_mode
    ));
    let obj_ctx = format_live_objectives_context(snap);
    if !obj_ctx.is_empty() {
        parts.push(obj_ctx);
    }

    if !events.is_empty() {
        let ev_str = events
            .iter()
            .map(|e| format!("[{}] {}", e.severity, e.summary))
            .collect::<Vec<_>>()
            .join("; ");
        parts.push(format!("NEW_EVENTS: {ev_str}"));
    }

    if let Some(note) = latency_note {
        if !note.is_empty() {
            parts.push(format!("LATENCY_SYNC: {note}"));
        }
    }

    if !current_build_path.is_empty() {
        let bp_str = current_build_path
            .iter()
            .enumerate()
            .map(|(i, b)| {
                if b.tag.is_empty() {
                    format!("{}. {}", i + 1, b.name)
                } else {
                    format!("{}. {} ({})", i + 1, b.name, b.tag)
                }
            })
            .collect::<Vec<_>>()
            .join(" -> ");
        parts.push(format!("CURRENT_BUILD_PATH: {bp_str}"));
    }

    if !active_goals.is_empty() {
        let mut sorted: Vec<&StratCall> = active_goals.iter().collect();
        sorted.sort_by(|a, b| {
            b.importance
                .cmp(&a.importance)
                .then_with(|| b.created_game_secs.cmp(&a.created_game_secs))
        });
        let goals_str = sorted
            .into_iter()
            .take(8)
            .map(|g| format!("[{} (imp {}, {}): {}]", g.short_id, g.importance, g.game_time, g.chat))
            .collect::<Vec<_>>()
            .join(" | ");
        parts.push(format!("ACTIVE_GOALS: {goals_str}"));
    }

    if let Some(wav_path) = voice_audio_path {
        let wav_str = wav_path.to_string_lossy();
        parts.push(format!(
            "PLAYER_VOICE_MESSAGE (HIGHEST PRIORITY): The player just spoke to you via Push-to-Talk. FIRST call `read_file` on `{wav_str}` to listen to the audio. Put a brief accurate transcript of what the player said in `player_said`. Answer their question in calm macro/knowledge coach mode in `tts` (4-18 words, ALWAYS set `is_macro`:false; NEVER make gank/location/cooldown claims or issue micro combat orders — give strategic hints and options) and put concise details in `chat`. If they ask about items or changing the build, update `build_hint` and `build_path` accordingly."
        ));
    }

    let is_loading_prep = trigger.contains("LoadingScreenPrep");
    let is_match_start =
        trigger.contains("MatchStart") || is_loading_prep || (is_first_turn && snap.game_time_secs <= 45);
    if is_match_start {
        let is_jungle = snap
            .me
            .as_ref()
            .map(|m| m.position.eq_ignore_ascii_case("JUNGLE"))
            .unwrap_or(false);
        let starter_hint_example = match (game_lang.eq_ignore_ascii_case("vi"), is_jungle) {
            (true, true) => {
                "e.g. \"Khuyên dùng (500g): Linh Hồn Phong Khuyển (hoặc Hỏa Khuyển / Thổ Khuyển) + Bình Máu + Mắt Vật Tổ\""
            }
            (false, true) => {
                "e.g. \"Recommended (500g): Gustwalker Hatchling (or Scorchclaw Pup / Mosstomper Seedling) + Health Potion + Stealth Ward\""
            }
            (true, false) => {
                "e.g. \"Khuyên dùng (500g): Khiên Doran hoặc Kiếm Doran + Bình Máu + Mắt Vật Tổ\""
            }
            (false, false) => {
                "e.g. \"Recommended (500g): Doran's Shield or Doran's Blade + Health Potion + Stealth Ward\""
            }
        };
        let jungle_partner_rule = if is_jungle {
            "- MANDATORY JUNGLE PARTNER (COMPANION): Choose the best Jungle Pet for the 5v5 matchup — \
Gustwalker Hatchling (`Linh Hồn Phong Khuyển`, tempo/movespeed), Scorchclaw Pup (`Linh Hồn Hỏa Khuyển`, damage/slow), or Mosstomper Seedling (`Linh Hồn Thổ Khuyển`, shield/tenacity). \
Name the chosen Jungle Partner explicitly in `build_hint`, `tts`, and `chat`, plus early clear direction."
        } else {
            "- JUNGLE ROLE CHECK: If the player's champion is playing Jungle (even if role label is empty on loading screen), ALWAYS recommend a Jungle Partner (`Linh Hồn Phong Khuyển` / `Linh Hồn Hỏa Khuyển` / `Linh Hồn Thổ Khuyển` or `Gustwalker Hatchling` / `Scorchclaw Pup` / `Mosstomper Seedling`) + Health Potion + Stealth Ward in `build_hint` and `tts`."
        };
        let phase_note = if is_loading_prep {
            "The match is currently on the LOADING SCREEN. Complete your 5v5 macro prep NOW so fountain starter options, 6-item situational build path, and early macro gameplan are ready at 00:00."
        } else {
            "The match JUST started! Output your 5v5 macro prep so starter options and early gameplan appear before leaving fountain."
        };
        parts.push(format!(
            "MATCH_START_BRIEFING (PRE-GAME MACRO PREP):\n\
{phase_note}\n\
Analyze BOTH 5v5 team compositions (ALLIES vs ENEMIES), your lane/jungle matchup, and starting `Gold`.\n\
- `priority`: \"info\" or \"opportunity\" (\"warn\" if unfavorable matchup), `importance`: 5, `is_macro`: false.\n\
{jungle_partner_rule}\n\
- `build_hint`: Starter item/Jungle Partner options + trinket for fountain ({starter_hint_example}).\n\
- `build_path`: Full 5-6 COMPLETED/MAJOR items situational roadmap tailored to the enemy team comp.\n\
- `tts`: Calm 6-14 words naming starter item/Jungle Partner option(s) + high-level early gameplan (NO level-spike or micro combat alerts).\n\
- `chat`: At most 2 ultra-short lines (<= 100 characters total): (1) Starter/Pet + Matchup, (2) Early wave/clear plan."
        ));
    } else if snap.game_time_secs >= 300 {
        parts.push(
            "SITUATIONAL_BUILD_CHECK: Review ENEMIES KDA/items & ME items/gold. If enemy threats shifted, enemy healing/CC/armor demands adaptation, or selling an existing owned item (boots/early item/6th slot) gives higher value, update `build_hint` and `build_path` now; retire any outdated `ACTIVE_GOALS` via `goal_updates`."
                .to_string(),
        );
    }

    if let Some(db_ctx) = grounded_db {
        if !db_ctx.trim().is_empty() {
            parts.push(format!(
                "=== GROUNDED_GAME_DB (AUTHORITATIVE LIVE PATCH DATA — DO NOT HALLUCINATE) ===\n\
Only cite champion Passive/Q/W/E/R abilities and recommend completed items from this live database:\n\
{db_ctx}"
            ));
        }
    }

    parts.push("Respond with ONE JSON object now.".to_string());
    parts.join("\n")
}

pub async fn answer_voice_out_of_game(
    model: &str,
    wav_path: &Path,
    ui_lang: &str,
    game_lang: &str,
    tts_lang: &str,
) -> Result<(StratLlmPayload, u64), String> {
    let started = Instant::now();
    let wav_str = wav_path.to_string_lossy().to_string();
    let voice_dir = crate::voice::voice_temp_dir();

    let ui_lang_label = if ui_lang.eq_ignore_ascii_case("en") {
        "ENGLISH"
    } else {
        "VIETNAMESE"
    };
    let tts_lang_label = if tts_lang.eq_ignore_ascii_case("en") {
        "ENGLISH"
    } else {
        "VIETNAMESE"
    };
    let game_lang_label = if game_lang.eq_ignore_ascii_case("vi") {
        "VIETNAMESE"
    } else {
        "ENGLISH"
    };

    let prompt = format!(
        "You are Macro Coach assistant speaking with the player before/after a match.\n\
FIRST call `read_file` on `{wav_str}` to listen to what the player said.\n\
Answer calmly with macro insights, matchup concepts, and strategic options.\n\
Respond directly in ONE raw JSON object (no markdown fences):\n\
{{\"priority\":\"info\",\"importance\":3,\"tts\":\"natural spoken {tts_lang_label} answer (4-20 words)\",\"chat\":\"concise helpful {ui_lang_label} answer (use {game_lang_label} LoL item/spell names)\",\"build_hint\":\"\",\"build_path\":[],\"player_said\":\"brief transcript of what user said\",\"is_macro\":false,\"goal_updates\":[]}}\n\
Respond with ONE JSON object now."
    );

    let mut cmd = Command::new("agy");
    cmd.arg("-p")
        .arg(&prompt)
        .arg("--model")
        .arg(model)
        .arg("--effort")
        .arg(effort_for_model(model))
        .arg("--output-format")
        .arg("json")
        .arg("--disable-slash-commands")
        .arg("--dangerously-skip-permissions")
        .arg("--add-dir")
        .arg(&voice_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(Duration::from_secs(25), cmd.output())
        .await
        .map_err(|_| "Voice agy call timed out (25s)".to_string())?
        .map_err(|e| format!("Failed to run voice agy: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Voice agy exited {}: {}", output.status, stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("Parse voice agy JSON failed: {e}"))?;

    if envelope.get("status").and_then(|s| s.as_str()) != Some("SUCCESS") {
        let err = envelope
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("voice query failed");
        return Err(err.to_string());
    }

    let raw_resp = envelope
        .get("response")
        .and_then(|r| r.as_str())
        .unwrap_or("");
    let parsed = parse_strat_response(raw_resp, tts_lang.eq_ignore_ascii_case("vi"));
    Ok((parsed, started.elapsed().as_millis() as u64))
}

fn default_importance_for_priority(priority: &str) -> u8 {
    match priority.to_lowercase().as_str() {
        "danger" => 5,
        "opportunity" => 4,
        "warn" => 3,
        _ => 2,
    }
}

pub fn parse_strat_response(raw: &str, vietnamese_tts: bool) -> StratLlmPayload {
    parse_strat_response_ex(raw, vietnamese_tts, false)
}

fn is_placeholder_tts(tts: &str) -> bool {
    let trimmed = tts.trim();
    trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("Xem tin nhắn coach")
        || trimmed.eq_ignore_ascii_case("Check coach message")
}

pub fn derive_tts_from_chat(chat: &str) -> String {
    let first_line = chat
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .trim_start_matches(|c: char| matches!(c, '-' | '•' | '*' | ' ') || c.is_ascii_digit() || c == '.');
    let sentence = first_line
        .split(['.', ';', '\n'])
        .next()
        .unwrap_or(first_line)
        .trim();
    let candidate = if sentence.is_empty() {
        first_line.trim()
    } else {
        sentence
    };
    if candidate.chars().count() <= 140 {
        return candidate.to_string();
    }
    let mut out = String::new();
    for word in candidate.split_whitespace() {
        let next_len = out.chars().count() + word.chars().count() + usize::from(!out.is_empty());
        if next_len > 140 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        candidate.chars().take(140).collect()
    } else {
        out
    }
}

pub fn parse_strat_response_ex(
    raw: &str,
    _vietnamese_tts: bool,
    _force_speak_tts: bool,
) -> StratLlmPayload {
    if let Some(json_str) = extract_json_object(raw) {
        if let Ok(mut p) = serde_json::from_str::<StratLlmPayload>(&json_str) {
            p.importance = if p.importance == 0 {
                default_importance_for_priority(&p.priority)
            } else {
                p.importance.clamp(1, 5)
            };
            p.goal_updates = p
                .goal_updates
                .into_iter()
                .filter_map(|mut u| {
                    let st = u.status.trim().to_lowercase();
                    if st == "completed" || st == "failed" {
                        u.id = u.id.trim().to_string();
                        u.status = st;
                        u.reason = u.reason.trim().to_string();
                        if u.id.is_empty() {
                            None
                        } else {
                            Some(u)
                        }
                    } else {
                        None
                    }
                })
                .collect();

            if p.chat.trim().is_empty() && !is_placeholder_tts(&p.tts) {
                p.chat = p.tts.clone();
            }
            if is_placeholder_tts(&p.tts) && !p.chat.trim().is_empty() {
                p.tts = derive_tts_from_chat(&p.chat);
            }
            return p;
        }
    }

    let clean = raw.trim();
    let short_chat: String = clean.chars().take(220).collect();
    let chat_val = if short_chat.is_empty() {
        if _vietnamese_tts {
            "Ổn định — tiếp tục giữ nhịp farm & tầm nhìn.".to_string()
        } else {
            "Steady pace — maintain wave control and vision.".to_string()
        }
    } else {
        short_chat
    };
    StratLlmPayload {
        priority: "info".to_string(),
        importance: 2,
        tts: derive_tts_from_chat(&chat_val),
        chat: chat_val,
        build_hint: String::new(),
        build_path: Vec::new(),
        is_macro: true,
        player_said: String::new(),
        goal_updates: Vec::new(),
    }
}

pub fn extract_json_object(raw: &str) -> Option<String> {
    let stripped = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let start = stripped.find('{')?;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (idx, ch) in stripped[start..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => escaped = true,
            '"' => in_str = !in_str,
            '{' if !in_str => depth += 1,
            '}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(stripped[start..=start + idx].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn format_post_match_dossier(summary: &MatchSummary) -> (String, String) {
    let my_items_str = if summary.my_items.is_empty() {
        "None".to_string()
    } else {
        summary
            .my_items
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let fmt_roster = |players: &[crate::models::PlayerSnapshot]| -> String {
        if players.is_empty() {
            return "None".to_string();
        }
        players
            .iter()
            .map(|p| {
                let items = p
                    .items
                    .iter()
                    .map(|i| i.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut extra = Vec::new();
                if let Some(g) = p.gold_earned {
                    extra.push(format!("GoldEarned:{g}"));
                }
                if let Some(d) = p.damage_to_champions {
                    extra.push(format!("DmgToChamps:{d}"));
                }
                if let Some(t) = p.damage_taken {
                    extra.push(format!("DmgTaken:{t}"));
                }
                if let Some(v) = p.vision_score {
                    extra.push(format!("Vision:{v}"));
                }
                if let Some(w) = p.wards_placed {
                    extra.push(format!("Wards:{w}"));
                }
                if let Some(td) = p.turret_damage {
                    extra.push(format!("TurretDmg:{td}"));
                }
                let extra_str = if extra.is_empty() {
                    String::new()
                } else {
                    format!(" | {}", extra.join(" "))
                };
                format!(
                    "- {} | {} Lv{} | KDA {}/{}/{} | {} CS{} | Items: [{}]",
                    safe_player_label(p),
                    if p.position.is_empty() { "FLEX" } else { &p.position },
                    p.level,
                    p.kills,
                    p.deaths,
                    p.assists,
                    p.cs,
                    extra_str,
                    items
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let timeline_str = if summary.timeline.is_empty() {
        "No minute checkpoints recorded.".to_string()
    } else {
        summary
            .timeline
            .iter()
            .map(|t| {
                format!(
                    "- [{}] Lv{} KDA:{} CS:{} Gold:{}g HP:{}% Items:[{}]",
                    t.game_time,
                    t.level,
                    t.kda,
                    t.cs,
                    t.gold,
                    t.hp_pct,
                    t.items.join(", ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let objectives_str = if summary.objectives.is_empty() {
        "None recorded.".to_string()
    } else {
        summary
            .objectives
            .iter()
            .map(|o| format!("- [{}] {}: {}", o.game_time, o.event_name, o.detail))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let events_str = if summary.events.is_empty() {
        "None recorded.".to_string()
    } else {
        summary
            .events
            .iter()
            .rev()
            .take(80)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|e| format!("- [{}][{}][{}] {}", e.game_time, e.severity, e.kind, e.summary))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let goals_str = if summary.goals.is_empty() {
        "No tactical goals recorded.".to_string()
    } else {
        summary
            .goals
            .iter()
            .map(|g| {
                let reason = g.status_reason.as_deref().unwrap_or("-");
                let bh = g.build_hint.as_deref().unwrap_or("-");
                format!(
                    "- [{} | {} | ★{} | {}] {} (BuildHint: {} | Result: {})",
                    g.short_id, g.game_time, g.importance, g.status, g.chat, bh, reason
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let safe_champ = sanitize_prompt_name(&summary.champion);
    let safe_ign = sanitize_prompt_name(&summary.in_game_name);

    let result_label = summary.match_result.as_deref().unwrap_or("UNKNOWN");
    let dossier = format!(
        "=== MATCH HEADER ===\n\
Player: {} ({}) | Result: {} | Mode: {} | Duration: {}\n\
Final Stats: KDA {} | {} CS ({:.1}/min) | Kill Participation {}% | Gold {}g\n\
Final Items: [{}]\n\n\
=== ALLIES ===\n{}\n\n\
=== ENEMIES ===\n{}\n\n\
=== MINUTE TIMELINE ===\n{}\n\n\
=== MAJOR OBJECTIVES ===\n{}\n\n\
=== TRACKED EVENTS CHRONOLOGY ===\n{}\n\n\
=== TACTICAL GOALS EXECUTION ({} completed, {} failed, {} pending) ===\n{}",
        safe_champ,
        safe_ign,
        result_label,
        summary.game_mode,
        summary.duration,
        summary.kda,
        summary.cs,
        summary.cs_per_min,
        summary.kill_participation_pct,
        summary.final_gold,
        my_items_str,
        fmt_roster(&summary.allies),
        fmt_roster(&summary.enemies),
        timeline_str,
        objectives_str,
        events_str,
        summary.goals_completed,
        summary.goals_failed,
        summary.goals_pending,
        goals_str
    );

    (dossier, my_items_str)
}

pub fn build_post_match_dossier_prompt(
    summary: &MatchSummary,
    ui_lang: &str,
    game_lang: &str,
) -> String {
    let (dossier, my_items_str) = format_post_match_dossier(summary);

    let is_en_ui = ui_lang.eq_ignore_ascii_case("en");
    let prose_lang = if is_en_ui { "ENGLISH" } else { "VIETNAMESE" };
    let term_rule = if game_lang.eq_ignore_ascii_case("vi") {
        "Always refer to players as `Champ (InGameName)` and keep LoL item/ability/objective terms in VIETNAMESE matching the Vietnamese LoL client."
    } else {
        "Always refer to players as `Champ (InGameName)` and ALWAYS keep LoL item names in ENGLISH."
    };
    let schema_block = if is_en_ui {
        format!(
            "{{\n\
  \"grade\": \"S|A+|A|B+|B|C|D\",\n\
  \"headline\": \"1 sharp summary sentence about the match\",\n\
  \"phases\": [\n\
    {{\"phase\": \"Early Game (0-14m)\", \"rating\": \"Good|Solid|Needs Work\", \"summary\": \"...\"}},\n\
    {{\"phase\": \"Mid Game (14-25m)\", \"rating\": \"Good|Solid|Needs Work\", \"summary\": \"...\"}},\n\
    {{\"phase\": \"Late Game (25m+)\", \"rating\": \"Good|Solid|Needs Work\", \"summary\": \"...\"}}\n\
  ],\n\
  \"strengths\": [\"3 concrete strengths citing real match events\"],\n\
  \"mistakes\": [\"3 key mistakes or turning points with timestamps\"],\n\
  \"goalExecution\": \"Assessment of coach goal execution ({} completed / {} failed / {} pending)\",\n\
  \"itemizationReview\": \"Assessment of final item build [{}] vs enemy comp\",\n\
  \"nextGamePlan\": [\"2-3 concrete priorities for the next match\"]\n\
}}",
            summary.goals_completed,
            summary.goals_failed,
            summary.goals_pending,
            my_items_str
        )
    } else {
        format!(
            "{{\n\
  \"grade\": \"S|A+|A|B+|B|C|D\",\n\
  \"headline\": \"1 câu tổng kết sắc sảo về trận đấu\",\n\
  \"phases\": [\n\
    {{\"phase\": \"Đầu trận (0-14p)\", \"rating\": \"Tốt|Ổn|Cần cải thiện\", \"summary\": \"...\"}},\n\
    {{\"phase\": \"Giữa trận (14-25p)\", \"rating\": \"Tốt|Ổn|Cần cải thiện\", \"summary\": \"...\"}},\n\
    {{\"phase\": \"Cuối trận (25p+)\", \"rating\": \"Tốt|Ổn|Cần cải thiện\", \"summary\": \"...\"}}\n\
  ],\n\
  \"strengths\": [\"3 điểm làm tốt cụ thể có dẫn chứng\"],\n\
  \"mistakes\": [\"3 sai lầm / bước ngoặt cần sửa kèm mốc thời gian\"],\n\
  \"goalExecution\": \"Đánh giá việc thực hiện mục tiêu coach ({} làm được / {} không đạt / {} chưa xong)\",\n\
  \"itemizationReview\": \"Đánh giá cách lên đồ cuối trận [{}] so với đội hình địch\",\n\
  \"nextGamePlan\": [\"2-3 hành động cụ thể ưu tiên cho trận sau\"]\n\
}}",
            summary.goals_completed,
            summary.goals_failed,
            summary.goals_pending,
            my_items_str
        )
    };

    let safe_champ = sanitize_prompt_name(&summary.champion);
    let safe_ign = sanitize_prompt_name(&summary.in_game_name);

    format!(
        "You are an expert League of Legends Challenger Analyst reviewing {} ({})'s completed match.\n\
REQUIREMENTS:\n\
1. Write ALL analysis in crisp, insightful {prose_lang}.\n\
2. {term_rule}\n\
3. Reference real timestamps, KDA/CS/Gold milestones, team comps, objectives, and tactical goals from the dossier below.\n\
4. Reply STRICTLY as ONE raw JSON object (no markdown fences) with this exact schema:\n\
{schema_block}\n\n\
{dossier}\n\n\
Respond with ONE JSON object now.",
        safe_champ,
        safe_ign,
    )
}

pub fn build_post_match_copy_prompt(
    summary: &MatchSummary,
    ui_lang: &str,
    game_lang: &str,
) -> String {
    let (dossier, _) = format_post_match_dossier(summary);
    let safe_champ = sanitize_prompt_name(&summary.champion);
    let safe_ign = sanitize_prompt_name(&summary.in_game_name);
    let term_rule = if game_lang.eq_ignore_ascii_case("vi") {
        "Keep League of Legends item, champion, ability, and objective names in VIETNAMESE matching the Vietnamese LoL client."
    } else {
        "Keep League of Legends item and objective names in ENGLISH."
    };

    if ui_lang.eq_ignore_ascii_case("en") {
        format!(
            "You are a Challenger League of Legends Analyst reviewing {safe_champ} ({safe_ign})'s completed match.\n\
{term_rule}\n\
Based strictly on the full match dossier below, provide a structured, actionable post-match review in Markdown with these sections:\n\
1. **Overall Grade (S/A+/A/B+/B/C/D) & Headline** (1-2 sentences)\n\
2. **Phase-by-Phase Breakdown** (Early 0-14m, Mid 14-25m, Late 25m+ citing exact timestamps, CS/Gold/KDA milestones)\n\
3. **Top 3 Strengths** (cite real match events)\n\
4. **Top 3 Mistakes / Turning Points** (with timestamps & macro fix)\n\
5. **Goal Execution & Itemization Review** (evaluate build choices vs enemy team comp)\n\
6. **Next-Game Macro Priorities** (2-3 concrete habits to focus on)\n\n\
{dossier}"
        )
    } else {
        format!(
            "Bạn là Chuyên gia Phân tích Liên Minh Huyền Thoại bậc Thách Đấu đang review trận đấu vừa kết thúc của {safe_champ} ({safe_ign}).\n\
{term_rule}\n\
Dựa trên đầy đủ dữ liệu trận đấu dưới đây, hãy viết bài review chi tiết, sắc sảo bằng **Tiếng Việt** theo cấu trúc Markdown gồm:\n\
1. **Chấm điểm (S/A+/A/B+/B/C/D) & Nhận định tổng quan** (1-2 câu trọng tâm)\n\
2. **Diễn biến theo từng giai đoạn** (Đầu trận 0-14p, Giữa trận 14-25p, Cuối trận 25p+, dẫn chứng mốc thời gian, CS/Vàng/KDA thực tế)\n\
3. **3 Điểm làm tốt** (dẫn chứng từ sự kiện trong trận)\n\
4. **3 Sai lầm / Bước ngoặt cần sửa** (kèm mốc thời gian & hướng xử lý macro tốt hơn)\n\
5. **Đánh giá Mục tiêu Coach & Lối lên đồ** (so với đội hình địch)\n\
6. **Kế hoạch ưu tiên cho trận sau** (2-3 việc cụ thể cần tập trung)\n\n\
{dossier}"
        )
    }
}

pub fn format_insight_markdown(ins: &PostMatchInsight) -> String {
    let mut lines = Vec::new();
    lines.push(format!("[{}] {}", ins.grade, ins.headline));
    if !ins.phases.is_empty() {
        lines.push("\nPhân tích theo giai đoạn:".to_string());
        for p in &ins.phases {
            lines.push(format!("- {} [{}]: {}", p.phase, p.rating, p.summary));
        }
    }
    if !ins.strengths.is_empty() {
        lines.push("\nĐiểm làm tốt:".to_string());
        for s in &ins.strengths {
            lines.push(format!("+ {s}"));
        }
    }
    if !ins.mistakes.is_empty() {
        lines.push("\nSai lầm & Bước ngoặt:".to_string());
        for m in &ins.mistakes {
            lines.push(format!("- {m}"));
        }
    }
    if !ins.goal_execution.is_empty() {
        lines.push(format!("\nThực hiện mục tiêu: {}", ins.goal_execution));
    }
    if !ins.itemization_review.is_empty() {
        lines.push(format!("\nĐánh giá lên đồ: {}", ins.itemization_review));
    }
    if !ins.next_game_plan.is_empty() {
        lines.push("\nKế hoạch trận sau:".to_string());
        for (idx, step) in ins.next_game_plan.iter().enumerate() {
            lines.push(format!("{}. {step}", idx + 1));
        }
    }
    lines.join("\n")
}

pub fn parse_post_match_insight(raw: &str) -> (Option<PostMatchInsight>, String) {
    if let Some(json_str) = extract_json_object(raw) {
        if let Ok(mut ins) = serde_json::from_str::<PostMatchInsight>(&json_str) {
            if ins.grade.trim().is_empty() {
                ins.grade = "B".to_string();
            }
            let md = format_insight_markdown(&ins);
            return (Some(ins), md);
        }
    }
    let clean = raw.trim().to_string();
    (None, clean)
}

pub async fn generate_post_match_insight(
    model: &str,
    summary: &MatchSummary,
    ui_lang: &str,
    game_lang: &str,
) -> Result<(Option<PostMatchInsight>, String, u64), String> {
    let started = Instant::now();
    let prompt = build_post_match_dossier_prompt(summary, ui_lang, game_lang);
    let effort = effort_for_model(model);
    let timeout_secs = if effort == "xhigh" || effort == "high" { 150 } else { 90 };

    let mut cmd = Command::new("agy");
    cmd.arg("-p")
        .arg(&prompt)
        .arg("--model")
        .arg(model)
        .arg("--effort")
        .arg(effort)
        .arg("--output-format")
        .arg("json")
        .arg("--disable-slash-commands")
        .arg("--dangerously-skip-permissions")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| format!("Post-match insight agy call timed out ({timeout_secs}s)"))?
        .map_err(|e| format!("Failed to run post-match insight agy: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Post-match insight agy exited {}: {}",
            output.status, stderr
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("Parse post-match agy JSON failed: {e}"))?;

    if envelope.get("status").and_then(|s| s.as_str()) != Some("SUCCESS") {
        let err = envelope
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("post-match insight failed");
        return Err(err.to_string());
    }

    let raw_resp = envelope
        .get("response")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();

    let (insight, md) = parse_post_match_insight(&raw_resp);
    Ok((insight, md, started.elapsed().as_millis() as u64))
}

pub fn build_champ_select_prompt(
    cs: &ChampSelectSnapshot,
    ui_lang: &str,
    game_lang: &str,
    tts_lang: &str,
    grounded_db: Option<&str>,
) -> String {
    let allies_line = cs
        .allies
        .iter()
        .map(|s| {
            let pick = if !s.champion.is_empty() {
                s.champion.clone()
            } else if !s.hover.is_empty() {
                format!("Hover({})", s.hover)
            } else {
                "Empty".to_string()
            };
            format!(
                "#{} {}{} [{}]{}",
                s.pick_order,
                if s.position.is_empty() { "FLEX" } else { &s.position },
                if s.is_me { " (YOU)" } else { "" },
                pick,
                if s.is_picking { " *ACTIVE*" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");

    let enemies_line = cs
        .enemies
        .iter()
        .map(|s| {
            let pick = if !s.champion.is_empty() {
                s.champion.clone()
            } else {
                "Hidden/TBD".to_string()
            };
            format!("#{} [{}]{}", s.pick_order, pick, if s.is_picking { " *ACTIVE*" } else { "" })
        })
        .collect::<Vec<_>>()
        .join(" | ");

    let ui_l = if ui_lang.eq_ignore_ascii_case("en") { "ENGLISH" } else { "VIETNAMESE" };
    let game_l = if game_lang.eq_ignore_ascii_case("vi") { "VIETNAMESE" } else { "ENGLISH" };
    let tts_l = if tts_lang.eq_ignore_ascii_case("en") { "ENGLISH" } else { "VIETNAMESE" };

    let db_section = grounded_db
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("\n\n=== GROUNDED_GAME_DB (LIVE PATCH KITS — DO NOT HALLUCINATE) ===\n{s}"))
        .unwrap_or_default();

    format!(
        "You are a Master/Challenger League of Legends Draft & Macro Coach analyzing LIVE Ban/Pick.\n\
Frame every recommendation as options with clear trade-offs so the player decides freely.\n\
PHASE: {} ({}s left) | MY_POSITION: {} | MY_TURN: {} | MY_PICK: {} | MY_HOVER: {}\n\
ALLIES: {allies_line}\n\
ENEMIES: {enemies_line}\n\
ALLY_BANS: [{}] | ENEMY_BANS: [{}]{db_section}\n\n\
Provide concise draft options & macro trade-offs in {ui_l} (keep champion names standard LoL names / {game_l} terms):\n\
1. `suggested_picks`: Top 3 distinct champion options for MY_POSITION (e.g., Counter / Synergy / Safe blind — explain each pick's trade-off and avoid banned/picked champs). If I already locked a champ (`MY_PICK` is set), suggest synergy options/comp roles or lane plan trade-offs instead.\n\
2. `suggested_bans`: 2-3 candidate bans against our comp/lane with trade-offs if still in ban phase, else `[]`.\n\
3. `swap_strategy`: Optional **pick-order swap** idea (e.g. swap pick order with #4/#5 Support or Bot to secure late counter-pick for Top/Mid) OR **lane/champion swap** option with a specific ally teammate, explaining pros and cons.\n\
4. `comp_analysis`: 1-2 lines on win condition & team comp balance.\n\
5. `tts`: If `MY_TURN` is \"ban\" or \"pick\" OR there is a notable draft option tip, output 5-14 spoken words in {tts_l} framing it gently as an option; otherwise `\"\"`.\n\n\
Reply STRICTLY as ONE raw JSON object (no markdown fences):\n\
{{\"headline\":\"...\",\"suggested_picks\":[{{\"champion\":\"Garen\",\"role\":\"Counter\",\"reason\":\"...\"}}],\"suggested_bans\":[\"...\"],\"swap_strategy\":\"...\",\"comp_analysis\":\"...\",\"tts\":\"...\"}}",
        cs.phase_timer,
        cs.time_left_secs,
        if cs.my_position.is_empty() { "FLEX" } else { &cs.my_position },
        cs.my_turn,
        if cs.my_champion.is_empty() { "None" } else { &cs.my_champion },
        if cs.my_hover.is_empty() { "None" } else { &cs.my_hover },
        cs.ally_bans.join(", "),
        cs.enemy_bans.join(", "),
    )
}

pub fn parse_champ_select_advice(raw: &str, latency_ms: u64) -> ChampSelectAdvice {
    #[derive(Deserialize, Default)]
    struct RawAdvice {
        #[serde(default)]
        headline: String,
        #[serde(default)]
        suggested_picks: Vec<ChampSuggestion>,
        #[serde(default)]
        suggested_bans: Vec<String>,
        #[serde(default)]
        swap_strategy: String,
        #[serde(default)]
        comp_analysis: String,
        #[serde(default)]
        tts: String,
    }

    if let Some(json_str) = extract_json_object(raw) {
        if let Ok(parsed) = serde_json::from_str::<RawAdvice>(&json_str) {
            return ChampSelectAdvice {
                timestamp: Local::now().format("%H:%M:%S").to_string(),
                headline: parsed.headline.trim().to_string(),
                suggested_picks: parsed.suggested_picks.into_iter().take(4).collect(),
                suggested_bans: parsed.suggested_bans.into_iter().take(4).collect(),
                swap_strategy: parsed.swap_strategy.trim().to_string(),
                comp_analysis: parsed.comp_analysis.trim().to_string(),
                tts: parsed.tts.trim().to_string(),
                latency_ms,
            };
        }
    }

    ChampSelectAdvice {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        headline: raw.trim().chars().take(160).collect(),
        suggested_picks: vec![],
        suggested_bans: vec![],
        swap_strategy: String::new(),
        comp_analysis: String::new(),
        tts: String::new(),
        latency_ms,
    }
}

pub async fn analyze_champ_select_stateless(
    model: &str,
    cs: &ChampSelectSnapshot,
    ui_lang: &str,
    game_lang: &str,
    tts_lang: &str,
    grounded_db: Option<&str>,
) -> Result<ChampSelectAdvice, String> {
    let started = Instant::now();
    let prompt = build_champ_select_prompt(cs, ui_lang, game_lang, tts_lang, grounded_db);

    let mut cmd = Command::new("agy");
    cmd.arg("-p")
        .arg(&prompt)
        .arg("--model")
        .arg(model)
        .arg("--effort")
        .arg(effort_for_model(model))
        .arg("--output-format")
        .arg("json")
        .arg("--disable-slash-commands")
        .arg("--dangerously-skip-permissions")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(Duration::from_secs(18), cmd.output())
        .await
        .map_err(|_| "Champ select agy call timed out (18s)".to_string())?
        .map_err(|e| format!("Failed to run champ select agy: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Champ select agy exited {}: {}", output.status, stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("Parse champ select agy JSON failed: {e}"))?;

    if envelope.get("status").and_then(|s| s.as_str()) != Some("SUCCESS") {
        let err = envelope
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("champ select failed");
        return Err(err.to_string());
    }

    let raw_resp = envelope
        .get("response")
        .and_then(|r| r.as_str())
        .unwrap_or("");
    Ok(parse_champ_select_advice(
        raw_resp,
        started.elapsed().as_millis() as u64,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_json_with_fences_and_prose() {
        let raw = "Here is the callout:\n```json\n{\"priority\":\"opportunity\",\"tts\":\"Consider wave priority before rotating\",\"chat\":\"Đẩy lính lấy ưu tiên trước khi kiểm soát mục tiêu\",\"is_macro\":false}\n```\nGood luck.";
        let parsed = parse_strat_response(raw, false);
        assert_eq!(parsed.priority, "opportunity");
        assert_eq!(parsed.importance, 4);
        assert_eq!(parsed.tts, "Consider wave priority before rotating");
        assert!(!parsed.is_macro);
    }

    #[test]
    fn test_macro_and_goal_updates() {
        let raw = r#"{"priority":"warn","importance":5,"tts":"Build Force of Nature next","chat":"Lên Force of Nature chống 3 AP","build_hint":"Recommended -> Anti-AP (Magic Resist): Force of Nature","is_macro":true,"goal_updates":[{"id":"G1","status":"COMPLETED","reason":"Đã đẩy xong và lấy 2 giáp trụ"},{"id":"G2","status":"invalid","reason":"ignore"}]}"#;
        let parsed_en = parse_strat_response(raw, false);
        assert!(parsed_en.is_macro);
        assert_eq!(parsed_en.importance, 5);
        assert_eq!(parsed_en.tts, "Build Force of Nature next");
        assert_eq!(parsed_en.goal_updates.len(), 1);
        assert_eq!(parsed_en.goal_updates[0].id, "G1");
        assert_eq!(parsed_en.goal_updates[0].status, "completed");
        assert_eq!(
            parsed_en.build_hint,
            "Recommended -> Anti-AP (Magic Resist): Force of Nature"
        );

        let parsed_vi = parse_strat_response(raw, true);
        assert!(parsed_vi.is_macro);
        assert_eq!(parsed_vi.tts, "Build Force of Nature next");

        let placeholder_raw = r#"{"priority":"info","importance":3,"tts":"Xem tin nhắn coach","chat":"- Đẩy lính tạo ưu tiên trước khi kiểm soát Rồng. Giữ máu tốt","is_macro":true}"#;
        let parsed_fallback = parse_strat_response(placeholder_raw, true);
        assert_eq!(
            parsed_fallback.tts,
            "Đẩy lính tạo ưu tiên trước khi kiểm soát Rồng"
        );
    }

    #[test]
    fn test_parse_post_match_insight_json() {
        let raw = r#"```json
{
  "grade": "A+",
  "headline": "Garen (NamPE15) snowball mạnh đường trên và kiểm soát mục tiêu tốt.",
  "phases": [
    {"phase": "Đầu trận (0-14p)", "rating": "Tốt", "summary": "Farm 7.8 CS/phút và lấy 2 giáp trụ sớm."}
  ],
  "strengths": ["Kiểm soát thế lính tốt quanh đường trên"],
  "mistakes": ["Phút 18:10 đẩy cao thiếu tầm nhìn khi 3 địch biến mất"],
  "goal_execution": "Hoàn thành 4/5 mục tiêu quan trọng.",
  "itemization_review": "Lên Stridebreaker và Force of Nature rất chuẩn trước đội hình nhiều AP.",
  "next_game_plan": ["Cắm mắt sâu trước khi đẩy lẻ phút 15+"]
}
```"#;
        let (insight_opt, md) = parse_post_match_insight(raw);
        let insight = insight_opt.expect("parsed post-match insight");
        assert_eq!(insight.grade, "A+");
        assert_eq!(insight.phases.len(), 1);
        assert_eq!(insight.strengths.len(), 1);
        assert!(md.contains("[A+]"));
        assert!(md.contains("Stridebreaker"));
    }

    #[test]
    fn test_parse_strat_build_path_objects_and_strings() {
        let raw_obj = r#"{"priority":"info","importance":3,"tts":"Đẩy lính","chat":"Đẩy cao lấy áp lực","build_hint":"","build_path":[{"name":"Stridebreaker","tag":"Core"},{"name":"Plated Steelcaps","tag":"Boots"},{"name":"Force of Nature","tag":"Anti-AP"},{"name":"Sterak's Gage","tag":"Survival"},{"name":"Dead Man's Plate","tag":"Mobility"},{"name":"Guardian Angel","tag":"Revive"},{"name":"Extra 7th","tag":"Drop"}],"is_macro":false,"goal_updates":[]}"#;
        let parsed = parse_strat_response(raw_obj, true);
        assert_eq!(parsed.build_path.len(), 6);
        assert_eq!(parsed.build_path[0].name, "Stridebreaker");
        assert_eq!(parsed.build_path[0].tag, "Core");

        let raw_str = r#"{"priority":"info","tts":"ok","chat":"ok","build_path":["Stridebreaker","stridebreaker","Plated Steelcaps",""]}"#;
        let parsed_str = parse_strat_response(raw_str, false);
        assert_eq!(parsed_str.build_path.len(), 2);
        assert_eq!(parsed_str.build_path[0].name, "Stridebreaker");
        assert_eq!(parsed_str.build_path[1].name, "Plated Steelcaps");
    }

    #[test]
    fn test_sanitize_prompt_name_and_macro_only_rules() {
        let dirty = "  Evil`\"Name{\n}\r[1234567890123456789012345]  ";
        let clean = sanitize_prompt_name(dirty);
        assert!(!clean.contains('\n'));
        assert!(!clean.contains('\r'));
        assert!(!clean.contains('`'));
        assert!(!clean.contains('"'));
        assert!(!clean.contains('{'));
        assert!(!clean.contains('['));
        assert!(clean.chars().count() <= 32);

        let snap = MatchSnapshot {
            in_game: true,
            game_time_secs: 3,
            game_time: "00:03".into(),
            game_mode: "CLASSIC".into(),
            me: None,
            current_hp: 620,
            max_hp: 620,
            hp_pct: 100,
            current_gold: 500,
            allies: vec![],
            enemies: vec![],
            recent_objectives: vec![],
        };
        let prompt = build_strat_prompt(
            true,
            "MatchStart",
            &snap,
            &[],
            &[],
            &[],
            None,
            None,
            "vi",
            "vi",
            "vi",
            None,
        );
        assert!(prompt.contains("MACRO COACH"));
        assert!(prompt.contains("NO gank alerts"));
        assert!(prompt.contains("NO enemy ultimate or summoner spell cooldown"));
        assert!(prompt.contains("NO level or item power-spike alerts"));
        assert!(prompt.contains("MATCH_START_BRIEFING"));

        let raw = r#"{"priority":"opportunity","importance":5,"tts":"Mua Khiên Doran và Bình Máu, giữ thế lính ổn định","chat":"Mua Khiên Doran + Bình Máu","build_hint":"Khuyên dùng: Khiên Doran","is_macro":true}"#;
        let parsed = parse_strat_response_ex(raw, true, true);
        assert_eq!(
            parsed.tts,
            "Mua Khiên Doran và Bình Máu, giữ thế lính ổn định"
        );
    }

    #[test]
    fn test_parse_champ_select_advice_json() {
        let raw = r#"```json
{"headline":"Ưu tiên đấu sĩ chống Rumble ở Top","suggested_picks":[{"champion":"Garen","role":"Counter","reason":"Hồi phục tốt ở đường"}],"suggested_bans":["Vayne"],"swap_strategy":"Đổi thứ tự pick xuống #5 với Sup để né bị counter","comp_analysis":"Đội hình thiếu mở giao tranh","tts":"Khóa Garen hoặc xin đổi xuống cuối nhé"}
```"#;
        let adv = parse_champ_select_advice(raw, 450);
        assert_eq!(adv.suggested_picks.len(), 1);
        assert_eq!(adv.suggested_picks[0].champion, "Garen");
        assert_eq!(adv.suggested_bans, vec!["Vayne"]);
        assert!(adv.swap_strategy.contains("#5"));
        assert!(adv.tts.contains("Garen"));
    }

    #[test]
    fn test_parse_agy_models_and_effort_mapping() {
        let sample = "Fetching available models...\ngemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\ngemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\ngemini-4-neon-xhigh\tDuplicate\nclaude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)\n";
        let list = parse_agy_models_output(sample);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, "gemini-4-neon-xhigh");
        assert_eq!(list[0].label, "Gemini 4 Neon (XHigh)");
        assert_eq!(list[2].id, "claude-sonnet-5-5-high");

        assert_eq!(effort_for_model("gemini-4-neon-xhigh"), "xhigh");
        assert_eq!(effort_for_model("claude-opus-5-5-high"), "high");
        assert_eq!(effort_for_model("gemini-4-carbon-medium"), "medium");
        assert_eq!(effort_for_model("gemini-4-hydrogen-low"), "low");
        assert_eq!(effort_for_model("gemini-pro-orchestrator"), "low");
        assert!(default_agy_models().len() >= 15);
    }

    #[test]
    fn test_jungle_match_start_prompt_recommends_partner() {
        let jg = crate::models::PlayerSnapshot {
            in_game_name: "NamPE15".into(),
            champion: "LeeSin".into(),
            display_label: "LeeSin (NamPE15)".into(),
            team: "ORDER".into(),
            is_ally: true,
            is_me: true,
            position: "JUNGLE".into(),
            level: 1,
            kills: 0,
            deaths: 0,
            assists: 0,
            cs: 0,
            is_dead: false,
            respawn_secs: 0,
            items: vec![],
            ..Default::default()
        };
        let snap = MatchSnapshot {
            in_game: true,
            game_time_secs: 2,
            game_time: "00:02".into(),
            game_mode: "CLASSIC".into(),
            me: Some(jg.clone()),
            current_hp: 645,
            max_hp: 645,
            hp_pct: 100,
            current_gold: 500,
            allies: vec![jg],
            enemies: vec![],
            recent_objectives: vec![],
        };

        let prompt_vi = build_strat_prompt(
            true,
            "MatchStart",
            &snap,
            &[],
            &[],
            &[],
            None,
            None,
            "vi",
            "vi",
            "vi",
            None,
        );
        assert!(prompt_vi.contains("MANDATORY JUNGLE PARTNER"));
        assert!(prompt_vi.contains("Linh Hồn Phong Khuyển"));
        assert!(prompt_vi.contains("Linh Hồn Hỏa Khuyển"));
        assert!(prompt_vi.contains("Linh Hồn Thổ Khuyển"));

        let prompt_en = build_strat_prompt(
            true,
            "MatchStart",
            &snap,
            &[],
            &[],
            &[],
            None,
            None,
            "en",
            "en",
            "en",
            None,
        );
        assert!(prompt_en.contains("Gustwalker Hatchling"));
        assert!(prompt_en.contains("Scorchclaw Pup"));
        assert!(prompt_en.contains("Mosstomper Seedling"));
    }

    #[test]
    fn test_build_post_match_copy_prompt_contains_match_data() {
        let me = crate::models::PlayerSnapshot {
            in_game_name: "NamPE15".into(),
            champion: "Garen".into(),
            display_label: "Garen (NamPE15)".into(),
            team: "ORDER".into(),
            is_ally: true,
            is_me: true,
            position: "TOP".into(),
            level: 16,
            kills: 8,
            deaths: 2,
            assists: 7,
            cs: 210,
            is_dead: false,
            respawn_secs: 0,
            items: vec![crate::models::ItemSnapshot {
                id: 6631,
                name: "Chùy Phản Kích".into(),
            }],
            ..Default::default()
        };
        let summary = MatchSummary {
            champion: "Garen".into(),
            in_game_name: "NamPE15".into(),
            game_mode: "CLASSIC".into(),
            kda: "8/2/7".into(),
            cs: 210,
            cs_per_min: 7.5,
            final_gold: 1450,
            kill_participation_pct: 60,
            duration: "28:00".into(),
            duration_secs: 1680,
            my_items: me.items.clone(),
            allies: vec![me],
            enemies: vec![],
            objectives: vec![crate::models::ObjectiveSummary {
                event_id: 1,
                event_name: "DragonKill".into(),
                game_time: "18:20".into(),
                detail: "Rồng Lửa".into(),
            }],
            events: vec![],
            goals: vec![],
            goals_completed: 3,
            goals_failed: 1,
            goals_pending: 0,
            timeline: vec![],
            insight_status: "idle".into(),
            insight_model: "gemini-4-neon-xhigh".into(),
            insight_latency_ms: None,
            insight_error: None,
            ai_insight: None,
            markdown: String::new(),
            generated_at: "05:00:00".into(),
            match_result: Some("WIN".into()),
            eog_enriched: true,
            ..Default::default()
        };

        let vi_prompt = build_post_match_copy_prompt(&summary, "vi", "vi");
        assert!(vi_prompt.contains("Garen (NamPE15)"));
        assert!(vi_prompt.contains("KDA 8/2/7"));
        assert!(vi_prompt.contains("210 CS (7.5/min)"));
        assert!(vi_prompt.contains("Chùy Phản Kích"));
        assert!(vi_prompt.contains("Rồng Lửa"));
        assert!(vi_prompt.contains("Tiếng Việt"));

        let en_prompt = build_post_match_copy_prompt(&summary, "en", "en");
        assert!(en_prompt.contains("=== MATCH HEADER ==="));
        assert!(en_prompt.contains("Markdown"));
    }

    #[test]
    fn test_situational_item_swap_and_quest_refresh_prompt() {
        let me = crate::models::PlayerSnapshot {
            in_game_name: "NamPE15".into(),
            champion: "Garen".into(),
            display_label: "Garen (NamPE15)".into(),
            team: "ORDER".into(),
            is_ally: true,
            is_me: true,
            position: "TOP".into(),
            level: 14,
            kills: 4,
            deaths: 2,
            assists: 3,
            cs: 180,
            is_dead: false,
            respawn_secs: 0,
            items: vec![],
            ..Default::default()
        };
        let snap = MatchSnapshot {
            in_game: true,
            game_time_secs: 1200,
            game_time: "20:00".into(),
            game_mode: "CLASSIC".into(),
            me: Some(me.clone()),
            current_hp: 2100,
            max_hp: 2100,
            hp_pct: 100,
            current_gold: 1800,
            allies: vec![me],
            enemies: vec![],
            recent_objectives: vec![],
        };

        let first_vi = build_strat_prompt(
            true,
            "QuestRefresh",
            &snap,
            &[],
            &[],
            &[],
            None,
            None,
            "vi",
            "vi",
            "vi",
            Some("CHAMPION_KITS:\n- Garen [Fighter] | P: Bền Bỉ | Q: Đòn Quyết Định"),
        );
        assert!(first_vi.contains("SELLING & SWAPPING ITEMS"));
        assert!(first_vi.contains("Bán Giày Cuồng Nộ -> Đổi Giày Thủy Ngân"));
        assert!(first_vi.contains("No longer relevant"));
        assert!(first_vi.contains("SITUATIONAL_BUILD_CHECK"));
        assert!(first_vi.contains("GROUNDED_GAME_DB"));
        assert!(first_vi.contains("Đòn Quyết Định"));
    }

    #[test]
    fn test_strat_prompt_includes_objectives_context() {
        let snap = MatchSnapshot {
            in_game: true,
            game_time_secs: 600,
            game_time: "10:00".into(),
            game_mode: "CLASSIC".into(),
            me: None,
            current_hp: 1000,
            max_hp: 1000,
            hp_pct: 100,
            current_gold: 1100,
            allies: vec![],
            enemies: vec![],
            recent_objectives: vec![crate::models::ObjectiveSummary {
                event_id: 5,
                game_time: "05:40".into(),
                event_name: "DragonKill".into(),
                detail: "InfernalNamPE15".into(),
            }],
        };
        let prompt = build_strat_prompt(
            true,
            "Periodic45s",
            &snap,
            &[],
            &[],
            &[],
            None,
            None,
            "vi",
            "vi",
            "vi",
            None,
        );
        assert!(prompt.contains("OBJECTIVES_CONTEXT: DragonsTaken=1"));
        assert!(prompt.contains("Next Dragon (~10:40, in 40s)"));
        assert!(prompt.contains("Rift Herald"));
        assert!(prompt.contains("PROACTIVE OBJECTIVE MACRO"));
    }
}
