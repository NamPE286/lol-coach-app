mod capture;
mod coach;
mod events;
mod input;
mod llm;
mod lol_api;
mod models;
mod tts;

use capture::{capture_region, CaptureMode};
use coach::{start_coaching, stop_coaching, SharedCoachState};
use models::{AppConfig, UiBootstrapState};
use std::sync::Arc;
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
    state.tts.set_rate(config.tts_rate);
    state.tts.set_provider(config.tts_provider.clone());
    if !config.overlay_enabled {
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.hide();
        }
    } else if state.status.read().await.running {
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.set_ignore_cursor_events(true);
            let _ = overlay.set_always_on_top(true);
            let _ = overlay.show();
        }
    }
    *state.config.write().await = config.clone();
    Ok(config)
}

#[tauri::command]
async fn set_overlay_visible(app: AppHandle, visible: bool) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        if visible {
            let _ = overlay.set_ignore_cursor_events(true);
            let _ = overlay.set_always_on_top(true);
            overlay.show().map_err(|e| e.to_string())?;
        } else {
            overlay.hide().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn set_overlay_locked(app: AppHandle, locked: bool) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        overlay
            .set_ignore_cursor_events(locked)
            .map_err(|e| e.to_string())?;
        let _ = overlay.set_always_on_top(true);
        if !locked {
            let _ = overlay.show();
        }
    }
    Ok(())
}

#[tauri::command]
async fn request_tab_now(
    app: AppHandle,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<bool, String> {
    if let Some(ref tt) = *state.tab_trigger.read().await {
        let armed = tt.request_tab(&state.tts);
        if armed {
            let mut st = state.status.write().await;
            st.tab_status = "waiting".to_string();
            let _ = app.emit("lol:engine_status", st.clone());
        }
        Ok(armed)
    } else {
        let cue = if state.tts.is_vietnamese() {
            "TAB giùm mình"
        } else {
            "TAB for me"
        };
        state.tts.speak_async(cue, true);
        Ok(false)
    }
}

#[tauri::command]
async fn trigger_strat_now(state: State<'_, Arc<SharedCoachState>>) -> Result<bool, String> {
    if let Some(ref tx) = *state.strat_tx.read().await {
        let _ = tx.send(coach::StratSignal {
            trigger: "ManualTrigger".to_string(),
            events: vec![],
        });
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn test_tts(text: String, state: State<'_, Arc<SharedCoachState>>) -> Result<(), String> {
    state.tts.speak_async(text, true);
    Ok(())
}

#[tauri::command]
async fn test_minimap_capture() -> Result<String, String> {
    let res = tokio::task::spawn_blocking(|| {
        capture_region(CaptureMode::MinimapQuarter, "minimap_test.jpg")
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(res.preview_b64)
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = Arc::new(SharedCoachState::new());

    tauri::Builder::default()
        .manage(shared)
        .setup(|app| {
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                let _ = overlay.set_always_on_top(true);
            }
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
            request_tab_now,
            trigger_strat_now,
            test_tts,
            test_minimap_capture,
            update_goal_status,
            regenerate_match_insight,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
