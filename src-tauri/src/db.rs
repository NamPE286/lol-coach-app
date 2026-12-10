use crate::models::{
    AppConfig, BuildPathItem, GameDbStatus, MatchHistoryEntry, MatchSummary,
};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ChampionRecord {
    pub id: String,
    pub key_num: i64,
    pub name_en: String,
    pub name_vi: String,
    pub tags: String,
    pub passive_en: String,
    pub passive_vi: String,
    pub spells_en: String,
    pub spells_vi: String,
}

#[derive(Debug, Clone)]
pub struct ItemRecord {
    pub id: u32,
    pub name_en: String,
    pub name_vi: String,
    pub gold_total: u32,
    pub purchasable: bool,
    pub maps_sr: bool,
    pub is_completed: bool,
    pub tags: String,
    pub summary_en: String,
    pub summary_vi: String,
}

pub fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold_vi_char(c: char) -> char {
    match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
        | 'ẩ' | 'ẫ' | 'ậ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ'
        | 'Ặ' | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ'
        | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
        | 'ở' | 'ỡ' | 'ợ' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ'
        | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ'
        | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
        'đ' | 'Đ' => 'd',
        _ => c.to_ascii_lowercase(),
    }
}

pub fn normalize_lookup_key(raw: &str) -> String {
    raw.chars()
        .map(fold_vi_char)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn truncate_clean(s: &str, max_chars: usize) -> String {
    let clean = strip_html_tags(s);
    if clean.chars().count() <= max_chars {
        return clean;
    }
    let mut out = clean.chars().take(max_chars.saturating_sub(1)).collect::<String>();
    out.push('…');
    out
}

fn format_champ_spells(champ_obj: &Value) -> (String, String) {
    let passive_name = champ_obj
        .get("passive")
        .and_then(|p| p.get("name"))
        .and_then(|v| v.as_str())
        .map(|s| truncate_clean(s, 36))
        .unwrap_or_default();
    let passive_desc = champ_obj
        .get("passive")
        .and_then(|p| p.get("description"))
        .and_then(|v| v.as_str())
        .map(|s| truncate_clean(s, 72))
        .unwrap_or_default();
    let passive = if passive_name.is_empty() {
        passive_desc
    } else if passive_desc.is_empty() {
        passive_name
    } else {
        format!("{passive_name}: {passive_desc}")
    };

    let keys = ["Q", "W", "E", "R"];
    let spells = champ_obj
        .get("spells")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .take(4)
                .enumerate()
                .map(|(i, sp)| {
                    let sname = sp
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| truncate_clean(s, 32))
                        .unwrap_or_default();
                    let sdesc = sp
                        .get("description")
                        .and_then(|v| v.as_str())
                        .map(|s| truncate_clean(s, 56))
                        .unwrap_or_default();
                    format!("{}: {} ({})", keys[i], sname, sdesc)
                })
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default();

    (passive, spells)
}

pub fn parse_ddragon_champions(en_json: &Value, vi_json: &Value) -> Vec<ChampionRecord> {
    let Some(en_data) = en_json.get("data").and_then(|d| d.as_object()) else {
        return Vec::new();
    };
    let vi_data = vi_json.get("data").and_then(|d| d.as_object());

    let mut out = Vec::with_capacity(en_data.len());
    for (id, en_obj) in en_data {
        let vi_obj = vi_data.and_then(|m| m.get(id)).unwrap_or(en_obj);
        let key_num = en_obj
            .get("key")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| v.as_i64()))
            .unwrap_or(0);
        let name_en = en_obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(id)
            .to_string();
        let name_vi = vi_obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&name_en)
            .to_string();
        let tags = en_obj
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();
        let (passive_en, spells_en) = format_champ_spells(en_obj);
        let (passive_vi, spells_vi) = format_champ_spells(vi_obj);

        out.push(ChampionRecord {
            id: id.clone(),
            key_num,
            name_en,
            name_vi,
            tags,
            passive_en,
            passive_vi,
            spells_en,
            spells_vi,
        });
    }
    out.sort_by(|a, b| a.name_en.cmp(&b.name_en));
    out
}

pub fn parse_ddragon_items(en_json: &Value, vi_json: &Value) -> Vec<ItemRecord> {
    let Some(en_data) = en_json.get("data").and_then(|d| d.as_object()) else {
        return Vec::new();
    };
    let vi_data = vi_json.get("data").and_then(|d| d.as_object());

    let mut out = Vec::with_capacity(en_data.len());
    for (id_str, en_obj) in en_data {
        let Ok(id) = id_str.parse::<u32>() else {
            continue;
        };
        let vi_obj = vi_data.and_then(|m| m.get(id_str)).unwrap_or(en_obj);
        let name_en = en_obj
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| strip_html_tags(s))
            .unwrap_or_default();
        if name_en.is_empty() {
            continue;
        }
        let name_vi = vi_obj
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| strip_html_tags(s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| name_en.clone());

        let gold_total = en_obj
            .get("gold")
            .and_then(|g| g.get("total"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let purchasable = en_obj
            .get("gold")
            .and_then(|g| g.get("purchasable"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let in_store = en_obj
            .get("inStore")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let maps_sr = en_obj
            .get("maps")
            .and_then(|m| m.get("11"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let into_empty = en_obj
            .get("into")
            .and_then(|v| v.as_array())
            .map(|a| a.is_empty())
            .unwrap_or(true);
        let required_champ = en_obj
            .get("requiredChampion")
            .and_then(|v| v.as_str())
            .map(|s| !s.is_empty())
            .unwrap_or(false);

        let tags = en_obj
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();

        let is_boots = tags.contains("Boots") && gold_total >= 900;
        let is_jungle_pet = (1101..=1103).contains(&id);
        let is_completed = maps_sr
            && purchasable
            && in_store
            && !required_champ
            && (is_jungle_pet || (into_empty && (gold_total >= 2000 || is_boots)));

        let summary_en = en_obj
            .get("plaintext")
            .and_then(|v| v.as_str())
            .map(|s| truncate_clean(s, 70))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                en_obj
                    .get("description")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_clean(s, 70))
                    .unwrap_or_default()
            });
        let summary_vi = vi_obj
            .get("plaintext")
            .and_then(|v| v.as_str())
            .map(|s| truncate_clean(s, 70))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                vi_obj
                    .get("description")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_clean(s, 70))
                    .unwrap_or_default()
            });

        out.push(ItemRecord {
            id,
            name_en,
            name_vi,
            gold_total,
            purchasable: purchasable && in_store && !required_champ,
            maps_sr,
            is_completed,
            tags,
            summary_en,
            summary_vi,
        });
    }
    out.sort_by_key(|it| it.id);
    out
}

pub struct CoachDb {
    conn: Mutex<Connection>,
    db_path: PathBuf,
    syncing: AtomicBool,
}

impl CoachDb {
    pub fn default_db_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Local")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("lol-coach-app").join("lol_coach.db")
    }

    pub fn open_default() -> Self {
        let path = Self::default_db_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match Connection::open(&path) {
            Ok(conn) => {
                let db = Self {
                    conn: Mutex::new(conn),
                    db_path: path,
                    syncing: AtomicBool::new(false),
                };
                if db.init_schema().is_ok() {
                    return db;
                }
            }
            Err(_) => {}
        }
        Self::open_in_memory()
    }

    pub fn open_in_memory() -> Self {
        let conn = Connection::open_in_memory().expect("failed to open in-memory sqlite");
        let db = Self {
            conn: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
            syncing: AtomicBool::new(false),
        };
        db.init_schema().expect("failed to init sqlite schema");
        db
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS meta (
                 k TEXT PRIMARY KEY,
                 v TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS champions (
                 id TEXT PRIMARY KEY,
                 key_num INTEGER NOT NULL,
                 name_en TEXT NOT NULL,
                 name_vi TEXT NOT NULL,
                 norm_key TEXT NOT NULL,
                 tags TEXT NOT NULL,
                 passive_en TEXT NOT NULL,
                 passive_vi TEXT NOT NULL,
                 spells_en TEXT NOT NULL,
                 spells_vi TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_champs_norm ON champions(norm_key);
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY,
                 name_en TEXT NOT NULL,
                 name_vi TEXT NOT NULL,
                 norm_en TEXT NOT NULL,
                 norm_vi TEXT NOT NULL,
                 gold_total INTEGER NOT NULL,
                 purchasable INTEGER NOT NULL,
                 maps_sr INTEGER NOT NULL,
                 is_completed INTEGER NOT NULL,
                 tags TEXT NOT NULL,
                 summary_en TEXT NOT NULL,
                 summary_vi TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_items_completed ON items(is_completed, maps_sr, purchasable);
             CREATE TABLE IF NOT EXISTS matches (
                 id TEXT PRIMARY KEY,
                 played_at TEXT NOT NULL,
                 champion TEXT NOT NULL,
                 in_game_name TEXT NOT NULL,
                 game_mode TEXT NOT NULL,
                 match_result TEXT,
                 kda TEXT NOT NULL,
                 cs INTEGER NOT NULL,
                 cs_per_min REAL NOT NULL,
                 duration TEXT NOT NULL,
                 eog_enriched INTEGER NOT NULL,
                 insight_status TEXT NOT NULL,
                 insight_model TEXT NOT NULL,
                 insight_grade TEXT,
                 insight_headline TEXT,
                 summary_json TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_matches_played_at ON matches(played_at DESC);",
        )
        .map_err(|e| format!("SQLite schema init failed: {e}"))
    }

    pub fn set_syncing(&self, val: bool) {
        self.syncing.store(val, Ordering::Relaxed);
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<(), String> {
        let json = serde_json::to_string(cfg).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO meta (k, v) VALUES ('app_config', ?1)
             ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_config(&self) -> Option<AppConfig> {
        let conn = self.conn.lock().ok()?;
        let raw: Option<String> = conn
            .query_row("SELECT v FROM meta WHERE k = 'app_config'", [], |row| {
                row.get(0)
            })
            .optional()
            .ok()?;
        raw.and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
    }

    pub fn get_game_db_status(&self) -> GameDbStatus {
        let syncing = self.syncing.load(Ordering::Relaxed);
        let db_path = self.db_path.to_string_lossy().to_string();
        let Ok(conn) = self.conn.lock() else {
            return GameDbStatus {
                db_path,
                syncing,
                ..Default::default()
            };
        };
        let version: String = conn
            .query_row(
                "SELECT v FROM meta WHERE k = 'ddragon_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_default();
        let synced_at: Option<String> = conn
            .query_row(
                "SELECT v FROM meta WHERE k = 'ddragon_synced_at'",
                [],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        let champions_count: usize = conn
            .query_row("SELECT COUNT(*) FROM champions", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize;
        let items_count: usize = conn
            .query_row("SELECT COUNT(*) FROM items", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize;

        GameDbStatus {
            version,
            champions_count,
            items_count,
            synced_at,
            db_path,
            syncing,
        }
    }

    pub fn save_game_db(
        &self,
        version: &str,
        champs: &[ChampionRecord],
        items: &[ItemRecord],
    ) -> Result<GameDbStatus, String> {
        {
            let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
            let tx = conn.transaction().map_err(|e| e.to_string())?;

            tx.execute("DELETE FROM champions", [])
                .map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM items", [])
                .map_err(|e| e.to_string())?;

            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO champions (id, key_num, name_en, name_vi, norm_key, tags, passive_en, passive_vi, spells_en, spells_vi)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    )
                    .map_err(|e| e.to_string())?;
                for c in champs {
                    let norm_key = normalize_lookup_key(&c.id);
                    stmt.execute(params![
                        c.id,
                        c.key_num,
                        c.name_en,
                        c.name_vi,
                        norm_key,
                        c.tags,
                        c.passive_en,
                        c.passive_vi,
                        c.spells_en,
                        c.spells_vi,
                    ])
                    .map_err(|e| e.to_string())?;
                }
            }

            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO items (id, name_en, name_vi, norm_en, norm_vi, gold_total, purchasable, maps_sr, is_completed, tags, summary_en, summary_vi)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    )
                    .map_err(|e| e.to_string())?;
                for it in items {
                    let norm_en = normalize_lookup_key(&it.name_en);
                    let norm_vi = normalize_lookup_key(&it.name_vi);
                    stmt.execute(params![
                        it.id,
                        it.name_en,
                        it.name_vi,
                        norm_en,
                        norm_vi,
                        it.gold_total,
                        it.purchasable as i32,
                        it.maps_sr as i32,
                        it.is_completed as i32,
                        it.tags,
                        it.summary_en,
                        it.summary_vi,
                    ])
                    .map_err(|e| e.to_string())?;
                }
            }

            let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            tx.execute(
                "INSERT INTO meta (k, v) VALUES ('ddragon_version', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![version],
            )
            .map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO meta (k, v) VALUES ('ddragon_synced_at', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![now_str],
            )
            .map_err(|e| e.to_string())?;

            tx.commit().map_err(|e| e.to_string())?;
        }
        Ok(self.get_game_db_status())
    }

    pub fn build_match_grounded_context(
        &self,
        champion_names: &[String],
        game_lang: &str,
        is_jungle: bool,
    ) -> String {
        let Ok(conn) = self.conn.lock() else {
            return String::new();
        };
        let total_champs: i64 = conn
            .query_row("SELECT COUNT(*) FROM champions", [], |r| r.get(0))
            .unwrap_or(0);
        if total_champs == 0 {
            return String::new();
        }

        let vi = game_lang.eq_ignore_ascii_case("vi");
        let mut champ_lines = Vec::new();
        let mut seen = std::collections::HashSet::new();

        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, name_en, name_vi, tags, passive_en, passive_vi, spells_en, spells_vi
             FROM champions",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            }) {
                let all_champs: Vec<_> = rows.filter_map(|r| r.ok()).collect();
                for raw_name in champion_names {
                    let want = normalize_lookup_key(raw_name);
                    if want.is_empty() {
                        continue;
                    }
                    if let Some((cid, name_en, name_vi, tags, p_en, p_vi, s_en, s_vi)) =
                        all_champs.iter().find(|(cid, nen, nvi, ..)| {
                            normalize_lookup_key(cid) == want
                                || normalize_lookup_key(nen) == want
                                || normalize_lookup_key(nvi) == want
                        })
                    {
                        if !seen.insert(cid.clone()) {
                            continue;
                        }
                        let (cname, passive, spells) = if vi {
                            (name_vi, p_vi, s_vi)
                        } else {
                            (name_en, p_en, s_en)
                        };
                        champ_lines.push(format!("- {cname} [{tags}] | P: {passive} | {spells}"));
                    }
                }
            }
        }

        let mut item_lines = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, name_en, name_vi, gold_total, tags
             FROM items
             WHERE is_completed = 1 AND maps_sr = 1 AND purchasable = 1
             ORDER BY CASE WHEN id BETWEEN 1101 AND 1103 THEN 0 WHEN tags LIKE '%Boots%' THEN 1 ELSE 2 END, gold_total ASC",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, u32>(3)?,
                    row.get::<_, String>(4)?,
                ))
            }) {
                for row in rows.flatten() {
                    let (id, nen, nvi, gold, _tags) = row;
                    if (1101..=1103).contains(&id) && !is_jungle {
                        continue;
                    }
                    let label = if vi { nvi } else { nen };
                    item_lines.push(format!("{label} ({gold}g)"));
                }
            }
        }

        let mut blocks = Vec::new();
        if !champ_lines.is_empty() {
            blocks.push(format!("CHAMPION_KITS:\n{}", champ_lines.join("\n")));
        }
        if !item_lines.is_empty() {
            blocks.push(format!(
                "VALID_SR_COMPLETED_ITEMS ({} total): {}",
                item_lines.len(),
                item_lines.join(" | ")
            ));
        }
        blocks.join("\n")
    }

    /// Validates LLM `build_path` items against live SQLite Data Dragon SR purchasable items,
    /// canonicalizing names to `game_lang` and stripping hallucinated/removed items.
    pub fn validate_and_canonicalize_build_path(
        &self,
        items: Vec<BuildPathItem>,
        game_lang: &str,
    ) -> Vec<BuildPathItem> {
        if items.is_empty() {
            return items;
        }
        let Ok(conn) = self.conn.lock() else {
            return items;
        };
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM items WHERE maps_sr = 1 AND purchasable = 1", [], |r| r.get(0))
            .unwrap_or(0);
        if count < 50 {
            return items;
        }

        let Ok(mut stmt) = conn.prepare(
            "SELECT id, name_en, name_vi, norm_en, norm_vi
             FROM items
             WHERE maps_sr = 1 AND purchasable = 1",
        ) else {
            return items;
        };

        let catalog: Vec<(u32, String, String, String, String)> = match stmt.query_map([], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        }) {
            Ok(rows) => rows.flatten().collect(),
            Err(_) => return items,
        };

        let vi = game_lang.eq_ignore_ascii_case("vi");
        let mut out = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        for step in &items {
            let trimmed = step.name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut candidates = vec![trimmed.to_string()];
            if let Some(idx) = trimmed.find('(') {
                let before = trimmed[..idx].trim();
                if !before.is_empty() {
                    candidates.push(before.to_string());
                }
                if let Some(end) = trimmed[idx + 1..].find(')') {
                    let inside = trimmed[idx + 1..idx + 1 + end].trim();
                    if !inside.is_empty() {
                        candidates.push(inside.to_string());
                    }
                }
            }

            let mut matched: Option<&(u32, String, String, String, String)> = None;
            for cand in &candidates {
                let norm = normalize_lookup_key(cand);
                if norm.is_empty() {
                    continue;
                }
                matched = catalog
                    .iter()
                    .find(|(_, _, _, nen, nvi)| nen == &norm || nvi == &norm);
                if matched.is_some() {
                    break;
                }
                if norm.len() >= 5 {
                    matched = catalog.iter().find(|(_, _, _, nen, nvi)| {
                        (nen.len() >= 5 && (norm.contains(nen.as_str()) || nen.contains(norm.as_str())))
                            || (nvi.len() >= 5
                                && (norm.contains(nvi.as_str()) || nvi.contains(norm.as_str())))
                    });
                    if matched.is_some() {
                        break;
                    }
                }
            }

            if let Some((id, name_en, name_vi, ..)) = matched {
                if seen_ids.insert(*id) {
                    out.push(BuildPathItem {
                        name: if vi { name_vi.clone() } else { name_en.clone() },
                        tag: step.tag.clone(),
                    });
                }
            }
        }

        if out.is_empty() {
            items
        } else {
            out
        }
    }

    pub fn save_match(&self, summary: &MatchSummary) -> Result<(), String> {
        let id = if summary.id.trim().is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            summary.id.clone()
        };
        let played_at = if summary.played_at.trim().is_empty() {
            Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
        } else {
            summary.played_at.clone()
        };
        let mut stored = summary.clone();
        stored.id = id.clone();
        stored.played_at = played_at.clone();

        let summary_json = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
        let grade = stored.ai_insight.as_ref().map(|i| i.grade.clone());
        let headline = stored.ai_insight.as_ref().map(|i| i.headline.clone());

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO matches (
                 id, played_at, champion, in_game_name, game_mode, match_result,
                 kda, cs, cs_per_min, duration, eog_enriched, insight_status,
                 insight_model, insight_grade, insight_headline, summary_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(id) DO UPDATE SET
                 played_at = excluded.played_at,
                 champion = excluded.champion,
                 in_game_name = excluded.in_game_name,
                 game_mode = excluded.game_mode,
                 match_result = excluded.match_result,
                 kda = excluded.kda,
                 cs = excluded.cs,
                 cs_per_min = excluded.cs_per_min,
                 duration = excluded.duration,
                 eog_enriched = excluded.eog_enriched,
                 insight_status = excluded.insight_status,
                 insight_model = excluded.insight_model,
                 insight_grade = excluded.insight_grade,
                 insight_headline = excluded.insight_headline,
                 summary_json = excluded.summary_json",
            params![
                id,
                played_at,
                stored.champion,
                stored.in_game_name,
                stored.game_mode,
                stored.match_result,
                stored.kda,
                stored.cs,
                stored.cs_per_min,
                stored.duration,
                stored.eog_enriched as i32,
                stored.insight_status,
                stored.insight_model,
                grade,
                headline,
                summary_json,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_matches(&self, limit: usize) -> Result<Vec<MatchHistoryEntry>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, played_at, champion, in_game_name, game_mode, match_result,
                        kda, cs, cs_per_min, duration, eog_enriched, insight_status,
                        insight_model, insight_grade, insight_headline
                 FROM matches
                 ORDER BY played_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(MatchHistoryEntry {
                    id: row.get(0)?,
                    played_at: row.get(1)?,
                    champion: row.get(2)?,
                    in_game_name: row.get(3)?,
                    game_mode: row.get(4)?,
                    match_result: row.get(5)?,
                    kda: row.get(6)?,
                    cs: row.get(7)?,
                    cs_per_min: row.get(8)?,
                    duration: row.get(9)?,
                    eog_enriched: row.get::<_, i32>(10)? != 0,
                    insight_status: row.get(11)?,
                    insight_model: row.get(12)?,
                    insight_grade: row.get(13)?,
                    insight_headline: row.get(14)?,
                })
            })
            .map_err(|e| e.to_string())?;

        Ok(rows.flatten().collect())
    }

    pub fn get_match(&self, id: &str) -> Result<Option<MatchSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT summary_json FROM matches WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match raw {
            Some(s) => serde_json::from_str::<MatchSummary>(&s)
                .map(Some)
                .map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    pub fn delete_match(&self, id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let affected = conn
            .execute("DELETE FROM matches WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(affected > 0)
    }
}

pub async fn sync_game_db_from_ddragon(
    db: &Arc<CoachDb>,
    force: bool,
) -> Result<GameDbStatus, String> {
    crate::tts::ensure_rustls_provider();
    db.set_syncing(true);
    let res = sync_game_db_inner(db, force).await;
    db.set_syncing(false);
    res
}

async fn sync_game_db_inner(db: &Arc<CoachDb>, force: bool) -> Result<GameDbStatus, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let versions: Vec<String> = client
        .get("https://ddragon.leagueoflegends.com/api/versions.json")
        .send()
        .await
        .map_err(|e| format!("Fetch DDragon versions failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Parse DDragon versions failed: {e}"))?;

    let latest = versions
        .first()
        .cloned()
        .ok_or_else(|| "Empty DDragon versions list".to_string())?;

    let current = db.get_game_db_status();
    if !force && current.version == latest && current.champions_count > 100 && current.items_count > 100 {
        return Ok(current);
    }

    let c_en_url = format!("https://ddragon.leagueoflegends.com/cdn/{latest}/data/en_US/championFull.json");
    let c_vi_url = format!("https://ddragon.leagueoflegends.com/cdn/{latest}/data/vi_VN/championFull.json");
    let i_en_url = format!("https://ddragon.leagueoflegends.com/cdn/{latest}/data/en_US/item.json");
    let i_vi_url = format!("https://ddragon.leagueoflegends.com/cdn/{latest}/data/vi_VN/item.json");

    let (c_en_res, c_vi_res, i_en_res, i_vi_res) = tokio::join!(
        client.get(c_en_url).send(),
        client.get(c_vi_url).send(),
        client.get(i_en_url).send(),
        client.get(i_vi_url).send(),
    );

    let c_en: Value = c_en_res
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let c_vi: Value = c_vi_res
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let i_en: Value = i_en_res
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let i_vi: Value = i_vi_res
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let champs = parse_ddragon_champions(&c_en, &c_vi);
    let items = parse_ddragon_items(&i_en, &i_vi);

    db.save_game_db(&latest, &champs, &items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ItemSnapshot, PhaseAnalysis, PostMatchInsight};
    use std::collections::HashMap;

    #[test]
    fn test_sqlite_config_and_match_history_crud() {
        let db = CoachDb::open_in_memory();
        let mut cfg = AppConfig::default();
        cfg.tts_enabled = false;
        cfg.player_name = "TestPlayer".into();
        db.save_config(&cfg).expect("save config");
        let loaded = db.load_config().expect("load config");
        assert!(!loaded.tts_enabled);
        assert_eq!(loaded.player_name, "TestPlayer");

        let mut summary = MatchSummary {
            id: "match-1".into(),
            played_at: "2026-12-10 09:00:00".into(),
            champion: "Garen".into(),
            in_game_name: "NamPE15".into(),
            game_mode: "CLASSIC".into(),
            kda: "8/2/7".into(),
            cs: 210,
            cs_per_min: 7.5,
            final_gold: 14200,
            kill_participation_pct: 60,
            duration: "28:00".into(),
            duration_secs: 1680,
            my_items: vec![ItemSnapshot {
                id: 6631,
                name: "Stridebreaker".into(),
            }],
            match_result: Some("WIN".into()),
            eog_enriched: true,
            insight_status: "idle".into(),
            insight_model: "gemini-4-neon-xhigh".into(),
            ..Default::default()
        };
        db.save_match(&summary).expect("save initial match");

        summary.insight_status = "ready".into();
        summary.ai_insight = Some(PostMatchInsight {
            grade: "A+".into(),
            headline: "Macro kiểm soát rất tốt".into(),
            phases: vec![PhaseAnalysis {
                phase: "Early".into(),
                rating: "Good".into(),
                summary: "Clean wave".into(),
            }],
            ..Default::default()
        });
        db.save_match(&summary).expect("upsert match with insight");

        let list = db.list_matches(20).expect("list matches");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].insight_grade.as_deref(), Some("A+"));
        assert_eq!(list[0].match_result.as_deref(), Some("WIN"));

        let fetched = db.get_match("match-1").expect("get match").expect("exists");
        assert_eq!(fetched.ai_insight.unwrap().headline, "Macro kiểm soát rất tốt");

        assert!(db.delete_match("match-1").expect("delete match"));
        assert!(db.list_matches(20).expect("empty after delete").is_empty());
    }

    #[test]
    fn test_ddragon_parse_grounded_context_and_item_validation() {
        let champs_en: Value = serde_json::from_str(
            r#"{
              "data": {
                "Garen": {
                  "id": "Garen",
                  "key": "86",
                  "name": "Garen",
                  "tags": ["Fighter", "Tank"],
                  "passive": { "name": "Perseverance", "description": "Regenerates HP out of combat." },
                  "spells": [
                    { "name": "Decisive Strike", "description": "Breaks slows and silences target." },
                    { "name": "Courage", "description": "Gains shield and tenacity." },
                    { "name": "Judgment", "description": "Spins dealing AoE damage." },
                    { "name": "Demacian Justice", "description": "Executes enemy with true damage." }
                  ]
                }
              }
            }"#,
        )
        .unwrap();
        let champs_vi: Value = serde_json::from_str(
            r#"{
              "data": {
                "Garen": {
                  "id": "Garen",
                  "key": "86",
                  "name": "Garen",
                  "tags": ["Fighter", "Tank"],
                  "passive": { "name": "Bền Bỉ", "description": "Hồi máu khi ngoài giao tranh." },
                  "spells": [
                    { "name": "Đòn Quyết Định", "description": "Xóa làm chậm và câm lặng." },
                    { "name": "Lòng Dũng Cảm", "description": "Tạo lá chắn và kháng hiệu ứng." },
                    { "name": "Phán Quyết", "description": "Xoay kiếm gây sát thương." },
                    { "name": "Công Lý Demacia", "description": "Kết liễu sát thương chuẩn." }
                  ]
                }
              }
            }"#,
        )
        .unwrap();

        // Populate >= 50 SR purchasable items plus real Garen items so item validator activates
        let mut en_items_map = serde_json::Map::new();
        let mut vi_items_map = serde_json::Map::new();
        en_items_map.insert(
            "6631".into(),
            serde_json::json!({
                "name": "Stridebreaker",
                "gold": { "total": 3300, "purchasable": true },
                "maps": { "11": true },
                "tags": ["Fighter"],
                "plaintext": "Shockwave slow active"
            }),
        );
        vi_items_map.insert(
            "6631".into(),
            serde_json::json!({
                "name": "Chùy Phản Kích",
                "gold": { "total": 3300, "purchasable": true },
                "maps": { "11": true },
                "tags": ["Fighter"],
                "plaintext": "Làm chậm diện rộng"
            }),
        );
        en_items_map.insert(
            "3047".into(),
            serde_json::json!({
                "name": "Plated Steelcaps",
                "gold": { "total": 1200, "purchasable": true },
                "maps": { "11": true },
                "tags": ["Boots"],
                "plaintext": "Reduces attack damage"
            }),
        );
        vi_items_map.insert(
            "3047".into(),
            serde_json::json!({
                "name": "Giày Thép Gai",
                "gold": { "total": 1200, "purchasable": true },
                "maps": { "11": true },
                "tags": ["Boots"],
                "plaintext": "Giảm sát thương đòn đánh"
            }),
        );
        for id in 9001..9060u32 {
            en_items_map.insert(
                id.to_string(),
                serde_json::json!({
                    "name": format!("Test Item {id}"),
                    "gold": { "total": 2800, "purchasable": true },
                    "maps": { "11": true },
                    "tags": ["Damage"]
                }),
            );
            vi_items_map.insert(
                id.to_string(),
                serde_json::json!({
                    "name": format!("Trang Bị {id}"),
                    "gold": { "total": 2800, "purchasable": true },
                    "maps": { "11": true },
                    "tags": ["Damage"]
                }),
            );
        }

        let champs = parse_ddragon_champions(&champs_en, &champs_vi);
        let items = parse_ddragon_items(
            &Value::Object(HashMap::from([("data".into(), Value::Object(en_items_map))]).into_iter().collect()),
            &Value::Object(HashMap::from([("data".into(), Value::Object(vi_items_map))]).into_iter().collect()),
        );

        let db = CoachDb::open_in_memory();
        let status = db.save_game_db("16.23.1", &champs, &items).expect("save game db");
        assert_eq!(status.version, "16.23.1");
        assert_eq!(status.champions_count, 1);

        let ctx_vi = db.build_match_grounded_context(&["Garen".into()], "vi", false);
        assert!(ctx_vi.contains("Đòn Quyết Định"));
        assert!(ctx_vi.contains("Công Lý Demacia"));
        assert!(ctx_vi.contains("Chùy Phản Kích (3300g)"));

        // Verify valid items canonicalize to Vietnamese and removed/hallucinated "Goredrinker" is filtered out
        let validated = db.validate_and_canonicalize_build_path(
            vec![
                BuildPathItem { name: "Stridebreaker".into(), tag: "Cốt lõi".into() },
                BuildPathItem { name: "Goredrinker".into(), tag: "Hallucinated".into() },
                BuildPathItem { name: "Giày Thép Gai (Plated Steelcaps)".into(), tag: "Giày".into() },
            ],
            "vi",
        );
        assert_eq!(validated.len(), 2);
        assert_eq!(validated[0].name, "Chùy Phản Kích");
        assert_eq!(validated[1].name, "Giày Thép Gai");
    }
}
