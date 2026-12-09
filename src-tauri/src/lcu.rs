use crate::lol_api::is_restricted_game_mode;
use crate::models::{ChampSelectSlot, ChampSelectSnapshot, MatchSnapshot, PlayerSnapshot};
use crate::window_tracker::extract_install_path_from_product_settings;
use base64::Engine as _;
use reqwest::Client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcuCredentials {
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

pub fn parse_lockfile(content: &str) -> Option<LcuCredentials> {
    let trimmed = content.trim();
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    let port = parts[2].trim().parse::<u16>().ok()?;
    let password = parts[3].trim().to_string();
    let protocol = parts[4].trim().to_string();
    if port == 0 || password.is_empty() || protocol.is_empty() {
        return None;
    }
    Some(LcuCredentials {
        port,
        password,
        protocol,
    })
}

pub fn discover_lockfile() -> Option<LcuCredentials> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let product_settings_path =
        r"C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml";
    if let Ok(ps_content) = fs::read_to_string(product_settings_path) {
        if let Some(install_dir) = extract_install_path_from_product_settings(&ps_content) {
            candidates.push(install_dir.join("lockfile"));
        }
    }
    candidates.push(PathBuf::from(r"C:\Riot Games\League of Legends\lockfile"));
    candidates.push(PathBuf::from(r"D:\Riot Games\League of Legends\lockfile"));
    candidates.push(PathBuf::from(r"E:\Riot Games\League of Legends\lockfile"));

    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Some(creds) = parse_lockfile(&text) {
                return Some(creds);
            }
        }
    }
    None
}

fn normalize_lcu_position(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "top" => "TOP".to_string(),
        "jungle" => "JUNGLE".to_string(),
        "middle" | "mid" => "MID".to_string(),
        "bottom" | "bot" => "ADC".to_string(),
        "utility" | "support" | "sup" => "SUP".to_string(),
        other if !other.is_empty() => other.to_uppercase(),
        _ => String::new(),
    }
}

fn lookup_champ(champ_map: &HashMap<i64, String>, cid: i64) -> String {
    if cid <= 0 {
        return String::new();
    }
    champ_map
        .get(&cid)
        .cloned()
        .unwrap_or_else(|| format!("Champ#{cid}"))
}

pub fn normalize_champ_select_json(
    val: &Value,
    champ_map: &HashMap<i64, String>,
) -> Option<ChampSelectSnapshot> {
    let local_cell_id = val.get("localPlayerCellId")?.as_i64()?;
    let timer = val.get("timer");
    let phase_timer = timer
        .and_then(|t| t.get("phase"))
        .and_then(|p| p.as_str())
        .unwrap_or("")
        .to_string();
    let time_left_ms = timer
        .and_then(|t| t.get("adjustedTimeLeftInPhase"))
        .and_then(|m| m.as_u64())
        .unwrap_or(0);
    let time_left_secs = (time_left_ms / 1000) as u32;

    let mut active_cells: HashSet<i64> = HashSet::new();
    let mut my_turn = "none".to_string();
    let mut action_bans_ally: Vec<String> = Vec::new();
    let mut action_bans_enemy: Vec<String> = Vec::new();

    let ally_cells: HashSet<i64> = val
        .get("myTeam")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.get("cellId").and_then(|c| c.as_i64()))
                .collect()
        })
        .unwrap_or_default();

    if let Some(groups) = val.get("actions").and_then(|v| v.as_array()) {
        for group in groups {
            if let Some(actions) = group.as_array() {
                for act in actions {
                    let actor = act.get("actorCellId").and_then(|v| v.as_i64()).unwrap_or(-1);
                    let in_prog = act
                        .get("isInProgress")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let completed = act
                        .get("completed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let act_type = act.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    let cid = act.get("championId").and_then(|v| v.as_i64()).unwrap_or(0);

                    if in_prog {
                        active_cells.insert(actor);
                        if actor == local_cell_id {
                            my_turn = match act_type {
                                "ban" => "ban".to_string(),
                                "pick" => "pick".to_string(),
                                _ => "none".to_string(),
                            };
                        }
                    }

                    if completed && act_type == "ban" && cid > 0 {
                        let name = lookup_champ(champ_map, cid);
                        if ally_cells.contains(&actor) {
                            if !action_bans_ally.contains(&name) {
                                action_bans_ally.push(name);
                            }
                        } else if !action_bans_enemy.contains(&name) {
                            action_bans_enemy.push(name);
                        }
                    }
                }
            }
        }
    }

    let parse_team = |arr_opt: Option<&Vec<Value>>| -> Vec<ChampSelectSlot> {
        let Some(arr) = arr_opt else {
            return Vec::new();
        };
        arr.iter()
            .enumerate()
            .map(|(i, p)| {
                let cell_id = p.get("cellId").and_then(|v| v.as_i64()).unwrap_or(-1);
                let cid = p.get("championId").and_then(|v| v.as_i64()).unwrap_or(0);
                let intent = p
                    .get("championPickIntent")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let pos_raw = p
                    .get("assignedPosition")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                ChampSelectSlot {
                    cell_id,
                    position: normalize_lcu_position(pos_raw),
                    champion: lookup_champ(champ_map, cid),
                    hover: if cid == 0 {
                        lookup_champ(champ_map, intent)
                    } else {
                        String::new()
                    },
                    is_me: cell_id == local_cell_id,
                    pick_order: (i + 1) as u32,
                    is_picking: active_cells.contains(&cell_id),
                }
            })
            .collect()
    };

    let allies = parse_team(val.get("myTeam").and_then(|v| v.as_array()));
    let enemies = parse_team(val.get("theirTeam").and_then(|v| v.as_array()));
    if allies.is_empty() && enemies.is_empty() {
        return None;
    }

    let me_slot = allies.iter().find(|s| s.is_me);
    let my_position = me_slot.map(|s| s.position.clone()).unwrap_or_default();
    let my_champion = me_slot.map(|s| s.champion.clone()).unwrap_or_default();
    let my_hover = me_slot.map(|s| s.hover.clone()).unwrap_or_default();

    let collect_bans = |key: &str, fallback: Vec<String>| -> Vec<String> {
        let arr_bans: Vec<String> = val
            .get("bans")
            .and_then(|b| b.get(key))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.as_i64())
                    .filter(|&id| id > 0)
                    .map(|id| lookup_champ(champ_map, id))
                    .collect()
            })
            .unwrap_or_default();
        if !arr_bans.is_empty() {
            arr_bans
        } else {
            fallback
        }
    };

    let ally_bans = collect_bans("myTeamBans", action_bans_ally);
    let enemy_bans = collect_bans("theirTeamBans", action_bans_enemy);

    let ally_fp: Vec<String> = allies
        .iter()
        .map(|s| format!("{}:{}:{}", s.position, s.champion, s.hover))
        .collect();
    let enemy_fp: Vec<String> = enemies
        .iter()
        .map(|s| format!("{}:{}", s.position, s.champion))
        .collect();
    let state_fingerprint = format!(
        "{}|{}|{}|{}|{}|{}",
        phase_timer,
        my_turn,
        ally_fp.join(","),
        enemy_fp.join(","),
        ally_bans.join(","),
        enemy_bans.join(",")
    );

    Some(ChampSelectSnapshot {
        phase_timer,
        time_left_secs,
        local_cell_id,
        my_position,
        my_champion,
        my_hover,
        my_turn,
        allies,
        enemies,
        ally_bans,
        enemy_bans,
        state_fingerprint,
    })
}

fn entry_ign(p: &Value) -> String {
    p.get("gameName")
        .or_else(|| p.get("summonerName"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Player")
        .to_string()
}

pub fn normalize_loading_session_json(
    session: &Value,
    summoner: Option<&Value>,
    champ_map: &HashMap<i64, String>,
    preferred_ign: &str,
) -> Option<(u64, MatchSnapshot)> {
    let gd = session.get("gameData")?;
    let game_id = gd.get("gameId").and_then(|v| v.as_u64()).unwrap_or(0);
    let game_mode = gd
        .get("queue")
        .and_then(|q| q.get("gameMode"))
        .and_then(|m| m.as_str())
        .or_else(|| {
            session
                .get("map")
                .and_then(|m| m.get("gameMode"))
                .and_then(|g| g.as_str())
        })
        .unwrap_or("CLASSIC")
        .to_string();

    if is_restricted_game_mode(&game_mode) {
        return None;
    }

    let team_one = gd
        .get("teamOne")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let team_two = gd
        .get("teamTwo")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if team_one.is_empty() && team_two.is_empty() {
        return None;
    }

    let my_puuid = summoner
        .and_then(|s| s.get("puuid"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let my_summoner_id = summoner
        .and_then(|s| s.get("summonerId"))
        .and_then(|v| v.as_u64());
    let my_game_name = summoner
        .and_then(|s| s.get("gameName").or_else(|| s.get("displayName")))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let is_local_entry = |p: &Value| -> bool {
        let ign = entry_ign(p);
        if !my_puuid.is_empty()
            && p.get("puuid").and_then(|v| v.as_str()) == Some(my_puuid)
        {
            return true;
        }
        if let Some(sid) = my_summoner_id {
            if p.get("summonerId").and_then(|v| v.as_u64()) == Some(sid) {
                return true;
            }
        }
        if !my_game_name.is_empty() && ign.eq_ignore_ascii_case(my_game_name) {
            return true;
        }
        !preferred_ign.is_empty() && ign.eq_ignore_ascii_case(preferred_ign)
    };

    let me_in_two = team_two.iter().any(is_local_entry);
    let (ally_raw, enemy_raw, ally_team_label, enemy_team_label) = if me_in_two {
        (&team_two, &team_one, "CHAOS", "ORDER")
    } else {
        (&team_one, &team_two, "ORDER", "CHAOS")
    };

    let to_player_snap = |p: &Value, team_lbl: &str, is_ally: bool| -> Option<PlayerSnapshot> {
        let cid = p.get("championId").and_then(|v| v.as_i64()).unwrap_or(0);
        if cid <= 0 {
            return None;
        }
        let champ = lookup_champ(champ_map, cid);
        let ign = entry_ign(p);
        let pos_raw = p
            .get("selectedPosition")
            .or_else(|| p.get("teamPosition"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let is_me = is_ally && is_local_entry(p);
        Some(PlayerSnapshot {
            in_game_name: ign.clone(),
            champion: champ.clone(),
            display_label: format!("{champ} ({ign})"),
            team: team_lbl.to_string(),
            is_ally,
            is_me,
            position: normalize_lcu_position(pos_raw),
            level: 1,
            kills: 0,
            deaths: 0,
            assists: 0,
            cs: 0,
            is_dead: false,
            respawn_secs: 0,
            items: vec![],
        })
    };

    let mut allies: Vec<PlayerSnapshot> = ally_raw
        .iter()
        .filter_map(|p| to_player_snap(p, ally_team_label, true))
        .collect();
    let enemies: Vec<PlayerSnapshot> = enemy_raw
        .iter()
        .filter_map(|p| to_player_snap(p, enemy_team_label, false))
        .collect();

    if allies.len() + enemies.len() < 2 {
        return None;
    }

    let mut me = allies.iter().find(|p| p.is_me).cloned();
    if me.is_none() {
        if let Some(first) = allies.first_mut() {
            first.is_me = true;
            me = Some(first.clone());
        }
    }

    let starting_gold = if game_mode.eq_ignore_ascii_case("ARAM") {
        1400
    } else {
        500
    };

    Some((
        game_id,
        MatchSnapshot {
            in_game: false,
            game_time_secs: 0,
            game_time: "LOADING".to_string(),
            game_mode,
            me,
            current_hp: 600,
            max_hp: 600,
            hp_pct: 100,
            current_gold: starting_gold,
            allies,
            enemies,
            recent_objectives: vec![],
        },
    ))
}

pub struct LcuClient {
    http: Client,
    champ_names: HashMap<i64, String>,
}

impl LcuClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_millis(1200))
            .build()
            .expect("failed to build LCU reqwest client");
        Self {
            http,
            champ_names: HashMap::new(),
        }
    }

    fn auth_header(creds: &LcuCredentials) -> String {
        let token = base64::engine::general_purpose::STANDARD
            .encode(format!("riot:{}", creds.password));
        format!("Basic {token}")
    }

    async fn get_json(&self, creds: &LcuCredentials, path: &str) -> Option<Value> {
        let url = format!("{}://127.0.0.1:{}{}", creds.protocol, creds.port, path);
        let resp = self
            .http
            .get(&url)
            .header("Authorization", Self::auth_header(creds))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<Value>().await.ok()
    }

    pub async fn ensure_champion_map(&mut self, creds: &LcuCredentials) {
        if !self.champ_names.is_empty() {
            return;
        }
        if let Some(Value::Array(items)) = self
            .get_json(creds, "/lol-game-data/assets/v1/champion-summary.json")
            .await
        {
            for item in items {
                let id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(-1);
                if id <= 0 {
                    continue;
                }
                let name = item
                    .get("alias")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| item.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("");
                if !name.is_empty() {
                    self.champ_names.insert(id, name.to_string());
                }
            }
        }
    }

    pub async fn fetch_gameflow_phase(&self, creds: &LcuCredentials) -> Option<String> {
        let val = self
            .get_json(creds, "/lol-gameflow/v1/gameflow-phase")
            .await?;
        val.as_str().map(str::to_string)
    }

    pub async fn fetch_champ_select(&mut self, creds: &LcuCredentials) -> Option<ChampSelectSnapshot> {
        self.ensure_champion_map(creds).await;
        let val = self
            .get_json(creds, "/lol-champ-select/v1/session")
            .await?;
        normalize_champ_select_json(&val, &self.champ_names)
    }

    pub async fn fetch_loading_snapshot(
        &mut self,
        creds: &LcuCredentials,
        preferred_ign: &str,
    ) -> Option<(u64, MatchSnapshot)> {
        self.ensure_champion_map(creds).await;
        let session = self.get_json(creds, "/lol-gameflow/v1/session").await?;
        let summoner = self
            .get_json(creds, "/lol-summoner/v1/current-summoner")
            .await;
        normalize_loading_session_json(&session, summoner.as_ref(), &self.champ_names, preferred_ign)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_champ_map() -> HashMap<i64, String> {
        HashMap::from([
            (86, "Garen".into()),
            (68, "Rumble".into()),
            (64, "LeeSin".into()),
            (103, "Ahri".into()),
            (222, "Jinx".into()),
            (412, "Thresh".into()),
        ])
    }

    #[test]
    fn test_parse_lockfile_valid_and_invalid() {
        let creds = parse_lockfile("LeagueClient:12345:54321:secretPass:https").expect("valid");
        assert_eq!(creds.port, 54321);
        assert_eq!(creds.password, "secretPass");
        assert_eq!(creds.protocol, "https");

        assert!(parse_lockfile("invalid:only:two").is_none());
        assert!(parse_lockfile("LeagueClient:1:0:pw:https").is_none());
    }

    #[test]
    fn test_normalize_champ_select_json() {
        let raw: Value = serde_json::from_str(
            r#"{
              "localPlayerCellId": 1,
              "timer": { "phase": "BAN_PICK", "adjustedTimeLeftInPhase": 22500 },
              "myTeam": [
                { "cellId": 0, "championId": 64, "championPickIntent": 0, "assignedPosition": "jungle" },
                { "cellId": 1, "championId": 0, "championPickIntent": 86, "assignedPosition": "top" }
              ],
              "theirTeam": [
                { "cellId": 5, "championId": 68, "championPickIntent": 0, "assignedPosition": "" }
              ],
              "bans": { "myTeamBans": [103], "theirTeamBans": [222] },
              "actions": [
                [
                  { "actorCellId": 1, "type": "pick", "championId": 0, "isInProgress": true, "completed": false }
                ]
              ]
            }"#,
        )
        .unwrap();

        let cs = normalize_champ_select_json(&raw, &sample_champ_map()).expect("champ select");
        assert_eq!(cs.phase_timer, "BAN_PICK");
        assert_eq!(cs.time_left_secs, 22);
        assert_eq!(cs.my_position, "TOP");
        assert_eq!(cs.my_hover, "Garen");
        assert_eq!(cs.my_turn, "pick");
        assert!(cs.allies[1].is_picking);
        assert_eq!(cs.enemies[0].champion, "Rumble");
        assert_eq!(cs.ally_bans, vec!["Ahri"]);
        assert_eq!(cs.enemy_bans, vec!["Jinx"]);
        assert!(cs.state_fingerprint.contains("Garen"));
    }

    #[test]
    fn test_normalize_loading_session_json() {
        let session: Value = serde_json::from_str(
            r#"{
              "gameData": {
                "gameId": 99887766,
                "queue": { "gameMode": "CLASSIC" },
                "teamOne": [
                  { "championId": 86, "gameName": "NamPE15", "puuid": "p-me", "selectedPosition": "TOP" },
                  { "championId": 64, "gameName": "JunglerBro", "puuid": "p-2", "selectedPosition": "JUNGLE" }
                ],
                "teamTwo": [
                  { "championId": 68, "gameName": "hdhdhdhd", "puuid": "p-3", "selectedPosition": "TOP" },
                  { "championId": 103, "gameName": "MidFoe", "puuid": "p-4", "selectedPosition": "MIDDLE" }
                ]
              }
            }"#,
        )
        .unwrap();
        let summoner: Value =
            serde_json::from_str(r#"{"puuid":"p-me","gameName":"NamPE15"}"#).unwrap();

        let (gid, snap) = normalize_loading_session_json(
            &session,
            Some(&summoner),
            &sample_champ_map(),
            "NamPE15",
        )
        .expect("loading snap");
        assert_eq!(gid, 99887766);
        assert!(!snap.in_game);
        assert_eq!(snap.game_time, "LOADING");
        assert_eq!(snap.current_gold, 500);
        assert_eq!(snap.allies.len(), 2);
        assert_eq!(snap.enemies.len(), 2);
        assert_eq!(snap.me.unwrap().champion, "Garen");
    }
}
