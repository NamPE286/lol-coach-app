use crate::models::{MatchSnapshot, TrackedEvent, VisionInsight};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub struct EventTracker {
    seen_event_ids: HashSet<u64>,
    last_low_hp_at: i64,
    last_gold_warn_at: i64,
    last_recall_heal_at: i64,
    last_shop_buy_at: i64,
    last_dragon_kill_secs: Option<u64>,
    announced_spawns: HashSet<String>,
    known_items: HashMap<String, HashSet<String>>,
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
            last_low_hp_at: -999,
            last_gold_warn_at: -999,
            last_recall_heal_at: -999,
            last_shop_buy_at: -999,
            last_dragon_kill_secs: None,
            announced_spawns: HashSet::new(),
            known_items: HashMap::new(),
        }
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
        vision: Option<&VisionInsight>,
    ) -> Vec<TrackedEvent> {
        let mut out = Vec::new();
        let t = &curr.game_time;
        let secs = curr.game_time_secs as i64;
        let me_dead = curr.me.as_ref().map(|m| m.is_dead).unwrap_or(false);

        // 1. Low HP danger (< 28% HP while alive)
        if !me_dead && curr.hp_pct <= 28 && (secs - self.last_low_hp_at >= 15) {
            self.last_low_hp_at = secs;
            let label = curr
                .me
                .as_ref()
                .map(|m| m.display_label.as_str())
                .unwrap_or("Player");
            out.push(Self::mk_event(
                t,
                "LowHpDanger",
                "danger",
                format!("{label} critically low HP ({}%)", curr.hp_pct),
                true,
            ));
        }

        // 1b. Fountain recall heal detection & Shop purchase detection
        if let Some(prev_snap) = prev {
            let prev_dead = prev_snap.me.as_ref().map(|m| m.is_dead).unwrap_or(false);
            if !prev_dead && !me_dead && prev_snap.hp_pct <= 70 && curr.hp_pct >= 95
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
                    true,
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
                        true,
                    ));
                }
            }
        }

        // 2. High unspent gold recall window (>= 1300g while alive)
        if !me_dead && curr.current_gold >= 1300 && (secs - self.last_gold_warn_at >= 25) {
            self.last_gold_warn_at = secs;
            out.push(Self::mk_event(
                t,
                "HighGoldRecall",
                "warn",
                format!("Holding {}g unspent — good recall spike", curr.current_gold),
                true,
            ));
        }

        // 3. Player level power spikes (Lv 6 / 11 / 16)
        if let (Some(p_me), Some(c_me)) = (prev.and_then(|p| p.me.as_ref()), curr.me.as_ref()) {
            if c_me.level > p_me.level && matches!(c_me.level, 6 | 11 | 16) {
                out.push(Self::mk_event(
                    t,
                    "PowerSpikeLevel",
                    "opportunity",
                    format!("{} hit Level {} (Ult rank up!)", c_me.display_label, c_me.level),
                    true,
                ));
            }
            if !p_me.is_dead && c_me.is_dead {
                out.push(Self::mk_event(
                    t,
                    "PlayerDied",
                    "danger",
                    format!("{} died ({}s respawn)", c_me.display_label, c_me.respawn_secs),
                    true,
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

        // 4. Enemy deaths -> Numbers advantage / push / dive opportunities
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
                    "opportunity",
                    format!(
                        "Enemy down: {} ({} dead total)",
                        newly_dead.join(", "),
                        dead_count
                    ),
                    true,
                ));
            }
        }

        // 5. Newly acquired items (English names)
        for p in curr.allies.iter().chain(curr.enemies.iter()) {
            let entry = self
                .known_items
                .entry(p.display_label.clone())
                .or_insert_with(|| p.items.iter().map(|i| i.name.clone()).collect());
            for item in &p.items {
                if !entry.contains(&item.name) {
                    entry.insert(item.name.clone());
                    let is_notable = !matches!(
                        item.name.as_str(),
                        "Health Potion"
                            | "Stealth Ward"
                            | "Oracle Lens"
                            | "Farsight Alteration"
                            | "Control Ward"
                            | "Refillable Potion"
                            | "Total Biscuit of Everlasting Will"
                            | "Long Sword"
                            | "Dagger"
                            | "Ruby Crystal"
                            | "Amplifying Tome"
                            | "Sapphire Crystal"
                            | "Cloth Armor"
                            | "Null-Magic Mantle"
                            | "Glowing Mote"
                    );
                    if is_notable && prev.is_some() {
                        let sev = if p.is_ally { "info" } else { "warn" };
                        out.push(Self::mk_event(
                            t,
                            "ItemSpike",
                            sev,
                            format!("{} completed {}", p.display_label, item.name),
                            !p.is_ally || p.is_me,
                        ));
                    }
                }
            }
        }

        // 6. Objective kill events from API
        for obj in &curr.recent_objectives {
            if self.seen_event_ids.insert(obj.event_id) {
                if obj.event_name == "DragonKill" {
                    self.last_dragon_kill_secs = Some(curr.game_time_secs);
                }
                if prev.is_some() {
                    let sev = if obj.event_name.contains("Baron") || obj.detail.contains("Elder") {
                        "danger"
                    } else {
                        "warn"
                    };
                    out.push(Self::mk_event(
                        &obj.game_time,
                        &obj.event_name,
                        sev,
                        format!("{} ({})", obj.event_name, obj.detail),
                        true,
                    ));
                }
            }
        }

        // 7. Objective spawn countdown reminders (SR / Swiftplay standard timings)
        let gt = curr.game_time_secs;
        let dragon_spawn = self
            .last_dragon_kill_secs
            .map(|k| k + 300)
            .unwrap_or(300);
        if gt + 30 >= dragon_spawn && gt < dragon_spawn {
            let key = format!("dragon_{dragon_spawn}");
            if self.announced_spawns.insert(key) {
                out.push(Self::mk_event(
                    t,
                    "DragonSpawnSoon",
                    "opportunity",
                    format!("Dragon spawning in {}s — set up vision & priority", dragon_spawn - gt),
                    true,
                ));
            }
        }
        for (name, spawn_at) in [("Voidgrubs", 360u64), ("RiftHerald", 840u64), ("Baron", 1200u64)] {
            if gt + 30 >= spawn_at && gt < spawn_at && !self.announced_spawns.contains(name) {
                self.announced_spawns.insert(name.to_string());
                out.push(Self::mk_event(
                    t,
                    "ObjectiveSpawnSoon",
                    "opportunity",
                    format!("{name} spawning in {}s", spawn_at - gt),
                    true,
                ));
            }
        }

        // 8. Vision-driven threats / opportunities (dive / low HP / missing)
        if let Some(vis) = vision {
            if !vis.danger.is_empty() && vis.danger.to_lowercase() != "none" {
                out.push(Self::mk_event(
                    t,
                    "VisionDanger",
                    "danger",
                    format!("[Vision] {}", vis.danger),
                    true,
                ));
            }
            if !vis.opportunity.is_empty() && vis.opportunity.to_lowercase() != "none" {
                out.push(Self::mk_event(
                    t,
                    "VisionOpportunity",
                    "opportunity",
                    format!("[Vision] {}", vis.opportunity),
                    true,
                ));
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ItemSnapshot, PlayerSnapshot};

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
    fn test_detects_low_hp_gold_spike_and_enemy_death() {
        let mut tracker = EventTracker::new();
        let s1 = base_snap(260, 80, 500, 5, false);
        let _ = tracker.diff(None, &s1, None);

        let s2 = base_snap(275, 22, 1400, 6, true);
        let events = tracker.diff(Some(&s1), &s2, None);

        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert!(kinds.contains(&"LowHpDanger"));
        assert!(kinds.contains(&"HighGoldRecall"));
        assert!(kinds.contains(&"PowerSpikeLevel"));
        assert!(kinds.contains(&"EnemyDied"));
        assert!(kinds.contains(&"DragonSpawnSoon"));
    }

    #[test]
    fn test_detects_recall_completed_and_shop_purchase() {
        let mut tracker = EventTracker::new();
        let s1 = base_snap(300, 35, 1600, 7, false);
        let _ = tracker.diff(None, &s1, None);

        let mut s2 = base_snap(312, 98, 250, 7, false);
        if let Some(ref mut me) = s2.me {
            me.items.push(ItemSnapshot {
                id: 3071,
                name: "Black Cleaver".into(),
            });
        }
        let events = tracker.diff(Some(&s1), &s2, None);
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert!(kinds.contains(&"RecallCompleted"));
        assert!(kinds.contains(&"ShopPurchased"));
    }
}
