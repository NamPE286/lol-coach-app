use crate::models::{
    AllGameData, ItemSnapshot, MatchSnapshot, ObjectiveSummary, PlayerEntry, PlayerSnapshot,
};
use reqwest::Client;
use std::time::Duration;

const LIVE_CLIENT_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";

pub fn build_lol_http_client() -> Client {
    Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(800))
        .build()
        .expect("failed to build LoL API reqwest client")
}

pub async fn fetch_live_game(client: &Client) -> Option<AllGameData> {
    let resp = client.get(LIVE_CLIENT_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<AllGameData>().await.ok()
}

pub fn format_game_time(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Riot policy disallows aggregating/displaying data for Brawl and League Classic.
/// Note: standard Summoner's Rift uses `CLASSIC` and MUST NOT be blocked.
pub fn is_restricted_game_mode(mode: &str) -> bool {
    matches!(
        mode.trim().to_uppercase().as_str(),
        "BRAWL" | "LEAGUECLASSIC" | "LEAGUE_CLASSIC"
    )
}

fn player_ign(p: &PlayerEntry) -> String {
    p.riot_id_game_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| p.summoner_name.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or("Unknown")
        .to_string()
}

pub fn normalize_snapshot(raw: &AllGameData, preferred_ign: &str) -> Option<MatchSnapshot> {
    if is_restricted_game_mode(&raw.game_data.game_mode) {
        return None;
    }
    if raw.game_data.game_mode.is_empty() && raw.all_players.is_empty() {
        return None;
    }

    let valid_players: Vec<&PlayerEntry> = raw
        .all_players
        .iter()
        .filter(|p| !p.champion_name.is_empty())
        .collect();

    if valid_players.is_empty() {
        return None;
    }

    let active_ign = raw
        .active_player
        .riot_id_game_name
        .as_deref()
        .or(raw.active_player.summoner_name.as_deref())
        .unwrap_or("");

    let me_entry = valid_players
        .iter()
        .copied()
        .find(|p| {
            let ign = player_ign(p);
            ign.eq_ignore_ascii_case(preferred_ign)
        })
        .or_else(|| {
            valid_players.iter().copied().find(|p| {
                let ign = player_ign(p);
                (!active_ign.is_empty() && ign.eq_ignore_ascii_case(active_ign))
                    || (raw.active_player.riot_id.is_some()
                        && p.riot_id == raw.active_player.riot_id)
            })
        })
        .unwrap_or(valid_players[0]);

    let my_team = me_entry.team.clone();
    let me_ign = player_ign(me_entry);

    let mut allies = Vec::new();
    let mut enemies = Vec::new();
    let mut me_snap = None;

    for p in valid_players {
        let ign = player_ign(p);
        let is_ally = p.team == my_team;
        let is_me = is_ally && ign.eq_ignore_ascii_case(&me_ign) && p.champion_name == me_entry.champion_name;
        let items: Vec<ItemSnapshot> = p
            .items
            .iter()
            .filter(|it| it.item_id != 0 && !it.display_name.is_empty())
            .map(|it| ItemSnapshot {
                id: it.item_id,
                name: it.display_name.clone(),
            })
            .collect();

        let snap = PlayerSnapshot {
            display_label: format!("{} ({})", p.champion_name, ign),
            in_game_name: ign,
            champion: p.champion_name.clone(),
            team: p.team.clone(),
            is_ally,
            is_me,
            position: p.position.clone(),
            level: if is_me && raw.active_player.level > 0 {
                raw.active_player.level
            } else {
                p.level
            },
            kills: p.scores.kills,
            deaths: p.scores.deaths,
            assists: p.scores.assists,
            cs: p.scores.creep_score,
            is_dead: p.is_dead,
            respawn_secs: p.respawn_timer.round().max(0.0) as u32,
            items,
            ..Default::default()
        };

        if is_me {
            me_snap = Some(snap.clone());
        }
        if is_ally {
            allies.push(snap);
        } else {
            enemies.push(snap);
        }
    }

    let gt_secs = raw.game_data.game_time.max(0.0) as u64;
    let cur_hp = raw.active_player.champion_stats.current_health.round().max(0.0) as u32;
    let max_hp = raw.active_player.champion_stats.max_health.round().max(1.0) as u32;
    let hp_pct = ((cur_hp as f64 / max_hp as f64) * 100.0).round() as u32;
    let current_gold = raw.active_player.current_gold.round().max(0.0) as u32;

    let recent_objectives: Vec<ObjectiveSummary> = raw
        .events
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.event_name.as_str(),
                "DragonKill"
                    | "BaronKill"
                    | "AtakhanKill"
                    | "HeraldKill"
                    | "HordeKill"
                    | "TurretKilled"
                    | "InhibKilled"
                    | "FirstBlood"
                    | "FirstBrick"
                    | "Ace"
            )
        })
        .rev()
        .take(40)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|e| {
            let detail = format!(
                "{}{}",
                e.dragon_type.as_deref().unwrap_or(""),
                e.killer_name.as_deref().unwrap_or("")
            );
            ObjectiveSummary {
                event_id: e.event_id,
                game_time: format_game_time(e.event_time.max(0.0) as u64),
                event_name: e.event_name.clone(),
                detail,
            }
        })
        .collect();

    Some(MatchSnapshot {
        in_game: true,
        game_time_secs: gt_secs,
        game_time: format_game_time(gt_secs),
        game_mode: raw.game_data.game_mode.clone(),
        me: me_snap,
        current_hp: cur_hp,
        max_hp,
        hp_pct,
        current_gold,
        allies,
        enemies,
        recent_objectives,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_and_normalize_nampe15() {
        let sample = r#"{
          "activePlayer": {
            "riotIdGameName": "NamPE15",
            "level": 6,
            "currentGold": 1450.0,
            "championStats": { "currentHealth": 900.0, "maxHealth": 1200.0 }
          },
          "allPlayers": [
            {
              "championName": "Garen",
              "riotIdGameName": "NamPE15",
              "team": "ORDER",
              "position": "TOP",
              "level": 6,
              "isDead": false,
              "respawnTimer": 0.0,
              "scores": { "kills": 1, "deaths": 0, "assists": 2, "creepScore": 45 },
              "items": [{ "itemID": 6631, "displayName": "Stridebreaker" }]
            },
            {
              "championName": "Rumble",
              "riotIdGameName": "hdhdhdhd",
              "team": "CHAOS",
              "position": "TOP",
              "level": 5,
              "isDead": true,
              "respawnTimer": 12.4,
              "scores": { "kills": 0, "deaths": 1, "assists": 0, "creepScore": 35 },
              "items": []
            }
          ],
          "events": {
            "Events": [
              { "EventID": 5, "EventName": "DragonKill", "EventTime": 310.0, "DragonType": "Chemtech", "KillerName": "NamPE15" }
            ]
          },
          "gameData": { "gameMode": "SWIFTPLAY", "gameTime": 325.0 }
        }"#;

        let raw: AllGameData = serde_json::from_str(sample).expect("parse sample");
        let snap = normalize_snapshot(&raw, "NamPE15").expect("normalize");
        assert_eq!(snap.game_time, "05:25");
        assert_eq!(snap.hp_pct, 75);
        assert_eq!(snap.current_gold, 1450);
        let me = snap.me.unwrap();
        assert_eq!(me.display_label, "Garen (NamPE15)");
        assert_eq!(
            me.items,
            vec![ItemSnapshot {
                id: 6631,
                name: "Stridebreaker".into()
            }]
        );
        assert_eq!(snap.enemies[0].display_label, "Rumble (hdhdhdhd)");
        assert_eq!(snap.enemies[0].respawn_secs, 12);
        assert_eq!(snap.recent_objectives.len(), 1);
    }

    #[test]
    fn test_restricted_game_modes() {
        assert!(is_restricted_game_mode("BRAWL"));
        assert!(is_restricted_game_mode("brawl"));
        assert!(is_restricted_game_mode("LEAGUECLASSIC"));
        assert!(is_restricted_game_mode("league_classic"));
        assert!(!is_restricted_game_mode("CLASSIC"));
        assert!(!is_restricted_game_mode("ARAM"));
        assert!(!is_restricted_game_mode("SWIFTPLAY"));
    }
}
