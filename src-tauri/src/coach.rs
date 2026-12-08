use crate::capture::{capture_region, CaptureMode};
use crate::events::EventTracker;
use crate::input::{
    now_epoch_ms, should_prompt_for_tab, LiveActionState, TabTrigger,
};
use crate::llm::{
    analyze_vision_stateless, build_strat_prompt, generate_post_match_insight,
    parse_strat_response, MatchConversation, StratLlmPayload,
};
use crate::lol_api::{build_lol_http_client, fetch_live_game, normalize_snapshot};
use crate::models::{
    AppConfig, EngineStatus, LolWindowInfo, MatchSnapshot, MatchSummary, StratCall,
    TimelineCheckpoint, TrackedEvent, UiBootstrapState, VisionInsight,
};
use crate::tts::TtsEngine;
use crate::window_tracker::{
    detect_language_from_items, detect_lol_game_language, detect_lol_window,
    position_overlay_for_lol,
};
use chrono::Local;
use std::collections::HashSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, RwLock};
use tokio::task::JoinHandle;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct StratSignal {
    pub trigger: String,
    pub events: Vec<TrackedEvent>,
}

pub struct SharedCoachState {
    pub config: RwLock<AppConfig>,
    pub status: RwLock<EngineStatus>,
    pub snapshot: RwLock<Option<MatchSnapshot>>,
    pub events: RwLock<Vec<TrackedEvent>>,
    pub strats: RwLock<Vec<StratCall>>,
    pub last_minimap: RwLock<Option<VisionInsight>>,
    pub last_tab: RwLock<Option<VisionInsight>>,
    pub latest_build_hint: RwLock<Option<String>>,
    pub timeline: RwLock<Vec<TimelineCheckpoint>>,
    pub vision_notes: RwLock<Vec<String>>,
    pub last_ended_vision_notes: RwLock<Vec<String>>,
    pub summary: RwLock<Option<MatchSummary>>,
    pub tts: TtsEngine,
    pub overlay_locked: Arc<AtomicBool>,
    pub overlay_manual_show: Arc<AtomicBool>,
    pub overlay_custom_position: Arc<AtomicBool>,
    pub tab_trigger: RwLock<Option<Arc<TabTrigger>>>,
    pub strat_tx: RwLock<Option<mpsc::UnboundedSender<StratSignal>>>,
    pub worker_handles: RwLock<Vec<JoinHandle<()>>>,
}

impl SharedCoachState {
    pub fn new() -> Self {
        let cfg = AppConfig::default();
        let tts = TtsEngine::new(
            cfg.tts_enabled,
            cfg.tts_rate,
            cfg.tts_provider.clone(),
            cfg.tts_language.clone(),
        );
        Self {
            config: RwLock::new(cfg),
            status: RwLock::new(EngineStatus::default()),
            snapshot: RwLock::new(None),
            events: RwLock::new(Vec::new()),
            strats: RwLock::new(Vec::new()),
            last_minimap: RwLock::new(None),
            last_tab: RwLock::new(None),
            latest_build_hint: RwLock::new(None),
            timeline: RwLock::new(Vec::new()),
            vision_notes: RwLock::new(Vec::new()),
            last_ended_vision_notes: RwLock::new(Vec::new()),
            summary: RwLock::new(None),
            tts,
            overlay_locked: Arc::new(AtomicBool::new(true)),
            overlay_manual_show: Arc::new(AtomicBool::new(false)),
            overlay_custom_position: Arc::new(AtomicBool::new(false)),
            tab_trigger: RwLock::new(None),
            strat_tx: RwLock::new(None),
            worker_handles: RwLock::new(Vec::new()),
        }
    }

    pub async fn bootstrap_snapshot(&self) -> UiBootstrapState {
        UiBootstrapState {
            config: self.config.read().await.clone(),
            status: self.status.read().await.clone(),
            snapshot: self.snapshot.read().await.clone(),
            events: self.events.read().await.clone(),
            strats: self.strats.read().await.clone(),
            last_minimap: self.last_minimap.read().await.clone(),
            last_tab: self.last_tab.read().await.clone(),
            latest_build_hint: self.latest_build_hint.read().await.clone(),
            summary: self.summary.read().await.clone(),
        }
    }
}

pub fn build_initial_match_summary(
    last_snap: &MatchSnapshot,
    events: Vec<TrackedEvent>,
    goals: Vec<StratCall>,
    timeline: Vec<TimelineCheckpoint>,
    insight_model: String,
) -> MatchSummary {
    let me = last_snap.me.as_ref();
    let cs = me.map(|m| m.cs).unwrap_or(0);
    let duration_secs = last_snap.game_time_secs;
    let mins = (duration_secs as f64 / 60.0).max(0.1);
    let cs_per_min = ((cs as f64 / mins) * 10.0).round() / 10.0;

    let team_kills: u32 = last_snap.allies.iter().map(|p| p.kills).sum();
    let my_ka = me.map(|m| m.kills + m.assists).unwrap_or(0);
    let kill_participation_pct = if team_kills > 0 {
        ((my_ka as f64 / team_kills as f64) * 100.0).round().min(100.0) as u32
    } else {
        0
    };

    let mut goals_completed = 0usize;
    let mut goals_failed = 0usize;
    let mut goals_pending = 0usize;
    for g in &goals {
        match g.status.as_str() {
            "completed" => goals_completed += 1,
            "failed" => goals_failed += 1,
            _ => goals_pending += 1,
        }
    }

    MatchSummary {
        champion: me.map(|m| m.champion.clone()).unwrap_or_default(),
        in_game_name: me
            .map(|m| m.in_game_name.clone())
            .unwrap_or_else(|| "NamPE15".into()),
        game_mode: last_snap.game_mode.clone(),
        kda: me
            .map(|m| format!("{}/{}/{}", m.kills, m.deaths, m.assists))
            .unwrap_or_else(|| "0/0/0".into()),
        cs,
        cs_per_min,
        final_gold: last_snap.current_gold,
        kill_participation_pct,
        duration: last_snap.game_time.clone(),
        duration_secs,
        my_items: me.map(|m| m.items.clone()).unwrap_or_default(),
        allies: last_snap.allies.clone(),
        enemies: last_snap.enemies.clone(),
        objectives: last_snap.recent_objectives.clone(),
        events,
        goals,
        goals_completed,
        goals_failed,
        goals_pending,
        timeline,
        insight_status: "generating".to_string(),
        insight_model,
        insight_latency_ms: None,
        insight_error: None,
        ai_insight: None,
        markdown: String::new(),
        generated_at: Local::now().format("%H:%M:%S").to_string(),
    }
}

pub async fn run_post_match_insight_task(app: AppHandle, state: Arc<SharedCoachState>) {
    let (model, ui_lang, game_lang_cfg) = {
        let cfg = state.config.read().await;
        (
            cfg.insight_model.clone(),
            cfg.ui_language.clone(),
            cfg.game_language.clone(),
        )
    };
    let detected_game_lang = state.status.read().await.detected_game_language.clone();
    let effective_game_lang = if game_lang_cfg.eq_ignore_ascii_case("auto") {
        detected_game_lang
    } else {
        game_lang_cfg
    };
    let vision_notes = state.last_ended_vision_notes.read().await.clone();

    let summary_snapshot = {
        let mut guard = state.summary.write().await;
        let Some(ref mut s) = *guard else {
            return;
        };
        s.insight_status = "generating".to_string();
        s.insight_model = model.clone();
        s.insight_error = None;
        let clone = s.clone();
        let _ = app.emit("lol:summary", clone.clone());
        clone
    };

    {
        let mut st = state.status.write().await;
        st.agy_busy = true;
        emit_status(&app, &st);
    }

    let result = generate_post_match_insight(
        &model,
        &summary_snapshot,
        &vision_notes,
        &ui_lang,
        &effective_game_lang,
    )
    .await;

    {
        let mut st = state.status.write().await;
        st.agy_busy = false;
        emit_status(&app, &st);
    }

    let vi_tts = state.tts.is_vietnamese();
    match result {
        Ok((ai_insight, md, latency_ms)) => {
            let updated = {
                let mut guard = state.summary.write().await;
                if let Some(ref mut s) = *guard {
                    s.insight_status = "ready".to_string();
                    s.insight_latency_ms = Some(latency_ms);
                    s.insight_error = None;
                    s.ai_insight = ai_insight;
                    s.markdown = md;
                    s.generated_at = Local::now().format("%H:%M:%S").to_string();
                    Some(s.clone())
                } else {
                    None
                }
            };
            if let Some(s) = updated {
                let _ = app.emit("lol:summary", s);
                state.tts.speak_async(
                    if vi_tts {
                        "Phân tích trận đấu đã xong, xem tổng kết"
                    } else {
                        "Post-match insight ready"
                    },
                    true,
                );
            }
        }
        Err(err) => {
            let updated = {
                let mut guard = state.summary.write().await;
                if let Some(ref mut s) = *guard {
                    s.insight_status = "error".to_string();
                    s.insight_error = Some(err);
                    Some(s.clone())
                } else {
                    None
                }
            };
            if let Some(s) = updated {
                let _ = app.emit("lol:summary", s);
            }
        }
    }
}

fn emit_status(app: &AppHandle, status: &EngineStatus) {
    let _ = app.emit("lol:engine_status", status.clone());
}

pub async fn start_coaching(app: AppHandle, state: Arc<SharedCoachState>) -> Result<(), String> {
    {
        let st = state.status.read().await;
        if st.running {
            return Ok(());
        }
    }

    // Do not force-show overlay while idling outside a match; detect initial LoL window & locale
    let (init_win, init_game_lang) = tokio::task::spawn_blocking(|| {
        (detect_lol_window(), detect_lol_game_language())
    })
    .await
    .unwrap_or_else(|_| (LolWindowInfo {
        found: false,
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        window_mode: "unknown".into(),
        is_minimized: false,
    }, "en".into()));

    // Reset per-session logs while preserving config
    {
        let mut st = state.status.write().await;
        st.running = true;
        st.phase = "waiting".to_string();
        st.tab_status = "idle".to_string();
        st.lol_window = Some(init_win);
        st.detected_game_language = init_game_lang;
        st.overlay_locked = state.overlay_locked.load(Ordering::Relaxed);
        st.last_error = None;
        emit_status(&app, &st);
    }

    let (strat_tx, mut strat_rx) = mpsc::unbounded_channel::<StratSignal>();
    *state.strat_tx.write().await = Some(strat_tx.clone());

    let app_tab = app.clone();
    let state_tab = state.clone();
    let (tab_trigger, mut tab_rx, mut action_rx) = TabTrigger::spawn(state.tts.clone(), move |tab_st| {
        let app_c = app_tab.clone();
        let state_c = state_tab.clone();
        let tab_st_owned = tab_st.to_string();
        tokio::spawn(async move {
            let mut st = state_c.status.write().await;
            st.tab_status = tab_st_owned;
            emit_status(&app_c, &st);
        });
    });
    let tab_trigger = Arc::new(tab_trigger);
    tab_trigger.set_vision_enabled(state.config.read().await.vision_enabled);
    *state.tab_trigger.write().await = Some(tab_trigger.clone());

    let (match_end_tx, mut match_end_rx) = mpsc::unbounded_channel::<MatchSnapshot>();

    // ---------- Task 1: LoL API Poller & Event Diff Loop (1s tick) ----------
    let app_api = app.clone();
    let state_api = state.clone();
    let strat_tx_api = strat_tx.clone();
    let tab_trigger_api = tab_trigger.clone();
    let h_api = tokio::spawn(async move {
        let client = build_lol_http_client();
        let mut tracker = EventTracker::new();
        let mut prev_snap: Option<MatchSnapshot> = None;
        let mut last_tab_prompt = Instant::now();
        let mut last_checkpoint_secs: u64 = 0;
        let mut was_in_game = false;
        let mut last_lol_win: Option<LolWindowInfo> = None;
        let mut tick_count: u64 = 0;

        loop {
            if !state_api.status.read().await.running {
                break;
            }

            tick_count += 1;
            let cfg = state_api.config.read().await.clone();
            tab_trigger_api.set_vision_enabled(cfg.vision_enabled);

            // Periodically detect LoL window rect & resolution (plus on first tick)
            let mut lol_win_changed = false;
            if tick_count == 1 || tick_count % 2 == 0 {
                if let Ok(detected) = tokio::task::spawn_blocking(detect_lol_window).await {
                    if last_lol_win.as_ref() != Some(&detected) {
                        lol_win_changed = true;
                    }
                    last_lol_win = Some(detected);
                }
            }

            let raw = fetch_live_game(&client).await;
            let curr = raw
                .as_ref()
                .and_then(|r| normalize_snapshot(r, &cfg.player_name));

            match curr {
                Some(snap) => {
                    let entered_match = !was_in_game;
                    tab_trigger_api.set_in_game(true);
                    if entered_match {
                        was_in_game = true;
                        tracker.reset();
                        tab_trigger_api.reset_capture_history();
                        tab_trigger_api.reset_action_state();
                        state_api.events.write().await.clear();
                        state_api.strats.write().await.clear();
                        state_api.timeline.write().await.clear();
                        state_api.vision_notes.write().await.clear();
                        *state_api.summary.write().await = None;
                        *state_api.last_minimap.write().await = None;
                        *state_api.last_tab.write().await = None;
                        *state_api.latest_build_hint.write().await = None;
                        last_tab_prompt = Instant::now();
                        last_checkpoint_secs = 0;

                        if let Ok(detected) = tokio::task::spawn_blocking(detect_lol_window).await {
                            last_lol_win = Some(detected);
                            lol_win_changed = true;
                        }

                        {
                            let mut st = state_api.status.write().await;
                            st.phase = "in_game".to_string();
                            st.lol_window = last_lol_win.clone();
                            emit_status(&app_api, &st);
                        }
                        let vi_tts = state_api.tts.is_vietnamese();
                        state_api.tts.speak_async(
                            if vi_tts { "Vào trận rồi" } else { "Match started" },
                            true,
                        );
                        let _ = strat_tx_api.send(StratSignal {
                            trigger: "MatchStart".to_string(),
                            events: vec![],
                        });
                    }

                    // Keep overlay auto-positioned to match live LoL window & resolution
                    let overlay_should_sync = cfg.overlay_enabled
                        && (entered_match || lol_win_changed || tick_count % 4 == 0);
                    let mut overlay_vis_state = state_api.status.read().await.overlay_visible;
                    if cfg.overlay_enabled {
                        if let (Some(overlay), Some(ref win_info)) =
                            (app_api.get_webview_window("overlay"), &last_lol_win)
                        {
                            if win_info.found && win_info.is_minimized {
                                let _ = overlay.hide();
                                overlay_vis_state = false;
                            } else if overlay_should_sync {
                                let locked = state_api.overlay_locked.load(Ordering::Relaxed);
                                let custom_pos =
                                    state_api.overlay_custom_position.load(Ordering::Relaxed);
                                position_overlay_for_lol(
                                    &overlay,
                                    win_info,
                                    locked,
                                    custom_pos,
                                    true,
                                );
                                overlay_vis_state = true;
                            }
                        }
                    } else if overlay_vis_state {
                        if let Some(overlay) = app_api.get_webview_window("overlay") {
                            let _ = overlay.hide();
                        }
                        overlay_vis_state = false;
                    }

                    if lol_win_changed
                        || state_api.status.read().await.overlay_visible != overlay_vis_state
                    {
                        let mut st = state_api.status.write().await;
                        st.lol_window = last_lol_win.clone();
                        st.overlay_visible = overlay_vis_state;
                        emit_status(&app_api, &st);
                    }

                    // Auto-detect live in-game item language from Riot Live Client API items
                    let all_items: Vec<_> = snap
                        .allies
                        .iter()
                        .chain(snap.enemies.iter())
                        .flat_map(|p| p.items.iter().cloned())
                        .collect();
                    if let Some(live_lang) = detect_language_from_items(&all_items) {
                        let changed = {
                            let st = state_api.status.read().await;
                            st.detected_game_language != live_lang
                        };
                        if changed {
                            let mut st = state_api.status.write().await;
                            st.detected_game_language = live_lang.to_string();
                            emit_status(&app_api, &st);
                        }
                    }

                    let vision_latest = state_api.last_minimap.read().await.clone();
                    let new_events = tracker.diff(prev_snap.as_ref(), &snap, vision_latest.as_ref());

                    if !new_events.is_empty() {
                        // Immediate local TTS reflex for critical HP / Gold
                        let vi_tts = state_api.tts.is_vietnamese();
                        for ev in &new_events {
                            if ev.kind == "LowHpDanger" {
                                state_api.tts.speak_async(
                                    if vi_tts {
                                        "Máu yếu, biến về ngay"
                                    } else {
                                        "Back off, recall now"
                                    },
                                    true,
                                );
                            } else if ev.kind == "HighGoldRecall" {
                                let gold_msg = if vi_tts {
                                    format!("Về mua đồ, {} vàng", snap.current_gold)
                                } else {
                                    format!("Recall, {} gold", snap.current_gold)
                                };
                                state_api.tts.speak_async(gold_msg, false);
                            }
                            let _ = app_api.emit("lol:event", ev.clone());
                        }

                        {
                            let mut ev_log = state_api.events.write().await;
                            ev_log.extend(new_events.iter().cloned());
                            if ev_log.len() > 200 {
                                let drain = ev_log.len() - 200;
                                ev_log.drain(0..drain);
                            }
                        }

                        if new_events.iter().any(|e| e.urgent_llm) {
                            let _ = strat_tx_api.send(StratSignal {
                                trigger: new_events
                                    .iter()
                                    .map(|e| e.kind.as_str())
                                    .collect::<Vec<_>>()
                                    .join("+"),
                                events: new_events,
                            });
                        }
                    }

                    // Minute-by-minute timeline checkpoint for Post-Match Overview & AI Insight
                    if snap.game_time_secs >= 60
                        && snap.game_time_secs >= last_checkpoint_secs + 60
                    {
                        last_checkpoint_secs = snap.game_time_secs;
                        if let Some(ref me) = snap.me {
                            let cp = TimelineCheckpoint {
                                game_time: snap.game_time.clone(),
                                game_time_secs: snap.game_time_secs,
                                level: me.level,
                                kda: format!("{}/{}/{}", me.kills, me.deaths, me.assists),
                                cs: me.cs,
                                gold: snap.current_gold,
                                hp_pct: snap.hp_pct,
                                items: me.items.iter().map(|i| i.name.clone()).collect(),
                            };
                            let mut tl = state_api.timeline.write().await;
                            tl.push(cp);
                            if tl.len() > 60 {
                                let drain = tl.len() - 60;
                                tl.drain(0..drain);
                            }
                        }
                    }

                    // Prompt TAB ONLY if no recent TAB capture or stale beyond threshold
                    let stale_secs = cfg.tab_prompt_interval_secs.max(45);
                    if cfg.vision_enabled
                        && cfg.tab_prompt_interval_secs > 0
                        && snap.game_time_secs >= 90
                        && should_prompt_for_tab(
                            tab_trigger_api.seconds_since_last_capture(),
                            stale_secs,
                            last_tab_prompt.elapsed().as_secs(),
                        )
                    {
                        last_tab_prompt = Instant::now();
                        if tab_trigger_api.request_tab(&state_api.tts) {
                            let mut st = state_api.status.write().await;
                            st.tab_status = "waiting".to_string();
                            emit_status(&app_api, &st);
                        }
                    }

                    *state_api.snapshot.write().await = Some(snap.clone());
                    let _ = app_api.emit("lol:state", snap.clone());
                    prev_snap = Some(snap);
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                }
                None => {
                    tab_trigger_api.set_in_game(false);
                    if was_in_game {
                        was_in_game = false;
                        tab_trigger_api.disarm();
                        tab_trigger_api.reset_capture_history();
                        tab_trigger_api.reset_action_state();
                        if !state_api.overlay_manual_show.load(Ordering::Relaxed) {
                            if let Some(overlay) = app_api.get_webview_window("overlay") {
                                let _ = overlay.hide();
                            }
                        }
                        if let Some(last_snap) = prev_snap.take() {
                            let _ = match_end_tx.send(last_snap);
                        }
                        let mut st = state_api.status.write().await;
                        st.phase = "ended".to_string();
                        st.tab_status = "idle".to_string();
                        st.lol_window = last_lol_win.clone();
                        if !state_api.overlay_manual_show.load(Ordering::Relaxed) {
                            st.overlay_visible = false;
                        }
                        emit_status(&app_api, &st);
                    } else {
                        let need_phase_upd = {
                            let st = state_api.status.read().await;
                            st.phase != "waiting" && st.phase != "ended"
                        };
                        if need_phase_upd || lol_win_changed {
                            let mut st = state_api.status.write().await;
                            if st.phase != "waiting" && st.phase != "ended" {
                                st.phase = "waiting".to_string();
                            }
                            st.lol_window = last_lol_win.clone();
                            emit_status(&app_api, &st);
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                }
            }
        }
    });

    // ---------- Task 1b: Player Keystroke Action Telemetry & 0ms Recall/Shop Reflex ----------
    let app_act = app.clone();
    let state_act = state.clone();
    let strat_tx_act = strat_tx.clone();
    let h_act = tokio::spawn(async move {
        while let Some(act) = action_rx.recv().await {
            if !state_act.status.read().await.running {
                break;
            }
            let snap_opt = state_act.snapshot.read().await.clone();
            let game_time = snap_opt
                .as_ref()
                .map(|s| s.game_time.as_str())
                .unwrap_or("00:00")
                .to_string();

            let ev = TrackedEvent {
                id: Uuid::new_v4().to_string(),
                game_time: game_time.clone(),
                kind: act.kind.clone(),
                severity: if act.kind == "RecallStarted" || act.kind == "ShopToggled" {
                    "info".to_string()
                } else {
                    "warn".to_string()
                },
                summary: act.detail.clone(),
                urgent_llm: act.urgent_llm,
            };

            let _ = app_act.emit("lol:event", ev.clone());
            {
                let mut ev_log = state_act.events.write().await;
                ev_log.push(ev.clone());
                if ev_log.len() > 200 {
                    let drain = ev_log.len() - 200;
                    ev_log.drain(0..drain);
                }
            }

            if act.kind == "RecallStarted" {
                let vi_tts = state_act.tts.is_vietnamese();
                // Auto-complete any pending recall objective immediately on pressing B
                let updated_sync = {
                    let mut log = state_act.strats.write().await;
                    let mut changed = false;
                    for g in log.iter_mut() {
                        if g.status == "pending" && text_advises_recall(&g.chat, &g.tts) {
                            g.status = "completed".to_string();
                            g.status_reason = Some(if vi_tts {
                                "Đã bấm B biến về".to_string()
                            } else {
                                "Pressed B to recall".to_string()
                            });
                            changed = true;
                        }
                    }
                    if changed {
                        Some(log.clone())
                    } else {
                        None
                    }
                };
                if let Some(synced) = updated_sync {
                    let _ = app_act.emit("lol:strats_sync", synced);
                }

                // 0ms local TTS reflex telling player what item to buy while channeling recall
                if let Some(ref snap) = snap_opt {
                    if snap.current_gold >= 400 {
                        if let Some(ref hint) = *state_act.latest_build_hint.read().await {
                            let item_hint = hint
                                .split(':')
                                .last()
                                .map(str::trim)
                                .unwrap_or(hint.as_str());
                            if !item_hint.is_empty() {
                                let msg = if vi_tts {
                                    format!("Đang biến về, lên {item_hint}")
                                } else {
                                    format!("Recalling, buy {item_hint}")
                                };
                                state_act.tts.speak_async_with_ttl(msg, true, 4000);
                            }
                        }
                    }
                }
            }

            let gold = snap_opt.as_ref().map(|s| s.current_gold).unwrap_or(0);
            if act.kind == "RecallStarted" || (act.kind == "ShopToggled" && gold >= 600) {
                let _ = strat_tx_act.send(StratSignal {
                    trigger: format!("Keystroke{}", act.kind),
                    events: vec![ev],
                });
            }
        }
    });

    // ---------- Task 2: Bottom-Right 1/4 Minimap Vision Worker (Stateless Fast Model) ----------
    let app_vis = app.clone();
    let state_vis = state.clone();
    let strat_tx_vis = strat_tx.clone();
    let h_vis = tokio::spawn(async move {
        loop {
            if !state_vis.status.read().await.running {
                break;
            }
            let cfg = state_vis.config.read().await.clone();
            let snap_opt = state_vis.snapshot.read().await.clone();

            if cfg.vision_enabled {
                if let Some(snap) = snap_opt {
                    if snap.in_game {
                        {
                            let mut st = state_vis.status.write().await;
                            st.vision_busy = true;
                            emit_status(&app_vis, &st);
                        }

                        let cap = tokio::task::spawn_blocking(|| {
                            capture_region(CaptureMode::MinimapQuarter, "minimap_latest.jpg")
                        })
                        .await;

                        if let Ok(Ok(res)) = cap {
                            let enemies_list = snap
                                .enemies
                                .iter()
                                .map(|e| e.champion.as_str())
                                .collect::<Vec<_>>()
                                .join(", ");
                            let ctx = format!(
                                "Time {} | {} HP:{}% Gold:{} | Enemies: [{}]",
                                snap.game_time,
                                snap.me
                                    .as_ref()
                                    .map(|m| m.display_label.as_str())
                                    .unwrap_or("Player"),
                                snap.hp_pct,
                                snap.current_gold,
                                enemies_list
                            );
                            let vis = analyze_vision_stateless(
                                &cfg.vision_model,
                                "minimap",
                                &res.file_path,
                                Some(res.preview_b64),
                                &snap.game_time,
                                &ctx,
                            )
                            .await;

                            if let Ok(insight) = vis {
                                *state_vis.last_minimap.write().await = Some(insight.clone());
                                {
                                    let pos_str = insight
                                        .champions
                                        .iter()
                                        .map(|c| format!("{}:{}", c.champion, c.position))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    let note = format!(
                                        "[{} Minimap] pos=[{}] wave={} opp={} danger={}",
                                        insight.game_time,
                                        pos_str,
                                        insight.wave_state,
                                        insight.opportunity,
                                        insight.danger
                                    );
                                    let mut vn = state_vis.vision_notes.write().await;
                                    vn.push(note);
                                    if vn.len() > 25 {
                                        let drain = vn.len() - 25;
                                        vn.drain(0..drain);
                                    }
                                }
                                let _ = app_vis.emit("lol:vision", insight.clone());

                                let has_opp = !insight.opportunity.is_empty()
                                    && insight.opportunity.to_lowercase() != "none";
                                let has_danger = !insight.danger.is_empty()
                                    && insight.danger.to_lowercase() != "none";
                                if has_opp || has_danger {
                                    let _ = strat_tx_vis.send(StratSignal {
                                        trigger: "MinimapInsight".to_string(),
                                        events: vec![],
                                    });
                                }
                            }
                        }

                        {
                            let mut st = state_vis.status.write().await;
                            st.vision_busy = false;
                            emit_status(&app_vis, &st);
                        }
                    }
                }
            }

            let wait_secs = state_vis.config.read().await.minimap_interval_secs.max(4);
            tokio::time::sleep(Duration::from_secs(wait_secs)).await;
        }
    });

    // ---------- Task 3: TAB Scoreboard Capture Processor (Stateless Fast Model) ----------
    let app_tab_proc = app.clone();
    let state_tab_proc = state.clone();
    let strat_tx_tab = strat_tx.clone();
    let h_tab_proc = tokio::spawn(async move {
        while let Some(tab_ev) = tab_rx.recv().await {
            if !state_tab_proc.status.read().await.running {
                break;
            }
            let cfg = state_tab_proc.config.read().await.clone();
            let snap_opt = state_tab_proc.snapshot.read().await.clone();
            let game_time = snap_opt
                .as_ref()
                .map(|s| s.game_time.as_str())
                .unwrap_or("00:00")
                .to_string();

            let ctx = snap_opt
                .as_ref()
                .and_then(|s| s.me.as_ref())
                .map(|m| format!("Time {game_time} | {}", m.display_label))
                .unwrap_or_else(|| format!("Time {game_time}"));

            if let Ok(insight) = analyze_vision_stateless(
                &cfg.vision_model,
                "tab",
                &tab_ev.capture.file_path,
                Some(tab_ev.capture.preview_b64),
                &game_time,
                &ctx,
            )
            .await
            {
                *state_tab_proc.last_tab.write().await = Some(insight.clone());
                {
                    let note = format!(
                        "[{} TAB] timers={} summary={}",
                        insight.game_time, insight.objective_timers, insight.summary
                    );
                    let mut vn = state_tab_proc.vision_notes.write().await;
                    vn.push(note);
                    if vn.len() > 25 {
                        let drain = vn.len() - 25;
                        vn.drain(0..drain);
                    }
                }
                let has_opp = !insight.opportunity.is_empty()
                    && !insight.opportunity.eq_ignore_ascii_case("none");
                let has_danger = !insight.danger.is_empty()
                    && !insight.danger.eq_ignore_ascii_case("none");
                let _ = app_tab_proc.emit("lol:vision", insight);
                // Trigger immediate strat turn if requested explicitly or critical TAB threat/opportunity found
                if tab_ev.requested || has_opp || has_danger {
                    let _ = strat_tx_tab.send(StratSignal {
                        trigger: if tab_ev.requested {
                            "TabScoreboard".to_string()
                        } else {
                            "TabPassiveInsight".to_string()
                        },
                        events: vec![],
                    });
                }
            }

            let mut st = state_tab_proc.status.write().await;
            st.tab_status = "idle".to_string();
            emit_status(&app_tab_proc, &st);
        }
    });

    // ---------- Task 4: Persistent 1-Conversation-Per-Match Strategy Coordinator ----------
    let app_strat = app.clone();
    let state_strat = state.clone();
    let tab_trigger_strat = tab_trigger.clone();
    let h_strat = tokio::spawn(async move {
        let mut match_conv: Option<MatchConversation> = None;
        let mut saved_cid: Option<String> = None;
        let mut is_first_turn = true;
        let mut last_strat_at = Instant::now();
        let mut goal_seq: u32 = 0;

        loop {
            if !state_strat.status.read().await.running {
                break;
            }

            let periodic_secs = state_strat
                .config
                .read()
                .await
                .periodic_strat_secs
                .max(5);
            let wait_dur = Duration::from_secs(periodic_secs)
                .saturating_sub(last_strat_at.elapsed())
                .max(Duration::from_millis(250));

            let mut pending_trigger: Option<StratSignal> = None;
            let mut ended_snap: Option<MatchSnapshot> = None;

            tokio::select! {
                Some(sig) = strat_rx.recv() => {
                    // Coalesce any burst of signals queued simultaneously
                    let mut merged_events = sig.events;
                    let mut triggers = vec![sig.trigger];
                    while let Ok(more) = strat_rx.try_recv() {
                        triggers.push(more.trigger);
                        merged_events.extend(more.events);
                    }
                    pending_trigger = Some(StratSignal {
                        trigger: triggers.join(" | "),
                        events: merged_events,
                    });
                }
                Some(last_snap) = match_end_rx.recv() => {
                    ended_snap = Some(last_snap);
                }
                _ = tokio::time::sleep(wait_dur) => {
                    if state_strat.snapshot.read().await.is_some() {
                        pending_trigger = Some(StratSignal {
                            trigger: format!("Periodic{}s", periodic_secs),
                            events: vec![],
                        });
                    }
                }
            }

            // Handle End-of-Match: immediately emit Overview & launch Medium-High AI Insight
            if let Some(last_snap) = ended_snap {
                if let Some(overlay) = app_strat.get_webview_window("overlay") {
                    let _ = overlay.hide();
                }
                if let Some(conv) = match_conv.take() {
                    conv.close().await;
                }
                saved_cid = None;
                is_first_turn = true;
                goal_seq = 0;

                let vi_tts = state_strat.tts.is_vietnamese();
                let insight_model = state_strat.config.read().await.insight_model.clone();
                let events_snap = state_strat.events.read().await.clone();
                let goals_snap = state_strat.strats.read().await.clone();
                let timeline_snap = state_strat.timeline.read().await.clone();
                let vision_snap = state_strat.vision_notes.read().await.clone();
                *state_strat.last_ended_vision_notes.write().await = vision_snap;

                let initial_summary = build_initial_match_summary(
                    &last_snap,
                    events_snap,
                    goals_snap,
                    timeline_snap,
                    insight_model,
                );
                *state_strat.summary.write().await = Some(initial_summary.clone());
                let _ = app_strat.emit("lol:summary", initial_summary);
                state_strat.tts.speak_async(
                    if vi_tts {
                        "Hết trận, đang tạo phân tích chuyên sâu"
                    } else {
                        "Match ended, generating analysis"
                    },
                    true,
                );

                let app_ins = app_strat.clone();
                let state_ins = state_strat.clone();
                tokio::spawn(async move {
                    run_post_match_insight_task(app_ins, state_ins).await;
                });
                continue;
            }

            let Some(sig) = pending_trigger else {
                continue;
            };
            let Some(snap) = state_strat.snapshot.read().await.clone() else {
                continue;
            };
            if !snap.in_game {
                continue;
            }

            let cfg = state_strat.config.read().await.clone();

            // Ensure persistent match conversation exists (1 conversation per match)
            if match_conv.is_none() || match_conv.as_ref().map(|c| c.model() != cfg.strat_model).unwrap_or(false) {
                if let Some(old) = match_conv.take() {
                    old.close().await;
                }
                match MatchConversation::spawn(&cfg.strat_model, saved_cid.as_deref()).await {
                    Ok(c) => {
                        saved_cid = c.conversation_id();
                        let mut st = state_strat.status.write().await;
                        st.conversation_id = saved_cid.clone();
                        emit_status(&app_strat, &st);
                        match_conv = Some(c);
                    }
                    Err(e) => {
                        let mut st = state_strat.status.write().await;
                        st.last_error = Some(e);
                        emit_status(&app_strat, &st);
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }
                }
            }

            let minimap = state_strat.last_minimap.read().await.clone();
            let tab = state_strat.last_tab.read().await.clone();
            let tab_age_secs = tab_trigger_strat.seconds_since_last_capture();
            let vi_tts = state_strat.tts.is_vietnamese();
            let now_ms = now_epoch_ms();
            let action_summary = tab_trigger_strat.action_state().summary_line(now_ms);
            let effective_game_lang = if cfg.game_language.eq_ignore_ascii_case("auto") {
                state_strat.status.read().await.detected_game_language.clone()
            } else {
                cfg.game_language.clone()
            };

            // Merge trigger events with rolling recent window (last 20s of game time)
            // so events occurring while the previous LLM turn was in flight are NEVER missed.
            let mut merged_events = sig.events;
            let mut seen_ids: HashSet<String> =
                merged_events.iter().map(|e| e.id.clone()).collect();
            let recent_window = {
                let ev_log = state_strat.events.read().await;
                ev_log
                    .iter()
                    .rev()
                    .take(12)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let mut in_flight_count = 0usize;
            let min_time_secs = snap.game_time_secs.saturating_sub(20);
            for ev in recent_window.into_iter().rev() {
                if !seen_ids.contains(&ev.id) && parse_mmss_secs(&ev.game_time) >= min_time_secs {
                    seen_ids.insert(ev.id.clone());
                    merged_events.push(ev);
                    in_flight_count += 1;
                }
            }
            let latency_note = if in_flight_count > 0 {
                Some(format!(
                    "Included {in_flight_count} recent event(s) from the last 20s window — check PLAYER_ACTIONS & state before advising."
                ))
            } else {
                None
            };

            let active_goals: Vec<StratCall> = {
                let log = state_strat.strats.read().await;
                if log.is_empty() {
                    goal_seq = 0;
                }
                log.iter()
                    .filter(|s| s.status == "pending")
                    .cloned()
                    .collect()
            };
            let prompt_snap = snap.clone();
            let prompt = build_strat_prompt(
                is_first_turn,
                &sig.trigger,
                &snap,
                &merged_events,
                minimap.as_ref(),
                tab.as_ref(),
                tab_age_secs,
                &active_goals,
                action_summary.as_deref(),
                latency_note.as_deref(),
                &cfg.ui_language,
                &effective_game_lang,
                &cfg.tts_language,
            );

            {
                let mut st = state_strat.status.write().await;
                st.agy_busy = true;
                emit_status(&app_strat, &st);
            }

            let turn_res = match match_conv.as_mut() {
                Some(conv) => conv.send_turn(&prompt).await,
                None => Err("Missing conversation".to_string()),
            };

            match turn_res {
                Ok(turn) => {
                    is_first_turn = false;
                    last_strat_at = Instant::now();
                    if turn.conversation_id.is_some() {
                        saved_cid = turn.conversation_id.clone();
                    }

                    let parsed = parse_strat_response(&turn.response, vi_tts);

                    // Reconcile & interpolate LLM advice against LIVE state after turn latency
                    let latest_snap = state_strat
                        .snapshot
                        .read()
                        .await
                        .clone()
                        .unwrap_or_else(|| prompt_snap.clone());
                    let live_actions = tab_trigger_strat.action_state();
                    let reconciled = reconcile_strat_with_live_state(
                        &parsed,
                        &prompt_snap,
                        &latest_snap,
                        &live_actions,
                        now_epoch_ms(),
                        vi_tts,
                    );

                    let urgent_tts =
                        matches!(reconciled.priority.as_str(), "danger" | "opportunity");
                    if !reconciled.suppress_tts && !reconciled.tts.trim().is_empty() {
                        let ttl = if urgent_tts { 4000 } else { 7000 };
                        state_strat
                            .tts
                            .speak_async_with_ttl(reconciled.tts.clone(), urgent_tts, ttl);
                    }

                    if parsed.request_tab && cfg.vision_enabled {
                        let tab_is_fresh = tab_trigger_strat
                            .seconds_since_last_capture()
                            .map(|age| age < 25)
                            .unwrap_or(false);
                        if !tab_is_fresh && tab_trigger_strat.request_tab(&state_strat.tts) {
                            let mut st = state_strat.status.write().await;
                            st.tab_status = "waiting".to_string();
                            emit_status(&app_strat, &st);
                        }
                    }

                    let clean_hint = parsed.build_hint.trim().to_string();
                    let build_hint_opt = if clean_hint.is_empty() {
                        None
                    } else {
                        *state_strat.latest_build_hint.write().await = Some(clean_hint.clone());
                        Some(clean_hint)
                    };

                    goal_seq += 1;
                    let call = StratCall {
                        id: Uuid::new_v4().to_string(),
                        short_id: format!("G{goal_seq}"),
                        importance: reconciled.importance,
                        status: reconciled.initial_status,
                        status_reason: reconciled.status_reason,
                        created_game_secs: latest_snap.game_time_secs,
                        game_time: latest_snap.game_time.clone(),
                        timestamp: Local::now().format("%H:%M:%S").to_string(),
                        trigger: sig.trigger,
                        priority: reconciled.priority,
                        tts: if reconciled.suppress_tts {
                            String::new()
                        } else {
                            reconciled.tts
                        },
                        chat: reconciled.chat,
                        build_hint: build_hint_opt,
                        is_macro: parsed.is_macro,
                        latency_ms: turn.latency_ms,
                        conversation_id: saved_cid.clone(),
                    };

                    {
                        let mut st = state_strat.status.write().await;
                        st.agy_busy = false;
                        st.conversation_id = saved_cid.clone();
                        st.last_error = None;
                        emit_status(&app_strat, &st);
                    }

                    let synced_list = {
                        let mut log = state_strat.strats.write().await;
                        for upd in &parsed.goal_updates {
                            if let Some(target) = log
                                .iter_mut()
                                .find(|g| g.short_id.eq_ignore_ascii_case(&upd.id) || g.id == upd.id)
                            {
                                target.status = upd.status.clone();
                                target.status_reason = if upd.reason.is_empty() {
                                    None
                                } else {
                                    Some(upd.reason.clone())
                                };
                            }
                        }
                        if reconciled.mark_pending_recalls_done {
                            for g in log.iter_mut() {
                                if g.status == "pending" && text_advises_recall(&g.chat, &g.tts) {
                                    g.status = "completed".to_string();
                                    g.status_reason = Some(if vi_tts {
                                        "Đã biến về thành công".to_string()
                                    } else {
                                        "Recall completed".to_string()
                                    });
                                }
                            }
                        }
                        log.insert(0, call.clone());
                        if log.len() > 60 {
                            let mut pending_first: Vec<StratCall> =
                                log.iter().filter(|g| g.status == "pending").cloned().collect();
                            let others: Vec<StratCall> =
                                log.iter().filter(|g| g.status != "pending").cloned().collect();
                            pending_first.extend(others);
                            pending_first.truncate(60);
                            *log = pending_first;
                        }
                        log.clone()
                    };
                    let _ = app_strat.emit("lol:strat", call);
                    let _ = app_strat.emit("lol:strats_sync", synced_list);
                }
                Err(e) => {
                    // Respawn cleanly on next turn using saved conversation_id
                    if let Some(broken) = match_conv.take() {
                        broken.close().await;
                    }
                    let mut st = state_strat.status.write().await;
                    st.agy_busy = false;
                    st.last_error = Some(e);
                    emit_status(&app_strat, &st);
                }
            }
        }

        if let Some(conv) = match_conv.take() {
            conv.close().await;
        }
    });

    *state.worker_handles.write().await = vec![h_api, h_act, h_vis, h_tab_proc, h_strat];
    Ok(())
}

fn parse_mmss_secs(mmss: &str) -> u64 {
    let mut parts = mmss.split(':');
    let m = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let s = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    m * 60 + s
}

pub fn text_advises_recall(chat: &str, tts: &str) -> bool {
    let combined = format!("{} {}", chat.to_lowercase(), tts.to_lowercase());
    ["biến về", "về nhà", "về mua", "recall", "reset base", "back to base"]
        .iter()
        .any(|kw| combined.contains(kw))
}

fn text_advises_fight_or_dive(chat: &str, tts: &str) -> bool {
    let combined = format!("{} {}", chat.to_lowercase(), tts.to_lowercase());
    ["dive", "băng trụ", "all-in", "đánh luôn", "đánh tiếp", "kill ", "fight "]
        .iter()
        .any(|kw| combined.contains(kw))
}

#[derive(Debug, Clone)]
pub struct ReconciledStrat {
    pub priority: String,
    pub importance: u8,
    pub tts: String,
    pub chat: String,
    pub suppress_tts: bool,
    pub initial_status: String,
    pub status_reason: Option<String>,
    pub mark_pending_recalls_done: bool,
}

/// Interpolates & corrects an LLM response against live game telemetry captured while the LLM was in flight.
pub fn reconcile_strat_with_live_state(
    parsed: &StratLlmPayload,
    prompt_snap: &MatchSnapshot,
    latest_snap: &MatchSnapshot,
    live_actions: &LiveActionState,
    now_ms: u64,
    vi_tts: bool,
) -> ReconciledStrat {
    let mut out = ReconciledStrat {
        priority: parsed.priority.clone(),
        importance: parsed.importance,
        tts: parsed.tts.clone(),
        chat: parsed.chat.clone(),
        suppress_tts: false,
        initial_status: "pending".to_string(),
        status_reason: None,
        mark_pending_recalls_done: false,
    };

    let prompt_dead = prompt_snap.me.as_ref().map(|m| m.is_dead).unwrap_or(false);
    let latest_dead = latest_snap.me.as_ref().map(|m| m.is_dead).unwrap_or(false);

    // 1. Player died while LLM turn was in flight -> suppress stale live action, interpolate shop/respawn advice
    if !prompt_dead && latest_dead {
        let item = parsed
            .build_hint
            .split(':')
            .last()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        out.initial_status = "failed".to_string();
        out.status_reason = Some(if vi_tts {
            "Đã nằm xuống trong lúc xử lý".to_string()
        } else {
            "Died while turn was in flight".to_string()
        });
        if let Some(it) = item {
            out.tts = if vi_tts {
                format!("Chờ hồi sinh, lên {it}")
            } else {
                format!("Dead, buy {it}")
            };
        } else {
            out.suppress_tts = true;
        }
        return out;
    }

    // 2. Player already pressed B (recalling) OR returned to fountain (HP jumped to full) while LLM advised recalling
    let back_at_fountain = !latest_dead
        && prompt_snap.hp_pct <= 75
        && latest_snap.hp_pct >= 95;
    let recalling_now = !latest_dead && live_actions.is_recalling_recently(now_ms, 10_000);
    if (recalling_now || back_at_fountain) && text_advises_recall(&parsed.chat, &parsed.tts) {
        out.mark_pending_recalls_done = true;
        out.initial_status = "completed".to_string();
        out.status_reason = Some(if back_at_fountain {
            if vi_tts {
                "Đã biến về bệ đá cổ".to_string()
            } else {
                "Returned to fountain".to_string()
            }
        } else if vi_tts {
            "Đang biến về (đã bấm B)".to_string()
        } else {
            "Already recalling (B)".to_string()
        });
        let item = parsed
            .build_hint
            .split(':')
            .last()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(it) = item {
            out.tts = if vi_tts {
                format!("Mua {it} rồi ra đường")
            } else {
                format!("Buy {it} and push")
            };
        } else {
            out.suppress_tts = true;
        }
        return out;
    }

    // 3. Player HP plummeted during LLM latency while LLM gave aggressive callout -> override to survival
    if !latest_dead
        && prompt_snap.hp_pct > 35
        && latest_snap.hp_pct <= 28
        && (parsed.priority == "opportunity" || text_advises_fight_or_dive(&parsed.chat, &parsed.tts))
    {
        out.priority = "danger".to_string();
        out.importance = 5;
        out.tts = if vi_tts {
            "Máu yếu rồi, lùi ngay!".to_string()
        } else {
            "Low HP now, back off!".to_string()
        };
        out.chat = format!(
            "[{}] {}",
            if vi_tts { "Hiệu chỉnh HP thấp" } else { "Low HP override" },
            out.chat
        );
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ItemSnapshot, PlayerSnapshot};

    fn mk_snap(hp_pct: u32, dead: bool) -> MatchSnapshot {
        let me = PlayerSnapshot {
            in_game_name: "NamPE15".into(),
            champion: "Garen".into(),
            display_label: "Garen (NamPE15)".into(),
            team: "ORDER".into(),
            is_ally: true,
            is_me: true,
            position: "TOP".into(),
            level: 7,
            kills: 2,
            deaths: if dead { 1 } else { 0 },
            assists: 1,
            cs: 55,
            is_dead: dead,
            respawn_secs: if dead { 15 } else { 0 },
            items: vec![ItemSnapshot {
                id: 3006,
                name: "Berserker's Greaves".into(),
            }],
        };
        MatchSnapshot {
            in_game: true,
            game_time_secs: 420,
            game_time: "07:00".into(),
            game_mode: "SWIFTPLAY".into(),
            me: Some(me.clone()),
            current_hp: hp_pct * 10,
            max_hp: 1000,
            hp_pct,
            current_gold: 1350,
            allies: vec![me],
            enemies: vec![],
            recent_objectives: vec![],
        }
    }

    #[test]
    fn test_reconcile_recall_pressed_during_llm_latency() {
        let prompt_snap = mk_snap(32, false);
        let latest_snap = mk_snap(30, false);
        let actions = LiveActionState {
            last_recall_ms: Some(100_000),
            ..Default::default()
        };
        let parsed = StratLlmPayload {
            priority: "warn".into(),
            importance: 3,
            tts: "Biến về ngay".into(),
            chat: "Máu thấp, biến về mua đồ".into(),
            build_hint: "Recommended -> Mobility: Stridebreaker".into(),
            is_macro: false,
            request_tab: false,
            goal_updates: vec![],
        };
        let rec = reconcile_strat_with_live_state(
            &parsed,
            &prompt_snap,
            &latest_snap,
            &actions,
            102_000,
            true,
        );
        assert_eq!(rec.initial_status, "completed");
        assert!(rec.mark_pending_recalls_done);
        assert_eq!(rec.tts, "Mua Stridebreaker rồi ra đường");
    }

    #[test]
    fn test_reconcile_died_and_hp_drop_during_llm_latency() {
        let prompt_snap = mk_snap(60, false);
        let dead_snap = mk_snap(0, true);
        let parsed = StratLlmPayload {
            priority: "opportunity".into(),
            importance: 4,
            tts: "Băng trụ ngay".into(),
            chat: "Băng trụ Rumble".into(),
            build_hint: String::new(),
            is_macro: false,
            request_tab: false,
            goal_updates: vec![],
        };
        let rec_dead = reconcile_strat_with_live_state(
            &parsed,
            &prompt_snap,
            &dead_snap,
            &LiveActionState::default(),
            100_000,
            true,
        );
        assert_eq!(rec_dead.initial_status, "failed");
        assert!(rec_dead.suppress_tts);

        let low_hp_snap = mk_snap(20, false);
        let rec_low = reconcile_strat_with_live_state(
            &parsed,
            &prompt_snap,
            &low_hp_snap,
            &LiveActionState::default(),
            100_000,
            true,
        );
        assert_eq!(rec_low.priority, "danger");
        assert_eq!(rec_low.importance, 5);
        assert_eq!(rec_low.tts, "Máu yếu rồi, lùi ngay!");
    }
}

pub async fn stop_coaching(app: AppHandle, state: Arc<SharedCoachState>) {
    state.overlay_manual_show.store(false, Ordering::Relaxed);
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    {
        let mut st = state.status.write().await;
        st.running = false;
        st.phase = "idle".to_string();
        st.agy_busy = false;
        st.vision_busy = false;
        st.tab_status = "idle".to_string();
        st.overlay_visible = false;
        emit_status(&app, &st);
    }
    if let Some(ref tt) = *state.tab_trigger.read().await {
        tt.disarm();
    }
    *state.strat_tx.write().await = None;
    let handles = std::mem::take(&mut *state.worker_handles.write().await);
    for h in handles {
        h.abort();
    }
}
