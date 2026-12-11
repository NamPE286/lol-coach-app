mod coach;
mod db;
mod events;
mod input;
mod lcu;
mod llm;
mod lol_api;
mod models;
mod tts;
mod voice;
mod window_tracker;

use coach::{start_coaching, stop_coaching, SharedCoachState};
use models::{AppConfig, GameDbStatus, MatchHistoryEntry, MatchSummary, UiBootstrapState};
use std::sync::{atomic::Ordering, Arc};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

#[tauri::command]
async fn get_initial_state(state: State<'_, Arc<SharedCoachState>>) -> Result<UiBootstrapState, String> {
    Ok(state.bootstrap_snapshot().await)
}

#[tauri::command]
async fn start_coach(app: AppHandle, state: State<'_, Arc<SharedCoachState>>) -> Result<(), String> {
    start_coaching(app, state.inner().clone()).await
}

#[tauri::command]
async fn stop_coach(app: AppHandle, state: State<'_, Arc<SharedCoachState>>) -> Result<(), String> {
    stop_coaching(app, state.inner().clone()).await;
    Ok(())
}

#[tauri::command]
async fn get_config(state: State<'_, Arc<SharedCoachState>>) -> Result<AppConfig, String> {
    Ok(state.config.read().await.clone())
}

#[tauri::command]
async fn update_config(
    app: AppHandle,
    config: AppConfig,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<AppConfig, String> {
    state.tts.set_enabled(config.tts_enabled);
    if !config.tts_enabled || !config.coach_enabled {
        state.tts.stop_current();
    }
    state.tts.set_rate(config.tts_rate);
    state.tts.set_provider(config.tts_provider.clone());
    state.tts.set_language(&config.tts_language);
    if let Some(ref im) = *state.input_monitor.read().await {
        im.set_voice_config(config.voice_enabled, &config.voice_ptt_key);
    }
    if !config.overlay_peek_on_new_quest || !config.coach_enabled {
        state.overlay_peek_until_ms.store(0, Ordering::Relaxed);
    }
    if !config.overlay_enabled || !config.coach_enabled {
        state.overlay_manual_show.store(false, Ordering::Relaxed);
        state.overlay_peek_until_ms.store(0, Ordering::Relaxed);
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.hide();
        }
        let mut st = state.status.write().await;
        st.overlay_visible = false;
        let _ = app.emit("lol:engine_status", st.clone());
    } else if state.status.read().await.phase == "in_game" {
        if let Some(overlay) = app.get_webview_window("overlay") {
            let lol_win = tokio::task::spawn_blocking(window_tracker::detect_lol_window)
                .await
                .unwrap_or(models::LolWindowInfo {
                    found: false,
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                    window_mode: "unknown".into(),
                    is_minimized: false,
                });
            let locked = state.overlay_locked.load(Ordering::Relaxed);
            let manual_show = state.overlay_manual_show.load(Ordering::Relaxed);
            let custom_pos = state.overlay_custom_position.load(Ordering::Relaxed);
            let tab_held = state
                .input_monitor
                .read()
                .await
                .as_ref()
                .map(|im| im.is_tab_held())
                .unwrap_or(false);
            let lol_minimized = lol_win.found && lol_win.is_minimized;
            let peek_active = config.overlay_peek_on_new_quest
                && input::now_epoch_ms() < state.overlay_peek_until_ms.load(Ordering::Relaxed);
            let should_show = coach::compute_overlay_should_show(
                config.overlay_enabled,
                locked,
                manual_show,
                true,
                lol_minimized,
                tab_held,
                peek_active,
            );
            let click_through =
                window_tracker::compute_overlay_click_through(locked, manual_show, tab_held);
            window_tracker::position_overlay_for_lol(
                &overlay,
                &lol_win,
                locked,
                custom_pos,
                click_through,
                should_show,
            );
            if !should_show {
                let _ = overlay.hide();
            }
            let mut st = state.status.write().await;
            st.overlay_visible = should_show;
            st.lol_window = Some(lol_win);
            let _ = app.emit("lol:engine_status", st.clone());
        }
    }
    let _ = state.db.save_config(&config);
    *state.config.write().await = config.clone();
    let _ = app.emit("lol:config_updated", config.clone());
    Ok(config)
}

#[tauri::command]
async fn set_overlay_visible(
    app: AppHandle,
    visible: bool,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<(), String> {
    state.overlay_manual_show.store(visible, Ordering::Relaxed);
    let lol_win = tokio::task::spawn_blocking(window_tracker::detect_lol_window)
        .await
        .ok();
    if let Some(overlay) = app.get_webview_window("overlay") {
        if visible {
            let locked = state.overlay_locked.load(Ordering::Relaxed);
            let custom_pos = state.overlay_custom_position.load(Ordering::Relaxed);
            let click_through = window_tracker::compute_overlay_click_through(locked, true, false);
            if let Some(ref w) = lol_win {
                window_tracker::position_overlay_for_lol(
                    &overlay,
                    w,
                    locked,
                    custom_pos,
                    click_through,
                    true,
                );
            } else {
                window_tracker::apply_overlay_win32_style(&overlay, locked, click_through, true);
            }
        } else {
            state.overlay_peek_until_ms.store(0, Ordering::Relaxed);
            overlay.hide().map_err(|e| e.to_string())?;
        }
    }
    let mut st = state.status.write().await;
    st.overlay_visible = visible;
    if lol_win.is_some() {
        st.lol_window = lol_win;
    }
    let _ = app.emit("lol:engine_status", st.clone());
    Ok(())
}

#[tauri::command]
async fn set_overlay_locked(
    app: AppHandle,
    locked: bool,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<(), String> {
    state.overlay_locked.store(locked, Ordering::Relaxed);
    if !locked {
        state.overlay_manual_show.store(true, Ordering::Relaxed);
        state.overlay_custom_position.store(true, Ordering::Relaxed);
    } else {
        state.overlay_manual_show.store(false, Ordering::Relaxed);
    }

    let should_show = if !locked {
        true
    } else {
        let overlay_enabled = state.config.read().await.overlay_enabled;
        let (in_game, lol_minimized) = {
            let st = state.status.read().await;
            (
                st.phase == "in_game",
                st.lol_window
                    .as_ref()
                    .map(|w| w.found && w.is_minimized)
                    .unwrap_or(false),
            )
        };
        let tab_held = state
            .input_monitor
            .read()
            .await
            .as_ref()
            .map(|im| im.is_tab_held())
            .unwrap_or(false);
        let peek_active = state.config.read().await.overlay_peek_on_new_quest
            && input::now_epoch_ms() < state.overlay_peek_until_ms.load(Ordering::Relaxed);
        coach::compute_overlay_should_show(
            overlay_enabled,
            true,
            false,
            in_game,
            lol_minimized,
            tab_held,
            peek_active,
        )
    };

    let click_through = window_tracker::compute_overlay_click_through(
        locked,
        !locked,
        state
            .input_monitor
            .read()
            .await
            .as_ref()
            .map(|im| im.is_tab_held())
            .unwrap_or(false),
    );
    if let Some(overlay) = app.get_webview_window("overlay") {
        window_tracker::apply_overlay_win32_style(&overlay, locked, click_through, should_show);
        if !should_show {
            let _ = overlay.hide();
        }
    }
    let mut st = state.status.write().await;
    st.overlay_locked = locked;
    st.overlay_visible = should_show;
    let _ = app.emit("lol:engine_status", st.clone());
    Ok(())
}

#[tauri::command]
async fn reset_overlay_position(
    app: AppHandle,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<(), String> {
    state.overlay_custom_position.store(false, Ordering::Relaxed);
    state.overlay_locked.store(false, Ordering::Relaxed);
    state.overlay_manual_show.store(true, Ordering::Relaxed);
    let lol_win = tokio::task::spawn_blocking(window_tracker::detect_lol_window)
        .await
        .ok();
    if let Some(overlay) = app.get_webview_window("overlay") {
        if let Some(ref w) = lol_win {
            if w.found && !w.is_minimized && w.width >= 640 && w.height >= 480 {
                let (x, y, ww, hh) = window_tracker::compute_overlay_rect(w);
                let _ = overlay.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(ww, hh)));
                let _ = overlay.set_position(tauri::Position::Physical(
                    tauri::PhysicalPosition::new(x, y),
                ));
            }
        }
        window_tracker::apply_overlay_win32_style(&overlay, false, false, true);
    }
    let mut st = state.status.write().await;
    st.overlay_locked = false;
    st.overlay_visible = true;
    if lol_win.is_some() {
        st.lol_window = lol_win;
    }
    let _ = app.emit("lol:engine_status", st.clone());
    Ok(())
}

#[tauri::command]
async fn trigger_strat_now(state: State<'_, Arc<SharedCoachState>>) -> Result<bool, String> {
    if !state.config.read().await.coach_enabled {
        return Ok(false);
    }
    if let Some(ref tx) = *state.strat_tx.read().await {
        let _ = tx.send(coach::StratSignal {
            trigger: "ManualTrigger".to_string(),
            events: vec![],
            voice_audio_path: None,
        });
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn refresh_quests(
    app: AppHandle,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<bool, String> {
    let vi_tts = state.tts.is_vietnamese();
    let snap_opt = state.snapshot.read().await.clone();
    let game_secs = snap_opt.as_ref().map(|s| s.game_time_secs).unwrap_or(0);

    let synced = {
        let mut log = state.strats.write().await;
        if coach::prune_expired_quests(&mut log, game_secs, vi_tts) {
            Some(log.clone())
        } else {
            None
        }
    };
    if let Some(list) = synced {
        let _ = app.emit("lol:strats_sync", list);
    }

    if !state.config.read().await.coach_enabled {
        return Ok(false);
    }

    if snap_opt.as_ref().map(|s| s.in_game).unwrap_or(false) {
        if let Some(ref tx) = *state.strat_tx.read().await {
            let _ = tx.send(coach::StratSignal {
                trigger: "QuestRefresh".to_string(),
                events: vec![],
                voice_audio_path: None,
            });
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
async fn capture_ptt_key() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| voice::capture_next_ptt_key_blocking(6000))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_tts(text: String, state: State<'_, Arc<SharedCoachState>>) -> Result<(), String> {
    state.tts.speak_async(text, true);
    Ok(())
}

#[tauri::command]
async fn update_goal_status(
    app: AppHandle,
    id: String,
    status: String,
    reason: Option<String>,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<(), String> {
    let norm = match status.trim().to_lowercase().as_str() {
        "completed" => "completed",
        "failed" => "failed",
        _ => "pending",
    };
    let synced = {
        let mut log = state.strats.write().await;
        if let Some(goal) = log
            .iter_mut()
            .find(|g| g.id == id || g.short_id.eq_ignore_ascii_case(&id))
        {
            goal.status = norm.to_string();
            goal.status_reason = reason.and_then(|r| {
                let t = r.trim().to_string();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            });
        }
        log.clone()
    };
    let _ = app.emit("lol:strats_sync", synced);
    Ok(())
}

#[tauri::command]
async fn list_agy_models(
    force_refresh: Option<bool>,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<Vec<models::AgyModelOption>, String> {
    if !force_refresh.unwrap_or(false) {
        let cached = state.cached_agy_models.read().await;
        if !cached.is_empty() {
            return Ok(cached.clone());
        }
    }
    match llm::fetch_agy_models().await {
        Ok(list) => {
            *state.cached_agy_models.write().await = list.clone();
            Ok(list)
        }
        Err(_) => {
            let cached = state.cached_agy_models.read().await;
            if !cached.is_empty() {
                Ok(cached.clone())
            } else {
                Ok(llm::default_agy_models())
            }
        }
    }
}

#[tauri::command]
async fn get_post_match_prompt(state: State<'_, Arc<SharedCoachState>>) -> Result<String, String> {
    let summary = state
        .summary
        .read()
        .await
        .clone()
        .ok_or_else(|| "No match summary available".to_string())?;
    let cfg = state.config.read().await.clone();
    let effective_game_lang = if cfg.game_language.eq_ignore_ascii_case("auto") {
        state.status.read().await.detected_game_language.clone()
    } else {
        cfg.game_language
    };
    Ok(llm::build_post_match_copy_prompt(
        &summary,
        &cfg.ui_language,
        &effective_game_lang,
    ))
}

#[tauri::command]
async fn regenerate_match_insight(
    app: AppHandle,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<(), String> {
    if state.summary.read().await.is_none() {
        return Err("No match summary available to analyze".to_string());
    }
    let st = state.inner().clone();
    tokio::spawn(async move {
        coach::run_post_match_insight_task(app, st).await;
    });
    Ok(())
}

#[tauri::command]
async fn list_match_history(
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<Vec<MatchHistoryEntry>, String> {
    state.db.list_matches(50)
}

#[tauri::command]
async fn get_match_history_detail(
    app: AppHandle,
    id: String,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<MatchSummary, String> {
    let summary = state
        .db
        .get_match(&id)?
        .ok_or_else(|| "Match not found".to_string())?;
    *state.summary.write().await = Some(summary.clone());
    let _ = app.emit("lol:summary", summary.clone());
    Ok(summary)
}

#[tauri::command]
async fn delete_match_history(
    app: AppHandle,
    id: String,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<Vec<MatchHistoryEntry>, String> {
    let _ = state.db.delete_match(&id)?;
    let cleared_active = {
        let mut guard = state.summary.write().await;
        if guard.as_ref().map(|s| s.id == id).unwrap_or(false) {
            *guard = None;
            true
        } else {
            false
        }
    };
    if cleared_active {
        let _ = app.emit("lol:summary", Option::<MatchSummary>::None);
    }
    let list = state.db.list_matches(50)?;
    let _ = app.emit("lol:match_history", list.clone());
    Ok(list)
}

#[tauri::command]
async fn get_game_db_status(
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<GameDbStatus, String> {
    Ok(state.db.get_game_db_status())
}

#[tauri::command]
async fn sync_game_db(
    app: AppHandle,
    force: Option<bool>,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<GameDbStatus, String> {
    let _ = app.emit("lol:game_db_status", state.db.get_game_db_status());
    let res = db::sync_game_db_from_ddragon(&state.db, force.unwrap_or(true)).await;
    let status = state.db.get_game_db_status();
    let _ = app.emit("lol:game_db_status", status.clone());
    res.map(|_| status)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = Arc::new(SharedCoachState::new());
    let shared_startup = Arc::clone(&shared);

    tauri::Builder::default()
        .manage(shared)
        .setup(move |app| {
            if let Some(overlay) = app.get_webview_window("overlay") {
                window_tracker::apply_overlay_win32_style(&overlay, true, true, false);
            }
            // Auto-start coaching monitor & pre-fetch Antigravity models
            let app_handle = app.handle().clone();
            let app_db = app.handle().clone();
            let st_clone = Arc::clone(&shared_startup);
            let st_models = Arc::clone(&shared_startup);
            let st_db = Arc::clone(&shared_startup);
            tauri::async_runtime::spawn(async move {
                if let Ok(models) = llm::fetch_agy_models().await {
                    *st_models.cached_agy_models.write().await = models;
                }
            });
            tauri::async_runtime::spawn(async move {
                let _ = db::sync_game_db_from_ddragon(&st_db.db, false).await;
                let _ = app_db.emit("lol:game_db_status", st_db.db.get_game_db_status());
            });
            tauri::async_runtime::spawn(async move {
                let _ = start_coaching(app_handle, st_clone).await;
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
                    if let Some(overlay) = window.app_handle().get_webview_window("overlay") {
                        let _ = overlay.close();
                    }
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            start_coach,
            stop_coach,
            get_config,
            update_config,
            set_overlay_visible,
            set_overlay_locked,
            reset_overlay_position,
            trigger_strat_now,
            refresh_quests,
            capture_ptt_key,
            test_tts,
            update_goal_status,
            get_post_match_prompt,
            regenerate_match_insight,
            list_match_history,
            get_match_history_detail,
            delete_match_history,
            get_game_db_status,
            sync_game_db,
            list_agy_models,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
