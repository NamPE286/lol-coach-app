use crate::models::{
    AgyModelOption, BuildPathItem, ChampSelectAdvice, ChampSelectSnapshot, ChampSuggestion,
    MatchSnapshot, MatchSummary, MinimapChampionSpot, PostMatchInsight, StratCall, TrackedEvent,
    VisionInsight,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use uuid::Uuid;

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
    pub request_tab: bool,
    #[serde(default)]
    pub player_said: String,
    #[serde(default)]
    pub goal_updates: Vec<GoalStatusUpdate>,
}

fn default_priority() -> String {
    "info".to_string()
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawVisionJson {
    #[serde(default)]
    champions: Vec<MinimapChampionSpot>,
    #[serde(default)]
    visible_enemies: Vec<String>,
    #[serde(default)]
    missing_enemies: Vec<String>,
    #[serde(default)]
    wave_state: String,
    #[serde(default)]
    opportunity: String,
    #[serde(default)]
    danger: String,
    #[serde(default)]
    objective_timers: String,
    #[serde(default)]
    summary: String,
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

/// Stateless vision extraction via fast model (`agy -p ... --output-format json`).
/// Does NOT share long match conversation context.
pub async fn analyze_vision_stateless(
    model: &str,
    kind: &str,
    image_path: &Path,
    preview_b64: Option<String>,
    game_time: &str,
    context_summary: &str,
) -> Result<VisionInsight, String> {
    let started = Instant::now();
    let img_str = image_path.to_string_lossy().to_string();
    let dir_str = image_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy()
        .to_string();

    let prompt = if kind == "minimap" {
        format!(
            "Read the image file `{img_str}` (bottom-right 1/4 of screen showing LoL minimap & HUD). \
Context: {context_summary}. \
Extract ONLY facts NOT in the LoL API and reply strictly with ONE JSON object (no markdown): \
{{\"champions\":[{{\"champion\":\"ChampName\",\"position\":\"River|Top|Mid|Bot|TopJungle|BotJungle|DragonPit|BaronPit|Base|Unknown\",\"team\":\"enemy|ally\",\"status\":\"visible|missing|ganking|low_hp|pushing|recalling\"}}],\"wave_state\":\"short wave/lane push note\",\"opportunity\":\"dive/gank/free tower/objective or none\",\"danger\":\"gank/flank/low HP threat or none\",\"summary\":\"1 short line\"}}. \
Include EVERY enemy champion from Context in `champions` (set `position`:`Unknown`, `status`:`missing` if not visible on the minimap)."
        )
    } else {
        format!(
            "Read the image file `{img_str}` (LoL scoreboard TAB screen). \
Context: {context_summary}. \
Extract scoreboard facts NOT in the API (objective spawn timers, enemy bounties, summoner/ult CDs) and reply strictly with ONE JSON object (no markdown): \
{{\"objective_timers\":\"Dragon/Grubs/Herald/Baron timers\",\"opportunity\":\"bounty/free objective/weak enemy or none\",\"danger\":\"fed threat/missing/summoner advantage or none\",\"summary\":\"1 short line\"}}."
        )
    };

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
        .arg(&dir_str)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(Duration::from_secs(20), cmd.output())
        .await
        .map_err(|_| "Vision agy call timed out (20s)".to_string())?
        .map_err(|e| format!("Failed to run vision agy: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Vision agy exited {}: {}", output.status, stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("Parse vision agy JSON failed: {e}"))?;

    if envelope.get("status").and_then(|s| s.as_str()) != Some("SUCCESS") {
        let err = envelope
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("vision failed");
        return Err(err.to_string());
    }

    let raw_resp = envelope
        .get("response")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();

    let mut parsed = extract_json_object(&raw_resp)
        .and_then(|j| serde_json::from_str::<RawVisionJson>(&j).ok())
        .unwrap_or_else(|| RawVisionJson {
            summary: raw_resp.trim().chars().take(160).collect(),
            ..Default::default()
        });

    if parsed.visible_enemies.is_empty() && !parsed.champions.is_empty() {
        parsed.visible_enemies = parsed
            .champions
            .iter()
            .filter(|c| {
                !c.team.eq_ignore_ascii_case("ally")
                    && !c.position.eq_ignore_ascii_case("Unknown")
                    && !c.status.eq_ignore_ascii_case("missing")
            })
            .map(|c| format!("{} ({})", c.champion, c.position))
            .collect();
    }
    if parsed.missing_enemies.is_empty() && !parsed.champions.is_empty() {
        parsed.missing_enemies = parsed
            .champions
            .iter()
            .filter(|c| {
                !c.team.eq_ignore_ascii_case("ally")
                    && (c.position.eq_ignore_ascii_case("Unknown")
                        || c.status.eq_ignore_ascii_case("missing"))
            })
            .map(|c| c.champion.clone())
            .collect();
    }

    Ok(VisionInsight {
        id: Uuid::new_v4().to_string(),
        kind: kind.to_string(),
        game_time: game_time.to_string(),
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        champions: parsed.champions,
        visible_enemies: parsed.visible_enemies,
        missing_enemies: parsed.missing_enemies,
        wave_state: parsed.wave_state,
        opportunity: parsed.opportunity,
        danger: parsed.danger,
        objective_timers: parsed.objective_timers,
        summary: if parsed.summary.is_empty() {
            raw_resp.trim().chars().take(140).collect()
        } else {
            parsed.summary
        },
        latency_ms: started.elapsed().as_millis() as u64,
        preview_b64,
    })
}

pub fn build_strat_prompt(
    is_first_turn: bool,
    trigger: &str,
    snap: &MatchSnapshot,
    events: &[TrackedEvent],
    minimap: Option<&VisionInsight>,
    tab: Option<&VisionInsight>,
    tab_age_secs: Option<u64>,
    active_goals: &[StratCall],
    current_build_path: &[BuildPathItem],
    recent_actions: Option<&str>,
    latency_note: Option<&str>,
    voice_audio_path: Option<&Path>,
    ui_lang: &str,
    game_lang: &str,
    tts_lang: &str,
) -> String {
    let mut parts = Vec::new();
    if is_first_turn {
        let game_terms_rule = if game_lang.eq_ignore_ascii_case("vi") {
            "1. Always write champion names as `Champ (InGameName)`. Keep ALL in-game League of Legends terms (items, abilities, summoner spells, objectives, shop Recommended tags) in VIETNAMESE matching the Vietnamese LoL client (e.g. Chùy Phản Kích, Giáp Thiên Nhiên, Tốc Biến, Rồng, Khuyên dùng -> Chống SMPT: Giáp Thiên Nhiên)."
        } else {
            "1. Always write champion names as `Champ (InGameName)`. Keep ALL in-game League of Legends terms (items, abilities, summoner spells, objectives, shop Recommended tags) in ENGLISH (e.g. Stridebreaker, Force of Nature, Flash, Dragon, Recommended -> Anti-AP (Magic Resist): Force of Nature)."
        };

        let shop_hint_rule = if game_lang.eq_ignore_ascii_case("vi") {
            "5. SHOP RECOMMENDED DIRECTION (`build_hint`) & FULL BUILD PATH (`build_path`):\n\
   - `build_hint`: Whenever advising a recall/purchase or counter-build, ALWAYS fill `build_hint` with the LoL Shop Khuyên dùng (Recommended) direction + VIETNAMESE item name (e.g. \"Khuyên dùng -> Chống SMPT (Kháng Phép): Giáp Thiên Nhiên\"). Leave `\"\"` if not recalling/buying this tick.\n\
   - `build_path`: A 5-6 COMPLETED/MAJOR item roadmap in purchase order (like LoL Shop Recommended: Core 1, Tier-2 Boots, Core 2, Core 3, Situational 4-5 — NO starter items like Khiên/Kiếm Doran or basic components). Use EXACT Vietnamese LoL client completed item names and short Vietnamese tags (`\"Cốt lõi\"`, `\"Giày\"`, `\"Chống SMPT\"`, `\"Giảm Hồi Máu\"`, `\"Xuyên Giáp\"`, `\"Sống sót\"`), e.g. `[{\"name\":\"Chùy Phản Kích\",\"tag\":\"Cốt lõi\"},{\"name\":\"Giày Thép Gai\",\"tag\":\"Giày\"}]`. ALWAYS output `build_path` on the FIRST turn (`MatchStart`) and whenever fed enemies / game state warrant adapting items; output `\"build_path\":[]` if keeping `CURRENT_BUILD_PATH` unchanged."
        } else {
            "5. SHOP RECOMMENDED DIRECTION (`build_hint`) & FULL BUILD PATH (`build_path`):\n\
   - `build_hint`: Whenever advising a recall/purchase or counter-build, ALWAYS fill `build_hint` with the LoL Shop RECOMMENDED direction + ENGLISH item name (e.g. \"Recommended -> Anti-AP (Magic Resist): Force of Nature\"). Leave `\"\"` if not recalling/buying this tick.\n\
   - `build_path`: A 5-6 COMPLETED/MAJOR item roadmap in purchase order (like LoL Shop Recommended: Core 1, Tier-2 Boots, Core 2, Core 3, Situational 4-5 — NO starter items like Doran's or basic components). Use EXACT English completed item names and short English tags (`\"Core\"`, `\"Boots\"`, `\"Anti-AP\"`, `\"Anti-Heal\"`, `\"Anti-Armor\"`, `\"Survival\"`), e.g. `[{\"name\":\"Stridebreaker\",\"tag\":\"Core\"},{\"name\":\"Plated Steelcaps\",\"tag\":\"Boots\"}]`. ALWAYS output `build_path` on the FIRST turn (`MatchStart`) and whenever fed enemies / game state warrant adapting items; output `\"build_path\":[]` if keeping `CURRENT_BUILD_PATH` unchanged."
        };

        let chat_lang = if ui_lang.eq_ignore_ascii_case("en") {
            "ENGLISH"
        } else {
            "VIETNAMESE"
        };

        let tts_rule = if tts_lang.eq_ignore_ascii_case("vi") {
            format!(
                "6. TTS & CHAT RULES: Keep `tts` to 3-8 natural, punchy VIETNAMESE words for fast action/opportunity (e.g. \"Đẩy lính lấy giáp trụ\", \"Rừng địch ở bot, đánh top ngay\"). \
Put 1-3 ultra-short {chat_lang} lines in `chat`. If the advice is deeper macro/teamfight/itemization for monitor 2, set `is_macro`:true and set `tts` to \"Xem tin nhắn coach\"."
            )
        } else {
            format!(
                "6. TTS & CHAT RULES: Keep `tts` to 2-6 punchy ENGLISH words for fast action/opportunity (e.g. \"Take plate then recall\", \"Jungle bot, fight top\", \"Dive Rumble now\"). \
Put 1-3 ultra-short {chat_lang} lines in `chat`. If the advice is deeper macro/teamfight/itemization for monitor 2, set `is_macro`:true and set `tts` to \"Check coach message\"."
            )
        };

        let goal_reason_lang = if ui_lang.eq_ignore_ascii_case("en") {
            "concise English `reason`"
        } else {
            "concise Vietnamese `reason`"
        };

        parts.push(format!(
            "You are NamPE15's ultra-fast League of Legends live coach for this entire match.\n\
RULES:\n\
{game_terms_rule}\n\
2. NEVER repeat raw announcements LoL already displays/plays (NO \"Dragon spawned\", \"An enemy died\", \"Turret destroyed\", \"You leveled up\", or raw HP/gold readouts). ONLY output the NEXT tactical action/decision the game does NOT tell the player.\n\
3. Actively call out OPPORTUNITIES (dive/kill window, enemy jungler opposite side, free tower/plate, free Dragon/Baron, level 6/11/16 spike) AND dangers.\n\
4. Reply STRICTLY as ONE raw JSON object (no markdown fences): \
{{\"priority\":\"info|opportunity|warn|danger\",\"importance\":4,\"tts\":\"...\",\"chat\":\"...\",\"build_hint\":\"...\",\"build_path\":[{{\"name\":\"...\",\"tag\":\"...\"}}],\"player_said\":\"\",\"is_macro\":false,\"request_tab\":false,\"goal_updates\":[{{\"id\":\"G1\",\"status\":\"completed|failed\",\"reason\":\"...\"}}]}}\n\
{shop_hint_rule}\n\
{tts_rule}\n\
7. TAB REQUEST RULE: The app passively captures TAB whenever the player presses TAB naturally. Set `request_tab`:true ONLY when TAB is NONE/stale (>60s) OR you genuinely lack critical scoreboard info (objective timers, bounties, summoner/ult CDs) needed to make a decision. Do NOT set `request_tab`:true if TAB info is recent (<30s) and sufficient.\n\
8. OBJECTIVE TRACKING (`importance` & `goal_updates`): Every strat call is tracked as a tactical objective with `importance` 1-5 (5=critical, 4=major opportunity, 3=important, 2=standard, 1=minor). Review `ACTIVE_GOALS` against current state/events/minimap and emit `goal_updates` whenever a pending goal has clearly been achieved (\"completed\") or missed/expired/failed (\"failed\") with a {goal_reason_lang}. Leave `\"goal_updates\":[]` if unchanged.\n\
9. ACTION AWARENESS: Check `PLAYER_ACTIONS`. If the player ALREADY pressed Recall (B) or Shop (P) or completed RecallCompleted, NEVER tell them to recall again — instead immediately give `build_hint` + post-base lane/objective priority."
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
                m.display_label,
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
                p.display_label,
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
                p.display_label,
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

    if !events.is_empty() {
        let ev_str = events
            .iter()
            .map(|e| format!("[{}] {}", e.severity, e.summary))
            .collect::<Vec<_>>()
            .join("; ");
        parts.push(format!("NEW_EVENTS: {ev_str}"));
    }

    if let Some(m) = minimap {
        let positions_json = serde_json::to_string(&m.champions).unwrap_or_else(|_| "[]".into());
        parts.push(format!(
            "MINIMAP({}): positions={positions_json} visible=[{}] missing=[{}] wave={} opp={} danger={}",
            m.game_time,
            m.visible_enemies.join(", "),
            m.missing_enemies.join(", "),
            m.wave_state,
            m.opportunity,
            m.danger
        ));
    }

    if let Some(tb) = tab {
        let age_str = tab_age_secs
            .map(|s| format!(", age={s}s"))
            .unwrap_or_default();
        parts.push(format!(
            "TAB({}{}): timers={} summary={}",
            tb.game_time, age_str, tb.objective_timers, tb.summary
        ));
    } else {
        parts.push("TAB: NONE (no scoreboard captured yet)".to_string());
    }

    if let Some(actions) = recent_actions {
        if !actions.is_empty() {
            parts.push(format!("PLAYER_ACTIONS: {actions}"));
        }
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
            "PLAYER_VOICE_MESSAGE (HIGHEST PRIORITY): The player just spoke to you via Push-to-Talk. FIRST call `read_file` on `{wav_str}` to listen to the audio. Put a brief accurate transcript of what the player said in `player_said`. Directly answer their question in `tts` (natural spoken answer, 4-18 words, ALWAYS set `is_macro`:false so TTS speaks your full answer!) and put concise actionable details in `chat`. If they ask about items or changing the build, update `build_hint` and `build_path` accordingly."
        ));
    }

    let is_loading_prep = trigger.contains("LoadingScreenPrep");
    let is_match_start =
        trigger.contains("MatchStart") || is_loading_prep || (is_first_turn && snap.game_time_secs <= 45);
    if is_match_start {
        let starter_hint_example = if game_lang.eq_ignore_ascii_case("vi") {
            "e.g. \"Mua ngay (500g): Khiên Doran + Bình Máu + Mắt Vật Tổ\""
        } else {
            "e.g. \"Buy now (500g): Doran's Shield + Health Potion + Stealth Ward\""
        };
        let phase_note = if is_loading_prep {
            "The match is currently on the LOADING SCREEN. Complete your full 5v5 prep NOW so fountain buy, 6-item build path, and top watch-outs appear the instant the match loads at 00:00."
        } else {
            "The match JUST started! Output IMMEDIATELY so the player buys BEFORE leaving fountain at 00:15."
        };
        parts.push(format!(
            "MATCH_START_BRIEFING (URGENT — FOUNTAIN PREP!):\n\
{phase_note}\n\
Analyze BOTH 5v5 team compositions (ALLIES vs ENEMIES), your lane matchup, and your starting `Gold`.\n\
- `priority`: \"opportunity\" (or \"warn\" if hard-countered), `importance`: 5, `is_macro`: false (so TTS speaks the starter buy directly!).\n\
- `build_hint`: EXACT starter item(s) + trinket to buy right now in fountain ({starter_hint_example}).\n\
- `build_path`: Full 5-6 COMPLETED/MAJOR items in purchase order tailored to the enemy team comp.\n\
- `tts`: Concise 6-15 words naming the EXACT starter item(s) to buy right now + top level-1/lane watch-out.\n\
- `chat`: 3 compact lines: (1) Comp & Matchup, (2) Fountain Starter Buy, (3) Level-1 / Early Watch-outs."
        ));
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
        "You are LoL Coach assistant speaking with the player before/after a match.\n\
FIRST call `read_file` on `{wav_str}` to listen to what the player said.\n\
Respond directly in ONE raw JSON object (no markdown fences):\n\
{{\"priority\":\"info\",\"importance\":3,\"tts\":\"natural spoken {tts_lang_label} answer (4-20 words)\",\"chat\":\"concise helpful {ui_lang_label} answer (use {game_lang_label} LoL item/spell names)\",\"build_hint\":\"\",\"build_path\":[],\"player_said\":\"brief transcript of what user said\",\"is_macro\":false,\"request_tab\":false,\"goal_updates\":[]}}\n\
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

pub fn parse_strat_response_ex(
    raw: &str,
    vietnamese_tts: bool,
    force_speak_tts: bool,
) -> StratLlmPayload {
    let macro_tts = if vietnamese_tts {
        "Xem tin nhắn coach"
    } else {
        "Check coach message"
    };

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

            if !force_speak_tts && p.is_macro && !p.tts.eq_ignore_ascii_case(macro_tts) {
                p.tts = macro_tts.to_string();
            }
            if p.chat.trim().is_empty() {
                p.chat = p.tts.clone();
            }
            return p;
        }
    }

    let clean = raw.trim();
    let short_chat: String = clean.chars().take(220).collect();
    StratLlmPayload {
        priority: "info".to_string(),
        importance: 2,
        tts: macro_tts.to_string(),
        chat: if short_chat.is_empty() {
            "Ổn định — tiếp tục giữ nhịp farm & tầm nhìn.".to_string()
        } else {
            short_chat
        },
        build_hint: String::new(),
        build_path: Vec::new(),
        is_macro: true,
        request_tab: false,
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

pub fn build_post_match_dossier_prompt(
    summary: &MatchSummary,
    vision_notes: &[String],
    ui_lang: &str,
    game_lang: &str,
) -> String {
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
                format!(
                    "- {} | {} Lv{} | KDA {}/{}/{} | {} CS | Items: [{}]",
                    p.display_label,
                    if p.position.is_empty() { "FLEX" } else { &p.position },
                    p.level,
                    p.kills,
                    p.deaths,
                    p.assists,
                    p.cs,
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

    let vision_str = if vision_notes.is_empty() {
        "None recorded.".to_string()
    } else {
        vision_notes
            .iter()
            .rev()
            .take(25)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    };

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

    format!(
        "You are an expert League of Legends Challenger Analyst reviewing {} ({})'s completed match.\n\
REQUIREMENTS:\n\
1. Write ALL analysis in crisp, insightful {prose_lang}.\n\
2. {term_rule}\n\
3. Reference real timestamps, KDA/CS/Gold milestones, team comps, objectives, and tactical goals from the dossier below.\n\
4. Reply STRICTLY as ONE raw JSON object (no markdown fences) with this exact schema:\n\
{schema_block}\n\n\
=== MATCH HEADER ===\n\
Player: {} ({}) | Mode: {} | Duration: {}\n\
Final Stats: KDA {} | {} CS ({:.1}/min) | Kill Participation {}% | Unspent Gold {}g\n\
Final Items: [{}]\n\n\
=== ALLIES ===\n{}\n\n\
=== ENEMIES ===\n{}\n\n\
=== MINUTE TIMELINE ===\n{}\n\n\
=== MAJOR OBJECTIVES ===\n{}\n\n\
=== TRACKED EVENTS CHRONOLOGY ===\n{}\n\n\
=== TACTICAL GOALS EXECUTION ({} completed, {} failed, {} pending) ===\n{}\n\n\
=== VISION / MINIMAP / TAB LOG ===\n{}\n\n\
Respond with ONE JSON object now.",
        summary.champion,
        summary.in_game_name,
        summary.champion,
        summary.in_game_name,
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
        goals_str,
        vision_str
    )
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
    vision_notes: &[String],
    ui_lang: &str,
    game_lang: &str,
) -> Result<(Option<PostMatchInsight>, String, u64), String> {
    let started = Instant::now();
    let prompt = build_post_match_dossier_prompt(summary, vision_notes, ui_lang, game_lang);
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

    format!(
        "You are a Master/Challenger League of Legends Draft & Macro Coach analyzing LIVE Ban/Pick.\n\
PHASE: {} ({}s left) | MY_POSITION: {} | MY_TURN: {} | MY_PICK: {} | MY_HOVER: {}\n\
ALLIES: {allies_line}\n\
ENEMIES: {enemies_line}\n\
ALLY_BANS: [{}] | ENEMY_BANS: [{}]\n\n\
Provide concise, actionable draft advice in {ui_l} (keep champion names standard LoL names / {game_l} terms):\n\
1. `suggested_picks`: Top 3 best champions for MY_POSITION (counter revealed enemies, synergize with allies, avoid banned/picked champs, balance AD/AP/frontline/CC). If I already locked a champ (`MY_PICK` is set), suggest top synergy picks/builds or lane adjustments instead.\n\
2. `suggested_bans`: 2-3 high-priority bans against our comp/lane if still in ban phase, else `[]`.\n\
3. `swap_strategy`: Specific recommendation on **pick-order swap** (e.g. swap pick order with #4/#5 Support or Bot to secure late counter-pick for Top/Mid) OR **lane/champion swap** with a specific ally teammate (e.g. trade lane/champ if hard countered). Say clearly why.\n\
4. `comp_analysis`: 1-2 lines on win condition & team comp balance.\n\
5. `tts`: If `MY_TURN` is \"ban\" or \"pick\" OR there is a crucial swap/counter tip, output 5-14 spoken words in {tts_l}; otherwise `\"\"`.\n\n\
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
) -> Result<ChampSelectAdvice, String> {
    let started = Instant::now();
    let prompt = build_champ_select_prompt(cs, ui_lang, game_lang, tts_lang);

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
        let raw = "Here is the callout:\n```json\n{\"priority\":\"opportunity\",\"tts\":\"Kill Rumble now\",\"chat\":\"Rumble hết chiêu — lao vào ăn mạng!\",\"is_macro\":false,\"request_tab\":false}\n```\nGood luck.";
        let parsed = parse_strat_response(raw, false);
        assert_eq!(parsed.priority, "opportunity");
        assert_eq!(parsed.importance, 4);
        assert_eq!(parsed.tts, "Kill Rumble now");
        assert!(!parsed.is_macro);
        assert!(!parsed.request_tab);
    }

    #[test]
    fn test_macro_and_goal_updates() {
        let raw = r#"{"priority":"warn","importance":5,"tts":"Build Force of Nature next","chat":"Lên Force of Nature chống 3 AP","build_hint":"Recommended -> Anti-AP (Magic Resist): Force of Nature","is_macro":true,"request_tab":false,"goal_updates":[{"id":"G1","status":"COMPLETED","reason":"Đã đẩy xong và lấy 2 giáp trụ"},{"id":"G2","status":"invalid","reason":"ignore"}]}"#;
        let parsed_en = parse_strat_response(raw, false);
        assert!(parsed_en.is_macro);
        assert_eq!(parsed_en.importance, 5);
        assert_eq!(parsed_en.tts, "Check coach message");
        assert_eq!(parsed_en.goal_updates.len(), 1);
        assert_eq!(parsed_en.goal_updates[0].id, "G1");
        assert_eq!(parsed_en.goal_updates[0].status, "completed");
        assert_eq!(
            parsed_en.build_hint,
            "Recommended -> Anti-AP (Magic Resist): Force of Nature"
        );

        let parsed_vi = parse_strat_response(raw, true);
        assert!(parsed_vi.is_macro);
        assert_eq!(parsed_vi.tts, "Xem tin nhắn coach");
    }

    #[test]
    fn test_parse_minimap_champion_positions() {
        let raw = r#"{"champions":[{"champion":"LeeSin","position":"River","team":"enemy","status":"ganking"},{"champion":"Ahri","position":"Unknown","team":"enemy","status":"missing"}],"wave_state":"pushing top","opportunity":"none","danger":"LeeSin in River","summary":"LeeSin near top river"}"#;
        let parsed: RawVisionJson = serde_json::from_str(raw).expect("parse vision json");
        assert_eq!(parsed.champions.len(), 2);
        assert_eq!(parsed.champions[0].champion, "LeeSin");
        assert_eq!(parsed.champions[0].position, "River");
        assert_eq!(parsed.champions[0].team, "enemy");
        assert_eq!(parsed.champions[0].status, "ganking");
        assert_eq!(parsed.champions[1].position, "Unknown");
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
  "strengths": ["Tận dụng tốt lợi thế cấp 6 ăn mạng Rumble (hdhdhdhd)"],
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
        let raw_obj = r#"{"priority":"info","importance":3,"tts":"Đẩy lính","chat":"Đẩy cao lấy áp lực","build_hint":"","build_path":[{"name":"Stridebreaker","tag":"Core"},{"name":"Plated Steelcaps","tag":"Boots"},{"name":"Force of Nature","tag":"Anti-AP"},{"name":"Sterak's Gage","tag":"Survival"},{"name":"Dead Man's Plate","tag":"Mobility"},{"name":"Guardian Angel","tag":"Revive"},{"name":"Extra 7th","tag":"Drop"}],"is_macro":false,"request_tab":false,"goal_updates":[]}"#;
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
    fn test_match_start_prompt_and_force_speak_tts() {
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
            None,
            None,
            None,
            &[],
            &[],
            None,
            None,
            None,
            "vi",
            "vi",
            "vi",
        );
        assert!(prompt.contains("MATCH_START_BRIEFING"));

        let raw = r#"{"priority":"opportunity","importance":5,"tts":"Mua Khiên Doran và Bình Máu, đánh an toàn chờ cấp 6","chat":"Mua Khiên Doran + Bình Máu","build_hint":"Mua ngay: Khiên Doran","is_macro":true}"#;
        let parsed = parse_strat_response_ex(raw, true, true);
        assert_eq!(
            parsed.tts,
            "Mua Khiên Doran và Bình Máu, đánh an toàn chờ cấp 6"
        );
    }

    #[test]
    fn test_parse_champ_select_advice_json() {
        let raw = r#"```json
{"headline":"Ưu tiên đấu sĩ chống Rumble ở Top","suggested_picks":[{"champion":"Garen","role":"Counter","reason":"Mạnh từ cấp 6, hồi phục tốt"}],"suggested_bans":["Vayne"],"swap_strategy":"Đổi thứ tự pick xuống #5 với Sup để né bị counter","comp_analysis":"Đội hình thiếu mở giao tranh","tts":"Khóa Garen hoặc xin đổi xuống cuối nhé"}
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
}
