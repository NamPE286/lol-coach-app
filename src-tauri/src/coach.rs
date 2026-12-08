use crate::capture::{capture_region, CaptureMode};
use crate::events::EventTracker;
use crate::input::{
    now_epoch_ms, should_prompt_for_tab, LiveActionState, TabTrigger,
};
use crate::lcu::{discover_lockfile, LcuClient};
use crate::llm::{
    analyze_champ_select_stateless, analyze_vision_stateless, answer_voice_out_of_game,
    build_strat_prompt, generate_post_match_insight, parse_strat_response_ex,
    MatchConversation, StratLlmPayload,
};
use crate::lol_api::{build_lol_http_client, fetch_live_game, normalize_snapshot};
use crate::models::{
    AgyModelOption, AppConfig, BuildPathItem, ChampSelectAdvice, ChampSelectSnapshot, EngineStatus,
    LolWindowInfo, MatchSnapshot, MatchSummary, StratCall, TimelineCheckpoint, TrackedEvent,
    UiBootstrapState, VisionInsight,
};
use crate::tts::TtsEngine;
use crate::voice;
use crate::window_tracker::{
    apply_overlay_win32_style, detect_language_from_items, detect_lol_game_language,
    detect_lol_window, position_overlay_for_lol,
};
use chrono::Local;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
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
    pub voice_audio_path: Option<PathBuf>,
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
    pub build_path: RwLock<Vec<BuildPathItem>>,
    pub champ_select: RwLock<Option<ChampSelectSnapshot>>,
    pub champ_select_advice: RwLock<Option<ChampSelectAdvice>>,
    pub timeline: RwLock<Vec<TimelineCheckpoint>>,
    pub vision_notes: RwLock<Vec<String>>,
    pub last_ended_vision_notes: RwLock<Vec<String>>,
    pub summary: RwLock<Option<MatchSummary>>,
    pub tts: TtsEngine,
    pub overlay_locked: Arc<AtomicBool>,
    pub overlay_manual_show: Arc<AtomicBool>,
    pub overlay_custom_position: Arc<AtomicBool>,
    pub overlay_peek_until_ms: Arc<AtomicU64>,
    pub loading_prep_done: Arc<AtomicBool>,
    pub prepped_fountain_tts: RwLock<Option<String>>,
    pub cached_agy_models: RwLock<Vec<AgyModelOption>>,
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
            build_path: RwLock::new(Vec::new()),
            champ_select: RwLock::new(None),
            champ_select_advice: RwLock::new(None),
            timeline: RwLock::new(Vec::new()),
            vision_notes: RwLock::new(Vec::new()),
            last_ended_vision_notes: RwLock::new(Vec::new()),
            summary: RwLock::new(None),
            tts,
            overlay_locked: Arc::new(AtomicBool::new(true)),
            overlay_manual_show: Arc::new(AtomicBool::new(false)),
            overlay_custom_position: Arc::new(AtomicBool::new(false)),
            overlay_peek_until_ms: Arc::new(AtomicU64::new(0)),
            loading_prep_done: Arc::new(AtomicBool::new(false)),
            prepped_fountain_tts: RwLock::new(None),
            cached_agy_models: RwLock::new(Vec::new()),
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
            build_path: self.build_path.read().await.clone(),
            champ_select: self.champ_select.read().await.clone(),
            champ_select_advice: self.champ_select_advice.read().await.clone(),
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

pub fn compute_overlay_should_show(
    overlay_enabled: bool,
    locked: bool,
    manual_show: bool,
    in_game: bool,
    lol_minimized: bool,
    tab_held: bool,
    peek_active: bool,
) -> bool {
    if !locked || manual_show {
        return true;
    }
    overlay_enabled && in_game && !lol_minimized && (tab_held || peek_active)
}

fn emit_status(app: &AppHandle, status: &EngineStatus) {
    let _ = app.emit("lol:engine_status", status.clone());
}

async fn trigger_overlay_peek(
    app: &AppHandle,
    state: &Arc<SharedCoachState>,
    tab_trigger: &Arc<TabTrigger>,
    peek_ms: u64,
) {
    let cfg = state.config.read().await.clone();
    if !cfg.overlay_enabled || !cfg.overlay_peek_on_new_quest {
        return;
    }

    let expires_at = now_epoch_ms() + peek_ms;
    state
        .overlay_peek_until_ms
        .store(expires_at, Ordering::Relaxed);

    let locked = state.overlay_locked.load(Ordering::Relaxed);
    let custom_pos = state.overlay_custom_position.load(Ordering::Relaxed);
    let lol_win = state.status.read().await.lol_window.clone();
    let lol_minimized = lol_win
        .as_ref()
        .map(|w| w.found && w.is_minimized)
        .unwrap_or(false);
    if !lol_minimized {
        if let Some(overlay) = app.get_webview_window("overlay") {
            if let Some(ref w) = lol_win {
                position_overlay_for_lol(&overlay, w, locked, custom_pos, true);
            } else {
                apply_overlay_win32_style(&overlay, locked, true);
            }
        }
        let mut st = state.status.write().await;
        if !st.overlay_visible {
            st.overlay_visible = true;
            emit_status(app, &st);
        }
    }

    let app_peek = app.clone();
    let state_peek = state.clone();
    let tt_peek = tab_trigger.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(peek_ms + 60)).await;
        if !state_peek.status.read().await.running {
            return;
        }
        let peek_active =
            now_epoch_ms() < state_peek.overlay_peek_until_ms.load(Ordering::Relaxed);
        let cfg_now = state_peek.config.read().await.clone();
        let locked = state_peek.overlay_locked.load(Ordering::Relaxed);
        let manual_show = state_peek.overlay_manual_show.load(Ordering::Relaxed);
        let tab_held = tt_peek.is_tab_held();
        let (in_game, lol_minimized) = {
            let st = state_peek.status.read().await;
            (
                st.phase == "in_game",
                st.lol_window
                    .as_ref()
                    .map(|w| w.found && w.is_minimized)
                    .unwrap_or(false),
            )
        };
        let should_show = compute_overlay_should_show(
            cfg_now.overlay_enabled,
            locked,
            manual_show,
            in_game,
            lol_minimized,
            tab_held,
            peek_active && cfg_now.overlay_peek_on_new_quest,
        );
        if !should_show {
            if let Some(overlay) = app_peek.get_webview_window("overlay") {
                let _ = overlay.hide();
            }
            let mut st = state_peek.status.write().await;
            if st.overlay_visible {
                st.overlay_visible = false;
                emit_status(&app_peek, &st);
            }
        }
    });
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
    let (tab_trigger, mut tab_rx, mut action_rx, mut tab_held_rx, mut ptt_rx) =
        TabTrigger::spawn(state.tts.clone(), move |tab_st| {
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
    {
        let init_cfg = state.config.read().await.clone();
        tab_trigger.set_vision_enabled(init_cfg.vision_enabled);
        tab_trigger.set_voice_config(init_cfg.voice_enabled, &init_cfg.voice_ptt_key);
    }
    *state.tab_trigger.write().await = Some(tab_trigger.clone());

    let (match_end_tx, mut match_end_rx) = mpsc::unbounded_channel::<MatchSnapshot>();

    // ---------- Task 1: LoL API Poller & Event Diff Loop (1s tick) ----------
    let app_api = app.clone();
    let state_api = state.clone();
    let strat_tx_api = strat_tx.clone();
    let tab_trigger_api = tab_trigger.clone();
    let h_api = tokio::spawn(async move {
        let client = build_lol_http_client();
        let mut lcu = LcuClient::new();
        let mut tracker = EventTracker::new();
        let mut prev_snap: Option<MatchSnapshot> = None;
        let mut last_tab_prompt = Instant::now();
        let mut last_checkpoint_secs: u64 = 0;
        let mut was_in_game = false;
        let mut last_lol_win: Option<LolWindowInfo> = None;
        let mut tick_count: u64 = 0;
        let mut last_draft_fp = String::new();
        let mut last_draft_llm_at = Instant::now() - Duration::from_secs(10);
        let draft_busy = Arc::new(AtomicBool::new(false));
        let mut prepped_loading_game_id: Option<u64> = None;

        loop {
            if !state_api.status.read().await.running {
                break;
            }

            tick_count += 1;
            let cfg = state_api.config.read().await.clone();
            tab_trigger_api.set_vision_enabled(cfg.vision_enabled);
            tab_trigger_api.set_voice_config(cfg.voice_enabled, &cfg.voice_ptt_key);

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
                    // Store live snapshot BEFORE emitting MatchStart so Task 4 sees it immediately
                    *state_api.snapshot.write().await = Some(snap.clone());
                    let _ = app_api.emit("lol:state", snap.clone());

                    let entered_match = !was_in_game;
                    tab_trigger_api.set_in_game(true);
                    if entered_match {
                        was_in_game = true;
                        let already_prepped =
                            state_api.loading_prep_done.swap(false, Ordering::SeqCst);
                        let loading_in_flight = prepped_loading_game_id.is_some();
                        prepped_loading_game_id = None;
                        last_draft_fp.clear();
                        *state_api.champ_select.write().await = None;
                        *state_api.champ_select_advice.write().await = None;
                        let _ = app_api.emit("lol:champ_select", None::<ChampSelectSnapshot>);
                        let _ = app_api.emit("lol:champ_select_advice", None::<ChampSelectAdvice>);

                        tracker.reset();
                        tab_trigger_api.reset_capture_history();
                        tab_trigger_api.reset_action_state();
                        state_api.events.write().await.clear();
                        state_api.timeline.write().await.clear();
                        state_api.vision_notes.write().await.clear();
                        *state_api.summary.write().await = None;
                        *state_api.last_minimap.write().await = None;
                        *state_api.last_tab.write().await = None;
                        last_tab_prompt = Instant::now();
                        last_checkpoint_secs = 0;

                        if !already_prepped && !loading_in_flight {
                            state_api.strats.write().await.clear();
                            *state_api.latest_build_hint.write().await = None;
                            state_api.build_path.write().await.clear();
                            *state_api.prepped_fountain_tts.write().await = None;
                            state_api.overlay_peek_until_ms.store(0, Ordering::Relaxed);
                            let _ = app_api.emit("lol:build_path", Vec::<BuildPathItem>::new());
                        }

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
                        if already_prepped {
                            let prep_tts = state_api
                                .prepped_fountain_tts
                                .write()
                                .await
                                .take()
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| {
                                    if vi_tts {
                                        "Vào trận rồi, kiểm tra đồ khởi đầu ngay".to_string()
                                    } else {
                                        "Match started, check starter build".to_string()
                                    }
                                });
                            state_api.tts.speak_async_with_ttl(prep_tts, true, 12_000);
                            trigger_overlay_peek(&app_api, &state_api, &tab_trigger_api, 9_000)
                                .await;
                        } else if !loading_in_flight {
                            state_api.tts.speak_async(
                                if vi_tts { "Vào trận rồi" } else { "Match started" },
                                true,
                            );
                            let _ = strat_tx_api.send(StratSignal {
                                trigger: "MatchStart".to_string(),
                                events: vec![],
                                voice_audio_path: None,
                            });
                        }
                    }

                    // Pre-position overlay silently for TAB-safe left gutter, and show ONLY when TAB is held, peaking new quest, or unlocked/pinned
                    let locked = state_api.overlay_locked.load(Ordering::Relaxed);
                    let manual_show = state_api.overlay_manual_show.load(Ordering::Relaxed);
                    let custom_pos = state_api.overlay_custom_position.load(Ordering::Relaxed);
                    let tab_held = tab_trigger_api.is_tab_held();
                    let peek_active = cfg.overlay_peek_on_new_quest
                        && now_epoch_ms() < state_api.overlay_peek_until_ms.load(Ordering::Relaxed);
                    let lol_minimized = last_lol_win
                        .as_ref()
                        .map(|w| w.found && w.is_minimized)
                        .unwrap_or(false);
                    let should_show = compute_overlay_should_show(
                        cfg.overlay_enabled,
                        locked,
                        manual_show,
                        true,
                        lol_minimized,
                        tab_held,
                        peek_active,
                    );
                    let mut overlay_vis_state = state_api.status.read().await.overlay_visible;
                    if let Some(overlay) = app_api.get_webview_window("overlay") {
                        if let Some(ref win_info) = last_lol_win {
                            if entered_match || lol_win_changed || (should_show && tick_count % 4 == 0)
                            {
                                position_overlay_for_lol(
                                    &overlay,
                                    win_info,
                                    locked,
                                    custom_pos,
                                    should_show,
                                );
                            }
                        }
                        if !should_show && overlay_vis_state {
                            let _ = overlay.hide();
                            overlay_vis_state = false;
                        } else if should_show && !overlay_vis_state {
                            if last_lol_win.is_none() {
                                apply_overlay_win32_style(&overlay, locked, true);
                            }
                            overlay_vis_state = true;
                        } else if !should_show {
                            overlay_vis_state = false;
                        }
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
                                voice_audio_path: None,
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

                    prev_snap = Some(snap);
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                }
                None => {
                    tab_trigger_api.set_in_game(false);
                    if was_in_game {
                        was_in_game = false;
                        prepped_loading_game_id = None;
                        state_api.loading_prep_done.store(false, Ordering::Relaxed);
                        *state_api.prepped_fountain_tts.write().await = None;
                        *state_api.snapshot.write().await = None;
                        tab_trigger_api.disarm();
                        tab_trigger_api.reset_capture_history();
                        tab_trigger_api.reset_action_state();
                        state_api.overlay_peek_until_ms.store(0, Ordering::Relaxed);
                        let locked = state_api.overlay_locked.load(Ordering::Relaxed);
                        let manual_show = state_api.overlay_manual_show.load(Ordering::Relaxed);
                        if locked && !manual_show {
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
                        if locked && !manual_show {
                            st.overlay_visible = false;
                        }
                        emit_status(&app_api, &st);
                    } else {
                        // Poll League Client API (LCU lockfile) for Ban/Pick & Loading Screen detection
                        let mut handled_lcu = false;
                        if let Some(creds) = tokio::task::spawn_blocking(discover_lockfile)
                            .await
                            .ok()
                            .flatten()
                        {
                            if let Some(lcu_phase) = lcu.fetch_gameflow_phase(&creds).await {
                                if lcu_phase == "ChampSelect" {
                                    handled_lcu = true;
                                    prepped_loading_game_id = None;
                                    state_api.loading_prep_done.store(false, Ordering::Relaxed);
                                    if let Some(cs) = lcu.fetch_champ_select(&creds).await {
                                        let fp = cs.state_fingerprint.clone();
                                        let my_turn = cs.my_turn.clone();
                                        *state_api.champ_select.write().await = Some(cs.clone());
                                        let _ = app_api.emit("lol:champ_select", Some(cs.clone()));

                                        {
                                            let mut st = state_api.status.write().await;
                                            st.phase = "champ_select".to_string();
                                            st.lol_window = last_lol_win.clone();
                                            emit_status(&app_api, &st);
                                        }

                                        let should_query = fp != last_draft_fp
                                            && !draft_busy.load(Ordering::Relaxed)
                                            && (my_turn != "none"
                                                || last_draft_llm_at.elapsed()
                                                    >= Duration::from_secs(3));
                                        if should_query {
                                            last_draft_fp = fp;
                                            last_draft_llm_at = Instant::now();
                                            draft_busy.store(true, Ordering::Relaxed);
                                            let app_cs = app_api.clone();
                                            let state_cs = state_api.clone();
                                            let busy_cs = draft_busy.clone();
                                            let cfg_cs = cfg.clone();
                                            tokio::spawn(async move {
                                                let effective_game_lang = if cfg_cs
                                                    .game_language
                                                    .eq_ignore_ascii_case("auto")
                                                {
                                                    state_cs
                                                        .status
                                                        .read()
                                                        .await
                                                        .detected_game_language
                                                        .clone()
                                                } else {
                                                    cfg_cs.game_language.clone()
                                                };
                                                if let Ok(adv) = analyze_champ_select_stateless(
                                                    &cfg_cs.champ_select_model,
                                                    &cs,
                                                    &cfg_cs.ui_language,
                                                    &effective_game_lang,
                                                    &cfg_cs.tts_language,
                                                )
                                                .await
                                                {
                                                    let still_in_cs = state_cs
                                                        .status
                                                        .read()
                                                        .await
                                                        .phase
                                                        == "champ_select";
                                                    if still_in_cs {
                                                        if !adv.tts.trim().is_empty() {
                                                            state_cs.tts.speak_async_with_ttl(
                                                                adv.tts.clone(),
                                                                cs.my_turn != "none",
                                                                8_000,
                                                            );
                                                        }
                                                        *state_cs
                                                            .champ_select_advice
                                                            .write()
                                                            .await = Some(adv.clone());
                                                        let _ = app_cs.emit(
                                                            "lol:champ_select_advice",
                                                            Some(adv),
                                                        );
                                                    }
                                                }
                                                busy_cs.store(false, Ordering::Relaxed);
                                            });
                                        }
                                    }
                                } else if lcu_phase == "InProgress" {
                                    handled_lcu = true;
                                    if state_api.champ_select.read().await.is_some() {
                                        last_draft_fp.clear();
                                        *state_api.champ_select.write().await = None;
                                        *state_api.champ_select_advice.write().await = None;
                                        let _ = app_api
                                            .emit("lol:champ_select", None::<ChampSelectSnapshot>);
                                        let _ = app_api.emit(
                                            "lol:champ_select_advice",
                                            None::<ChampSelectAdvice>,
                                        );
                                    }
                                    if let Some((gid, loading_snap)) =
                                        lcu.fetch_loading_snapshot(&creds, &cfg.player_name).await
                                    {
                                        *state_api.snapshot.write().await =
                                            Some(loading_snap.clone());
                                        let _ = app_api.emit("lol:state", loading_snap.clone());
                                        {
                                            let mut st = state_api.status.write().await;
                                            if st.phase != "loading" || lol_win_changed {
                                                st.phase = "loading".to_string();
                                                st.lol_window = last_lol_win.clone();
                                                emit_status(&app_api, &st);
                                            }
                                        }
                                        if prepped_loading_game_id != Some(gid) {
                                            prepped_loading_game_id = Some(gid);
                                            state_api
                                                .loading_prep_done
                                                .store(false, Ordering::Relaxed);
                                            *state_api.prepped_fountain_tts.write().await = None;
                                            state_api.events.write().await.clear();
                                            state_api.strats.write().await.clear();
                                            state_api.timeline.write().await.clear();
                                            state_api.vision_notes.write().await.clear();
                                            *state_api.summary.write().await = None;
                                            *state_api.last_minimap.write().await = None;
                                            *state_api.last_tab.write().await = None;
                                            *state_api.latest_build_hint.write().await = None;
                                            state_api.build_path.write().await.clear();
                                            let _ = app_api
                                                .emit("lol:build_path", Vec::<BuildPathItem>::new());
                                            let _ = app_api
                                                .emit("lol:strats_sync", Vec::<StratCall>::new());

                                            let vi_tts = state_api.tts.is_vietnamese();
                                            state_api.tts.speak_async(
                                                if vi_tts {
                                                    "Đang tải trận, đang chuẩn bị chiến thuật và đồ"
                                                } else {
                                                    "Loading match, prepping strategy and build"
                                                },
                                                true,
                                            );
                                            let _ = strat_tx_api.send(StratSignal {
                                                trigger: "LoadingScreenPrep".to_string(),
                                                events: vec![],
                                                voice_audio_path: None,
                                            });
                                        }
                                    }
                                }
                            }
                        }

                        if !handled_lcu {
                            if state_api.champ_select.read().await.is_some() {
                                last_draft_fp.clear();
                                *state_api.champ_select.write().await = None;
                                *state_api.champ_select_advice.write().await = None;
                                let _ = app_api
                                    .emit("lol:champ_select", None::<ChampSelectSnapshot>);
                                let _ = app_api
                                    .emit("lol:champ_select_advice", None::<ChampSelectAdvice>);
                            }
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
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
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
                    voice_audio_path: None,
                });
            }
        }
    });

    // ---------- Task 1c: TAB-Held Overlay Visibility Controller ----------
    let app_tab_ov = app.clone();
    let state_tab_ov = state.clone();
    let h_tab_overlay = tokio::spawn(async move {
        while let Some(held) = tab_held_rx.recv().await {
            if !state_tab_ov.status.read().await.running {
                break;
            }
            let cfg_tab_ov = state_tab_ov.config.read().await.clone();
            let overlay_enabled = cfg_tab_ov.overlay_enabled;
            let locked = state_tab_ov.overlay_locked.load(Ordering::Relaxed);
            let manual_show = state_tab_ov.overlay_manual_show.load(Ordering::Relaxed);
            let custom_pos = state_tab_ov.overlay_custom_position.load(Ordering::Relaxed);
            let (in_game, lol_win) = {
                let st = state_tab_ov.status.read().await;
                (st.phase == "in_game", st.lol_window.clone())
            };
            let lol_minimized = lol_win
                .as_ref()
                .map(|w| w.found && w.is_minimized)
                .unwrap_or(false);
            let peek_active = cfg_tab_ov.overlay_peek_on_new_quest
                && now_epoch_ms() < state_tab_ov.overlay_peek_until_ms.load(Ordering::Relaxed);
            let should_show = compute_overlay_should_show(
                overlay_enabled,
                locked,
                manual_show,
                in_game,
                lol_minimized,
                held,
                peek_active,
            );
            if let Some(overlay) = app_tab_ov.get_webview_window("overlay") {
                if should_show {
                    if let Some(ref w) = lol_win {
                        position_overlay_for_lol(&overlay, w, locked, custom_pos, true);
                    } else {
                        apply_overlay_win32_style(&overlay, locked, true);
                    }
                } else {
                    let _ = overlay.hide();
                }
            }
            let mut st = state_tab_ov.status.write().await;
            if st.overlay_visible != should_show {
                st.overlay_visible = should_show;
                emit_status(&app_tab_ov, &st);
            }
        }
    });

    // ---------- Task 1d: Push-to-Talk Voice Chat Worker ----------
    let app_voice = app.clone();
    let state_voice = state.clone();
    let strat_tx_voice = strat_tx.clone();
    let h_voice = tokio::spawn(async move {
        let mut active_rec: Option<voice::RecordingHandle> = None;
        while let Some(pressed) = ptt_rx.recv().await {
            if !state_voice.status.read().await.running {
                break;
            }
            if pressed {
                if active_rec.is_some() {
                    continue;
                }
                state_voice.tts.stop_current();
                match tokio::task::spawn_blocking(voice::start_recording).await {
                    Ok(Ok(handle)) => {
                        active_rec = Some(handle);
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "recording".to_string();
                        emit_status(&app_voice, &st);
                    }
                    Ok(Err(err)) => {
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "error".to_string();
                        st.last_error = Some(err);
                        emit_status(&app_voice, &st);
                    }
                    Err(e) => {
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "error".to_string();
                        st.last_error = Some(e.to_string());
                        emit_status(&app_voice, &st);
                    }
                }
            } else if let Some(handle) = active_rec.take() {
                match tokio::task::spawn_blocking(move || voice::stop_recording(handle)).await {
                    Ok(Ok(Some((wav_path, _dur_ms)))) => {
                        {
                            let mut st = state_voice.status.write().await;
                            st.voice_status = "thinking".to_string();
                            emit_status(&app_voice, &st);
                        }
                        let is_in_game = state_voice
                            .snapshot
                            .read()
                            .await
                            .as_ref()
                            .map(|s| s.in_game)
                            .unwrap_or(false);
                        if is_in_game {
                            let _ = strat_tx_voice.send(StratSignal {
                                trigger: "VoiceChat".to_string(),
                                events: vec![],
                                voice_audio_path: Some(wav_path),
                            });
                        } else {
                            let app_o = app_voice.clone();
                            let state_o = state_voice.clone();
                            tokio::spawn(async move {
                                let cfg = state_o.config.read().await.clone();
                                let detected_lang =
                                    state_o.status.read().await.detected_game_language.clone();
                                let effective_game_lang =
                                    if cfg.game_language.eq_ignore_ascii_case("auto") {
                                        detected_lang
                                    } else {
                                        cfg.game_language.clone()
                                    };
                                let res = answer_voice_out_of_game(
                                    &cfg.strat_model,
                                    &wav_path,
                                    &cfg.ui_language,
                                    &effective_game_lang,
                                    &cfg.tts_language,
                                )
                                .await;
                                match res {
                                    Ok((parsed, latency_ms)) => {
                                        if !parsed.tts.trim().is_empty() {
                                            state_o.tts.speak_async_with_ttl(
                                                parsed.tts.clone(),
                                                true,
                                                12_000,
                                            );
                                        }
                                        if !parsed.build_path.is_empty() {
                                            *state_o.build_path.write().await =
                                                parsed.build_path.clone();
                                            let _ = app_o.emit(
                                                "lol:build_path",
                                                parsed.build_path.clone(),
                                            );
                                        }
                                        let clean_hint = parsed.build_hint.trim().to_string();
                                        let build_hint_opt = if clean_hint.is_empty() {
                                            None
                                        } else {
                                            *state_o.latest_build_hint.write().await =
                                                Some(clean_hint.clone());
                                            Some(clean_hint)
                                        };
                                        let player_said = {
                                            let t = parsed.player_said.trim().to_string();
                                            if t.is_empty() { None } else { Some(t) }
                                        };
                                        let synced_list = {
                                            let mut log = state_o.strats.write().await;
                                            let seq = log.len() + 1;
                                            let call = StratCall {
                                                id: Uuid::new_v4().to_string(),
                                                short_id: format!("V{seq}"),
                                                importance: parsed.importance.clamp(1, 5),
                                                status: "completed".to_string(),
                                                status_reason: None,
                                                created_game_secs: 0,
                                                game_time: "--:--".to_string(),
                                                timestamp: Local::now()
                                                    .format("%H:%M:%S")
                                                    .to_string(),
                                                trigger: "VoiceChat".to_string(),
                                                priority: parsed.priority,
                                                tts: parsed.tts,
                                                chat: parsed.chat,
                                                build_hint: build_hint_opt,
                                                is_macro: false,
                                                latency_ms,
                                                conversation_id: None,
                                                player_said,
                                            };
                                            log.insert(0, call.clone());
                                            if log.len() > 60 {
                                                log.truncate(60);
                                            }
                                            let _ = app_o.emit("lol:strat", call);
                                            log.clone()
                                        };
                                        let _ = app_o.emit("lol:strats_sync", synced_list);
                                        let mut st = state_o.status.write().await;
                                        st.voice_status = "idle".to_string();
                                        st.last_error = None;
                                        emit_status(&app_o, &st);
                                    }
                                    Err(err) => {
                                        let mut st = state_o.status.write().await;
                                        st.voice_status = "idle".to_string();
                                        st.last_error = Some(err);
                                        emit_status(&app_o, &st);
                                    }
                                }
                            });
                        }
                    }
                    Ok(Ok(None)) => {
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "idle".to_string();
                        emit_status(&app_voice, &st);
                    }
                    Ok(Err(err)) => {
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "idle".to_string();
                        st.last_error = Some(err);
                        emit_status(&app_voice, &st);
                    }
                    Err(_) => {
                        let mut st = state_voice.status.write().await;
                        st.voice_status = "idle".to_string();
                        emit_status(&app_voice, &st);
                    }
                }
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
                                        voice_audio_path: None,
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
                        voice_audio_path: None,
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

        // Pre-warm one headless MatchConversation session while waiting so 00:00 MatchStart fires with zero spawn delay
        let init_model = state_strat.config.read().await.strat_model.clone();
        if let Ok(c) = MatchConversation::spawn(&init_model, None).await {
            saved_cid = c.conversation_id();
            match_conv = Some(c);
        }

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
                    let mut merged_voice = sig.voice_audio_path;
                    while let Ok(more) = strat_rx.try_recv() {
                        triggers.push(more.trigger);
                        merged_events.extend(more.events);
                        if more.voice_audio_path.is_some() {
                            merged_voice = more.voice_audio_path;
                        }
                    }
                    pending_trigger = Some(StratSignal {
                        trigger: triggers.join(" | "),
                        events: merged_events,
                        voice_audio_path: merged_voice,
                    });
                }
                Some(last_snap) = match_end_rx.recv() => {
                    ended_snap = Some(last_snap);
                }
                _ = tokio::time::sleep(wait_dur) => {
                    if state_strat
                        .snapshot
                        .read()
                        .await
                        .as_ref()
                        .map(|s| s.in_game)
                        .unwrap_or(false)
                    {
                        pending_trigger = Some(StratSignal {
                            trigger: format!("Periodic{}s", periodic_secs),
                            events: vec![],
                            voice_audio_path: None,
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

                // Pre-warm a clean session for the next match
                let next_model = state_strat.config.read().await.strat_model.clone();
                if let Ok(c) = MatchConversation::spawn(&next_model, None).await {
                    saved_cid = c.conversation_id();
                    match_conv = Some(c);
                }
                continue;
            }

            let Some(sig) = pending_trigger else {
                continue;
            };
            let Some(snap) = state_strat.snapshot.read().await.clone() else {
                continue;
            };
            let is_loading_prep = sig.trigger.contains("LoadingScreenPrep");
            if !snap.in_game && !is_loading_prep {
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
            let current_build_path = state_strat.build_path.read().await.clone();
            let is_voice = sig.voice_audio_path.is_some();
            let is_match_start = sig.trigger.contains("MatchStart") || is_loading_prep;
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
                &current_build_path,
                action_summary.as_deref(),
                latency_note.as_deref(),
                sig.voice_audio_path.as_deref(),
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

                    let parsed =
                        parse_strat_response_ex(&turn.response, vi_tts, is_voice || is_match_start);

                    // Reconcile & interpolate LLM advice against LIVE state after turn latency (skip overwrite for direct Voice Q&A & MatchStart briefing)
                    let latest_snap = state_strat
                        .snapshot
                        .read()
                        .await
                        .clone()
                        .unwrap_or_else(|| prompt_snap.clone());
                    let reconciled = if is_voice || is_match_start {
                        ReconciledStrat {
                            priority: parsed.priority.clone(),
                            importance: parsed.importance,
                            tts: parsed.tts.clone(),
                            chat: parsed.chat.clone(),
                            suppress_tts: false,
                            initial_status: "pending".to_string(),
                            status_reason: None,
                            mark_pending_recalls_done: false,
                        }
                    } else {
                        let live_actions = tab_trigger_strat.action_state();
                        reconcile_strat_with_live_state(
                            &parsed,
                            &prompt_snap,
                            &latest_snap,
                            &live_actions,
                            now_epoch_ms(),
                            vi_tts,
                        )
                    };

                    let urgent_tts = is_voice
                        || is_match_start
                        || matches!(reconciled.priority.as_str(), "danger" | "opportunity");
                    if !reconciled.suppress_tts && !reconciled.tts.trim().is_empty() {
                        let ttl = if is_voice || is_match_start {
                            12_000
                        } else if urgent_tts {
                            4000
                        } else {
                            7000
                        };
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

                    if !parsed.build_path.is_empty() {
                        *state_strat.build_path.write().await = parsed.build_path.clone();
                        let _ = app_strat.emit("lol:build_path", parsed.build_path.clone());
                    }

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
                        is_macro: if is_voice { false } else { parsed.is_macro },
                        latency_ms: turn.latency_ms,
                        conversation_id: saved_cid.clone(),
                        player_said: if is_voice {
                            let t = parsed.player_said.trim().to_string();
                            if t.is_empty() { None } else { Some(t) }
                        } else {
                            None
                        },
                    };

                    {
                        let mut st = state_strat.status.write().await;
                        st.agy_busy = false;
                        if is_voice {
                            st.voice_status = "idle".to_string();
                        }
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
                    let is_pending_call = call.status == "pending";
                    if is_loading_prep {
                        *state_strat.prepped_fountain_tts.write().await = Some(call.tts.clone());
                        state_strat.loading_prep_done.store(true, Ordering::SeqCst);
                    }
                    let _ = app_strat.emit("lol:strat", call);
                    let _ = app_strat.emit("lol:strats_sync", synced_list);

                    let live_in_game = state_strat
                        .snapshot
                        .read()
                        .await
                        .as_ref()
                        .map(|s| s.in_game)
                        .unwrap_or(false);
                    if is_pending_call && live_in_game {
                        let peek_ms: u64 = if is_match_start { 9_000 } else { 5_000 };
                        trigger_overlay_peek(&app_strat, &state_strat, &tab_trigger_strat, peek_ms)
                            .await;
                    }
                }
                Err(e) => {
                    // Respawn cleanly on next turn using saved conversation_id
                    if let Some(broken) = match_conv.take() {
                        broken.close().await;
                    }
                    let mut st = state_strat.status.write().await;
                    st.agy_busy = false;
                    if is_voice {
                        st.voice_status = "idle".to_string();
                    }
                    st.last_error = Some(e);
                    emit_status(&app_strat, &st);
                }
            }
        }

        if let Some(conv) = match_conv.take() {
            conv.close().await;
        }
    });

    *state.worker_handles.write().await = vec![
        h_api,
        h_act,
        h_tab_overlay,
        h_voice,
        h_vis,
        h_tab_proc,
        h_strat,
    ];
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
            build_path: vec![],
            is_macro: false,
            request_tab: false,
            player_said: String::new(),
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
            build_path: vec![],
            is_macro: false,
            request_tab: false,
            player_said: String::new(),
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

    #[test]
    fn test_compute_overlay_should_show_tab_only_and_move_mode() {
        // Locked & not manually pinned: show ONLY when TAB held OR new-quest peek active
        assert!(!compute_overlay_should_show(true, true, false, true, false, false, false));
        assert!(compute_overlay_should_show(true, true, false, true, false, true, false));
        assert!(compute_overlay_should_show(true, true, false, true, false, false, true));
        assert!(!compute_overlay_should_show(true, true, false, true, true, true, true));
        assert!(!compute_overlay_should_show(true, true, false, false, false, true, true));
        assert!(!compute_overlay_should_show(false, true, false, true, false, true, true));
        // Move mode (!locked) or manual pin always shows
        assert!(compute_overlay_should_show(false, false, false, false, false, false, false));
        assert!(compute_overlay_should_show(true, true, true, true, false, false, false));
    }
}

pub async fn stop_coaching(app: AppHandle, state: Arc<SharedCoachState>) {
    state.overlay_manual_show.store(false, Ordering::Relaxed);
    state.overlay_peek_until_ms.store(0, Ordering::Relaxed);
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
