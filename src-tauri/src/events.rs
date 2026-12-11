use crate::models::{MatchSnapshot, TrackedEvent};
use std::collections::HashSet;
use uuid::Uuid;

pub struct EventTracker {
    seen_event_ids: HashSet<u64>,
    fired_macro_windows: HashSet<String>,
    last_dragon_kill_secs: Option<u64>,
    dragon_kill_count: u32,
    last_baron_kill_secs: Option<u64>,
    last_gold_warn_at: i64,
    last_recall_heal_at: i64,
    last_shop_buy_at: i64,
}

impl Default for EventTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl EventTracker {
    pub fn new() -> Self {
        Self {
            seen_event_ids: HashSet::new(),
            fired_macro_windows: HashSet::new(),
            last_dragon_kill_secs: None,
            dragon_kill_count: 0,
            last_baron_kill_secs: None,
            last_gold_warn_at: -999,
            last_recall_heal_at: -999,
            last_shop_buy_at: -999,
        }
    }

    fn parse_mmss_secs(mmss: &str) -> u64 {
        let mut parts = mmss.split(':');
        let m = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let s = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        m * 60 + s
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    fn mk_event(
        game_time: &str,
        kind: &str,
        severity: &str,
        summary: String,
        urgent_llm: bool,
    ) -> TrackedEvent {
        TrackedEvent {
            id: Uuid::new_v4().to_string(),
            game_time: game_time.to_string(),
            kind: kind.to_string(),
            severity: severity.to_string(),
            summary,
            urgent_llm,
        }
    }

    pub fn diff(
        &mut self,
        prev: Option<&MatchSnapshot>,
        curr: &MatchSnapshot,
    ) -> Vec<TrackedEvent> {
        let mut out = Vec::new();
        let t = &curr.game_time;
        let secs = curr.game_time_secs as i64;
        let me_dead = curr.me.as_ref().map(|m| m.is_dead).unwrap_or(false);

        // 1. Fountain recall heal detection & Shop purchase detection (for macro reset context & post-match review)
        if let Some(prev_snap) = prev {
            let prev_dead = prev_snap.me.as_ref().map(|m| m.is_dead).unwrap_or(false);
            if !prev_dead
                && !me_dead
                && prev_snap.hp_pct <= 70
                && curr.hp_pct >= 95
                && (secs - self.last_recall_heal_at >= 15)
            {
                self.last_recall_heal_at = secs;
                out.push(Self::mk_event(
                    t,
                    "RecallCompleted",
                    "info",
                    format!(
                        "Returned to base & healed to full HP ({}% -> {}%)",
                        prev_snap.hp_pct, curr.hp_pct
                    ),
                    false,
                ));
            }

            if prev_snap.current_gold >= curr.current_gold + 250
                && (secs - self.last_shop_buy_at >= 8)
            {
                let prev_items = prev_snap.me.as_ref().map(|m| &m.items);
                let curr_items = curr.me.as_ref().map(|m| &m.items);
                if prev_items != curr_items {
                    self.last_shop_buy_at = secs;
                    out.push(Self::mk_event(
                        t,
                        "ShopPurchased",
                        "info",
                        format!(
                            "Purchased items at shop ({}g -> {}g)",
                            prev_snap.current_gold, curr.current_gold
                        ),
                        false,
                    ));
                }
            }
        }

        // 2. High unspent gold window (>= 1500g while alive, 60s cooldown, non-urgent macro context)
        if !me_dead && curr.current_gold >= 1500 && (secs - self.last_gold_warn_at >= 60) {
            self.last_gold_warn_at = secs;
            out.push(Self::mk_event(
                t,
                "HighGoldWindow",
                "info",
                format!(
                    "Holding {}g unspent (reset window option)",
                    curr.current_gold
                ),
                false,
            ));
        }

        // 3. Player death / respawn timeline facts (no micro combat orders)
        if let (Some(p_me), Some(c_me)) = (prev.and_then(|p| p.me.as_ref()), curr.me.as_ref()) {
            if !p_me.is_dead && c_me.is_dead {
                out.push(Self::mk_event(
                    t,
                    "PlayerDied",
                    "warn",
                    format!("{} died ({}s respawn)", c_me.display_label, c_me.respawn_secs),
                    false,
                ));
            } else if p_me.is_dead && !c_me.is_dead {
                out.push(Self::mk_event(
                    t,
                    "PlayerRespawned",
                    "info",
                    format!("{} respawned", c_me.display_label),
                    false,
                ));
            }
        }

        // 4. Enemy deaths -> passive macro timeline context only (NOT an urgent combat trigger)
        if let Some(prev_snap) = prev {
            let mut newly_dead = Vec::new();
            let dead_count = curr.enemies.iter().filter(|e| e.is_dead).count();
            for e in &curr.enemies {
                let was_dead = prev_snap
                    .enemies
                    .iter()
                    .find(|pe| pe.display_label == e.display_label)
                    .map(|pe| pe.is_dead)
                    .unwrap_or(false);
                if e.is_dead && !was_dead {
                    newly_dead.push(format!("{} ({}s)", e.display_label, e.respawn_secs));
                }
            }
            if !newly_dead.is_empty() {
                out.push(Self::mk_event(
                    t,
                    "EnemyDied",
                    "info",
                    format!(
                        "Enemy down: {} ({} dead total)",
                        newly_dead.join(", "),
                        dead_count
                    ),
                    false,
                ));
            }
        }

        // 5. Official map objective events from Live Client API
        for obj in &curr.recent_objectives {
            if obj.event_name == "DragonKill" {
                let ks = Self::parse_mmss_secs(&obj.game_time);
                if self.seen_event_ids.insert(obj.event_id) {
                    self.dragon_kill_count += 1;
                    self.last_dragon_kill_secs = Some(ks);
                    if prev.is_some() {
                        out.push(Self::mk_event(
                            &obj.game_time,
                            &obj.event_name,
                            if obj.detail.contains("Elder") { "danger" } else { "warn" },
                            format!("{} ({})", obj.event_name, obj.detail),
                            true,
                        ));
                    }
                    continue;
                }
            }
            if obj.event_name == "BaronKill" {
                let ks = Self::parse_mmss_secs(&obj.game_time);
                self.last_baron_kill_secs = Some(ks);
            }
            if self.seen_event_ids.insert(obj.event_id) && prev.is_some() {
                let is_major_map_obj = matches!(
                    obj.event_name.as_str(),
                    "DragonKill"
                        | "BaronKill"
                        | "AtakhanKill"
                        | "HeraldKill"
                        | "HordeKill"
                        | "TurretKilled"
                        | "InhibKilled"
                        | "Ace"
                );
                let sev = if obj.event_name.contains("Baron") || obj.detail.contains("Elder") {
                    "danger"
                } else if is_major_map_obj {
                    "warn"
                } else {
                    "info"
                };
                out.push(Self::mk_event(
                    &obj.game_time,
                    &obj.event_name,
                    sev,
                    format!("{} ({})", obj.event_name, obj.detail),
                    is_major_map_obj,
                ));
            }
        }

        // 6. Proactive Summoner's Rift objective macro setup windows (Dragon, Voidgrubs, Plates, Herald, Atakhan, Baron)
        if prev.is_some() && !curr.game_mode.eq_ignore_ascii_case("ARAM") {
            let gsecs = curr.game_time_secs;
            let has_obj = |name: &str| {
                curr.recent_objectives
                    .iter()
                    .any(|o| o.event_name == name)
            };

            let fixed_windows: &[(&str, bool, u64, u64, &str)] = &[
                (
                    "dragon_1",
                    self.dragon_kill_count == 0,
                    250,
                    275,
                    "Dragon #1 macro setup (~05:00) — wave priority, reset timing & river vision",
                ),
                (
                    "grubs_1",
                    !has_obj("HordeKill"),
                    430,
                    455,
                    "Voidgrubs (Sâu Hư Không) macro setup (~08:00) — top/mid priority vs cross-map bot option",
                ),
                (
                    "plates_14",
                    true,
                    795,
                    820,
                    "Turret plates fall at 14:00 & Rift Herald approaches — tempo & reset planning",
                ),
                (
                    "herald_1",
                    !has_obj("HeraldKill"),
                    850,
                    875,
                    "Rift Herald (Sứ Giả) macro setup (~15:00) — mid/top wave push & river control",
                ),
                (
                    "atakhan_1",
                    !has_obj("AtakhanKill"),
                    1150,
                    1175,
                    "Atakhan macro setup (~20:00) — side waves, reset timing & setup options",
                ),
                (
                    "baron_1",
                    !has_obj("BaronKill"),
                    1450,
                    1475,
                    "Baron Nashor macro setup (~25:00) — mid priority, vision control & cross-map plan",
                ),
            ];

            for &(key, cond, lo, hi, summary) in fixed_windows {
                if cond
                    && gsecs >= lo
                    && gsecs <= hi
                    && self.fired_macro_windows.insert(key.to_string())
                {
                    out.push(Self::mk_event(
                        t,
                        "ObjectiveMacroWindow",
                        "opportunity",
                        summary.to_string(),
                        true,
                    ));
                }
            }

            if let Some(k) = self.last_dragon_kill_secs {
                let respawn: u64 = if self.dragon_kill_count >= 4 { 360 } else { 300 };
                let lo = k + respawn.saturating_sub(55);
                let hi = k + respawn.saturating_sub(10);
                let key = format!("dragon_respawn_{k}");
                if gsecs >= lo && gsecs <= hi && self.fired_macro_windows.insert(key) {
                    let label = if self.dragon_kill_count >= 4 {
                        "Elder Dragon"
                    } else {
                        "Next Dragon"
                    };
                    out.push(Self::mk_event(
                        t,
                        "ObjectiveMacroWindow",
                        if self.dragon_kill_count >= 4 {
                            "danger"
                        } else {
                            "opportunity"
                        },
                        format!(
                            "{label} macro setup window — reset ~45s early, clear river & push mid/bot"
                        ),
                        true,
                    ));
                }
            }

            if let Some(k) = self.last_baron_kill_secs {
                let lo = k + 305;
                let hi = k + 350;
                let key = format!("baron_respawn_{k}");
                if gsecs >= lo && gsecs <= hi && self.fired_macro_windows.insert(key) {
                    out.push(Self::mk_event(
                        t,
                        "ObjectiveMacroWindow",
                        "danger",
                        "Baron Nashor respawn macro window — reset, set top/mid waves & vision control".to_string(),
                        true,
                    ));
                }
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ItemSnapshot, ObjectiveSummary, PlayerSnapshot};

    fn base_snap(secs: u64, hp_pct: u32, gold: u32, lvl: u32, enemy_dead: bool) -> MatchSnapshot {
        let me = PlayerSnapshot {
            in_game_name: "NamPE15".into(),
            champion: "Garen".into(),
            display_label: "Garen (NamPE15)".into(),
            team: "ORDER".into(),
            is_ally: true,
            is_me: true,
            position: "TOP".into(),
            level: lvl,
            kills: 0,
            deaths: 0,
            assists: 0,
            cs: 40,
            is_dead: false,
            respawn_secs: 0,
            items: vec![ItemSnapshot {
                id: 3006,
                name: "Berserker's Greaves".into(),
            }],
            ..Default::default()
        };
        let enemy = PlayerSnapshot {
            in_game_name: "hdhdhdhd".into(),
            champion: "Rumble".into(),
            display_label: "Rumble (hdhdhdhd)".into(),
            team: "CHAOS".into(),
            is_ally: false,
            is_me: false,
            position: "TOP".into(),
            level: 5,
            kills: 0,
            deaths: if enemy_dead { 1 } else { 0 },
            assists: 0,
            cs: 30,
            is_dead: enemy_dead,
            respawn_secs: if enemy_dead { 14 } else { 0 },
            items: vec![],
            ..Default::default()
        };
        MatchSnapshot {
            in_game: true,
            game_time_secs: secs,
            game_time: format!("{:02}:{:02}", secs / 60, secs % 60),
            game_mode: "SWIFTPLAY".into(),
            me: Some(me.clone()),
            current_hp: hp_pct * 10,
            max_hp: 1000,
            hp_pct,
            current_gold: gold,
            allies: vec![me],
            enemies: vec![enemy],
            recent_objectives: vec![],
        }
    }

    #[test]
    fn test_no_power_spikes_low_hp_or_spawn_alerts_and_calm_macro_triggers() {
        let mut tracker = EventTracker::new();
        let s1 = base_snap(260, 80, 500, 5, false);
        let _ = tracker.diff(None, &s1);

        let mut s2 = base_snap(275, 22, 1600, 6, true);
        s2.recent_objectives.push(ObjectiveSummary {
            event_id: 10,
            game_time: "04:35".into(),
            event_name: "DragonKill".into(),
            detail: "ChemtechNamPE15".into(),
        });
        s2.recent_objectives.push(ObjectiveSummary {
            event_id: 11,
            game_time: "04:35".into(),
            event_name: "TurretKilled".into(),
            detail: "NamPE15".into(),
        });
        s2.recent_objectives.push(ObjectiveSummary {
            event_id: 12,
            game_time: "04:35".into(),
            event_name: "FirstBlood".into(),
            detail: "NamPE15".into(),
        });

        let events = tracker.diff(Some(&s1), &s2);
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();

        // Prohibited micro / spike / spawn-countdown / vision events must never be emitted
        assert!(!kinds.contains(&"LowHpDanger"));
        assert!(!kinds.contains(&"PowerSpikeLevel"));
        assert!(!kinds.contains(&"ItemSpike"));
        assert!(!kinds.contains(&"DragonSpawnSoon"));
        assert!(!kinds.contains(&"ObjectiveSpawnSoon"));
        assert!(!kinds.contains(&"VisionDanger"));
        assert!(!kinds.contains(&"VisionOpportunity"));

        let gold_ev = events.iter().find(|e| e.kind == "HighGoldWindow").expect("HighGoldWindow");
        assert!(!gold_ev.urgent_llm);
        let enemy_ev = events.iter().find(|e| e.kind == "EnemyDied").expect("EnemyDied");
        assert!(!enemy_ev.urgent_llm);
        let fb_ev = events.iter().find(|e| e.kind == "FirstBlood").expect("FirstBlood");
        assert!(!fb_ev.urgent_llm);

        let dragon_ev = events.iter().find(|e| e.kind == "DragonKill").expect("DragonKill");
        assert!(dragon_ev.urgent_llm);
        let turret_ev = events.iter().find(|e| e.kind == "TurretKilled").expect("TurretKilled");
        assert!(turret_ev.urgent_llm);
    }

    #[test]
    fn test_detects_recall_completed_and_shop_purchase_as_non_urgent() {
        let mut tracker = EventTracker::new();
        let s1 = base_snap(300, 35, 1600, 7, false);
        let _ = tracker.diff(None, &s1);

        let mut s2 = base_snap(312, 98, 250, 7, false);
        if let Some(ref mut me) = s2.me {
            me.items.push(ItemSnapshot {
                id: 3071,
                name: "Black Cleaver".into(),
            });
        }
        let events = tracker.diff(Some(&s1), &s2);
        let rec = events.iter().find(|e| e.kind == "RecallCompleted").expect("RecallCompleted");
        assert!(!rec.urgent_llm);
        let shop = events.iter().find(|e| e.kind == "ShopPurchased").expect("ShopPurchased");
        assert!(!shop.urgent_llm);
    }

    #[test]
    fn test_objective_macro_windows_dragon_grubs_baron() {
        let mut tracker = EventTracker::new();
        let s0 = base_snap(240, 90, 800, 4, false);
        let _ = tracker.diff(None, &s0);

        // Dragon #1 setup (~04:20)
        let s1 = base_snap(260, 90, 900, 5, false);
        let e1 = tracker.diff(Some(&s0), &s1);
        assert!(e1.iter().any(|e| e.kind == "ObjectiveMacroWindow" && e.urgent_llm && e.summary.contains("Dragon #1")));

        // Voidgrubs setup (~07:20)
        let s2 = base_snap(440, 90, 1100, 7, false);
        let e2 = tracker.diff(Some(&s1), &s2);
        assert!(e2.iter().any(|e| e.kind == "ObjectiveMacroWindow" && e.summary.contains("Voidgrubs")));

        // Dragon killed at 05:30 -> respawn macro setup around 09:40..10:20 (580s)
        let mut s_dk = base_snap(332, 90, 1100, 6, false);
        s_dk.recent_objectives.push(ObjectiveSummary {
            event_id: 99,
            game_time: "05:30".into(),
            event_name: "DragonKill".into(),
            detail: "InfernalNamPE15".into(),
        });
        let _ = tracker.diff(Some(&s2), &s_dk);

        let mut s3 = base_snap(590, 90, 1400, 9, false);
        s3.recent_objectives = s_dk.recent_objectives.clone();
        let e3 = tracker.diff(Some(&s_dk), &s3);
        assert!(e3.iter().any(|e| e.kind == "ObjectiveMacroWindow" && e.summary.contains("Next Dragon")));

        // Baron #1 setup (~24:20)
        let mut s4 = base_snap(1460, 90, 2000, 15, false);
        s4.recent_objectives = s_dk.recent_objectives.clone();
        let e4 = tracker.diff(Some(&s3), &s4);
        assert!(e4.iter().any(|e| e.kind == "ObjectiveMacroWindow" && e.summary.contains("Baron Nashor")));
    }
}
