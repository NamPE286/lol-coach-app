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
use tauri::{AppHandle, Emitter, State};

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
    config: AppConfig,
    state: State<'_, Arc<SharedCoachState>>,
) -> Result<AppConfig, String> {
    state.tts.set_enabled(config.tts_enabled);
    state.tts.set_rate(config.tts_rate);
    *state.config.write().await = config.clone();
    Ok(config)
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
        state.tts.speak_async("TAB for me", true);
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = Arc::new(SharedCoachState::new());

    tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            start_coach,
            stop_coach,
            get_config,
            update_config,
            request_tab_now,
            trigger_strat_now,
            test_tts,
            test_minimap_capture,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
