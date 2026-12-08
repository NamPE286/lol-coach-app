use crate::capture::{capture_region, CaptureMode, CaptureResult};
use crate::tts::TtsEngine;
use crate::voice::{is_mouse_vk, key_name_to_vk};
use crate::window_tracker::is_lol_foreground;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    Arc, RwLock,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_TAB,
};

pub struct TabCaptureEvent {
    pub capture: CaptureResult,
    pub requested: bool,
}

#[derive(Debug, Clone)]
pub struct PlayerActionEvent {
    pub kind: String, // "RecallStarted" | "ShopToggled" | "UltCast" | "SummonerD" | "SummonerF"
    pub detail: String,
    pub urgent_llm: bool,
    #[allow(dead_code)]
    pub timestamp_epoch_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LiveActionState {
    pub last_recall_ms: Option<u64>,
    pub last_shop_ms: Option<u64>,
    pub last_ult_ms: Option<u64>,
    pub last_summoner_d_ms: Option<u64>,
    pub last_summoner_f_ms: Option<u64>,
    pub recent_combat_casts: Vec<u64>,
}

impl LiveActionState {
    pub fn is_recalling_recently(&self, now_ms: u64, window_ms: u64) -> bool {
        self.last_recall_ms
            .map(|t| now_ms.saturating_sub(t) <= window_ms)
            .unwrap_or(false)
    }

    #[allow(dead_code)]
    pub fn in_active_combat(&self, now_ms: u64) -> bool {
        self.recent_combat_casts
            .iter()
            .filter(|&&t| now_ms.saturating_sub(t) <= 6_000)
            .count()
            >= 2
    }

    pub fn summary_line(&self, now_ms: u64) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(t) = self.last_recall_ms {
            let age = now_ms.saturating_sub(t) / 1000;
            if age <= 18 {
                parts.push(format!("Recall(B) {age}s ago"));
            }
        }
        if let Some(t) = self.last_shop_ms {
            let age = now_ms.saturating_sub(t) / 1000;
            if age <= 18 {
                parts.push(format!("Shop(P) {age}s ago"));
            }
        }
        if let Some(t) = self.last_ult_ms {
            let age = now_ms.saturating_sub(t) / 1000;
            if age <= 25 {
                parts.push(format!("Ult(R) {age}s ago"));
            }
        }
        if let Some(t) = self.last_summoner_d_ms {
            let age = now_ms.saturating_sub(t) / 1000;
            if age <= 25 {
                parts.push(format!("SummonerD {age}s ago"));
            }
        }
        if let Some(t) = self.last_summoner_f_ms {
            let age = now_ms.saturating_sub(t) / 1000;
            if age <= 25 {
                parts.push(format!("SummonerF {age}s ago"));
            }
        }
        let casts_6s = self
            .recent_combat_casts
            .iter()
            .filter(|&&t| now_ms.saturating_sub(t) <= 6_000)
            .count();
        if casts_6s >= 2 {
            parts.push(format!("ActiveCombat({casts_6s} Q/W/E casts/6s)"));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" | "))
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChatGuard {
    typing: bool,
    opened_at_ms: u64,
}

impl ChatGuard {
    pub fn on_enter(&mut self, now_ms: u64) {
        if self.typing && now_ms.saturating_sub(self.opened_at_ms) < 12_000 {
            self.typing = false;
        } else {
            self.typing = true;
            self.opened_at_ms = now_ms;
        }
    }

    pub fn on_escape(&mut self) {
        self.typing = false;
    }

    pub fn is_typing(&self, now_ms: u64) -> bool {
        self.typing && now_ms.saturating_sub(self.opened_at_ms) < 12_000
    }
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn now_epoch_secs() -> u64 {
    now_epoch_ms() / 1000
}

pub fn should_show_tab_overlay(
    in_game: bool,
    lol_foreground: bool,
    tab_down: bool,
    alt_down: bool,
    ctrl_down: bool,
    is_typing_chat: bool,
) -> bool {
    in_game && lol_foreground && tab_down && !alt_down && !ctrl_down && !is_typing_chat
}

pub fn should_passive_capture(
    in_game: bool,
    vision_enabled: bool,
    lol_foreground: bool,
    alt_down: bool,
    last_capture_age_secs: Option<u64>,
    min_cooldown_secs: u64,
) -> bool {
    if !in_game || !vision_enabled || !lol_foreground || alt_down {
        return false;
    }
    match last_capture_age_secs {
        Some(age) => age >= min_cooldown_secs,
        None => true,
    }
}

pub fn should_prompt_for_tab(
    last_capture_age_secs: Option<u64>,
    stale_threshold_secs: u64,
    since_last_prompt_secs: u64,
) -> bool {
    if stale_threshold_secs == 0 || since_last_prompt_secs < stale_threshold_secs {
        return false;
    }
    match last_capture_age_secs {
        Some(age) => age >= stale_threshold_secs,
        None => true,
    }
}

fn is_vk_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

pub struct TabTrigger {
    pub armed: Arc<AtomicBool>,
    pub in_game: Arc<AtomicBool>,
    pub vision_enabled: Arc<AtomicBool>,
    pub tab_held: Arc<AtomicBool>,
    pub voice_enabled: Arc<AtomicBool>,
    pub voice_ptt_vk: Arc<AtomicI32>,
    pub last_capture_epoch_secs: Arc<AtomicU64>,
    pub action_state: Arc<RwLock<LiveActionState>>,
    tx: mpsc::UnboundedSender<TabCaptureEvent>,
}

impl TabTrigger {
    pub fn spawn(
        tts: TtsEngine,
        on_status: impl Fn(&str) + Send + Sync + 'static,
    ) -> (
        Self,
        mpsc::UnboundedReceiver<TabCaptureEvent>,
        mpsc::UnboundedReceiver<PlayerActionEvent>,
        mpsc::UnboundedReceiver<bool>,
        mpsc::UnboundedReceiver<bool>,
    ) {
        let armed = Arc::new(AtomicBool::new(false));
        let in_game = Arc::new(AtomicBool::new(false));
        let vision_enabled = Arc::new(AtomicBool::new(true));
        let tab_held = Arc::new(AtomicBool::new(false));
        let voice_enabled = Arc::new(AtomicBool::new(true));
        let voice_ptt_vk = Arc::new(AtomicI32::new(0x04)); // default mouse3
        let last_capture_epoch_secs = Arc::new(AtomicU64::new(0));
        let action_state = Arc::new(RwLock::new(LiveActionState::default()));
        let (tx, rx) = mpsc::unbounded_channel::<TabCaptureEvent>();
        let (action_tx, action_rx) = mpsc::unbounded_channel::<PlayerActionEvent>();
        let (tab_held_tx, tab_held_rx) = mpsc::unbounded_channel::<bool>();
        let (ptt_tx, ptt_rx) = mpsc::unbounded_channel::<bool>();

        let on_status = Arc::new(on_status);
        let armed_clone = armed.clone();
        let in_game_clone = in_game.clone();
        let vision_clone = vision_enabled.clone();
        let tab_held_clone = tab_held.clone();
        let voice_enabled_clone = voice_enabled.clone();
        let voice_ptt_vk_clone = voice_ptt_vk.clone();
        let last_cap_clone = last_capture_epoch_secs.clone();
        let action_state_clone = action_state.clone();
        let tx_clone = tx.clone();

        tokio::spawn(async move {
            let mut was_tab = false;
            let mut was_tab_overlay = false;
            let mut was_ptt = false;
            let mut was_enter = false;
            let mut was_esc = false;
            let mut was_b = false;
            let mut was_p = false;
            let mut was_r = false;
            let mut was_d = false;
            let mut was_f = false;
            let mut was_q = false;
            let mut was_w = false;
            let mut was_e = false;

            let mut armed_since: Option<Instant> = None;
            let mut chat_guard = ChatGuard::default();
            let capture_in_flight = Arc::new(AtomicBool::new(false));

            let mut last_b_ms: u64 = 0;
            let mut last_p_ms: u64 = 0;
            let mut last_r_ms: u64 = 0;
            let mut last_d_ms: u64 = 0;
            let mut last_f_ms: u64 = 0;
            let mut last_basic_cast_ms: u64 = 0;

            loop {
                let is_armed = armed_clone.load(Ordering::Relaxed);
                let active_game = in_game_clone.load(Ordering::Relaxed);
                let voice_on = voice_enabled_clone.load(Ordering::Relaxed);

                if !is_armed && !active_game && !voice_on {
                    if was_tab_overlay {
                        was_tab_overlay = false;
                        tab_held_clone.store(false, Ordering::Relaxed);
                        let _ = tab_held_tx.send(false);
                    }
                    if was_ptt {
                        was_ptt = false;
                        let _ = ptt_tx.send(false);
                    }
                    was_tab = false;
                    was_enter = false;
                    was_esc = false;
                    was_b = false;
                    was_p = false;
                    was_r = false;
                    was_d = false;
                    was_f = false;
                    was_q = false;
                    was_w = false;
                    was_e = false;
                    armed_since = None;
                    chat_guard.on_escape();
                    tokio::time::sleep(Duration::from_millis(60)).await;
                    continue;
                }

                if is_armed {
                    if armed_since.is_none() {
                        armed_since = Some(Instant::now());
                    }
                    // Silently cancel TAB capture request if player doesn't press TAB within 5s
                    if let Some(t) = armed_since {
                        if t.elapsed() >= Duration::from_secs(5) {
                            armed_clone.store(false, Ordering::Relaxed);
                            armed_since = None;
                            on_status("idle");
                            continue;
                        }
                    }
                } else {
                    armed_since = None;
                }

                let now_ms = now_epoch_ms();
                let tab_down = is_vk_down(VK_TAB.0 as i32);
                let alt_down = is_vk_down(VK_MENU.0 as i32);
                let ctrl_down = is_vk_down(VK_CONTROL.0 as i32);
                let lol_fg = if active_game { is_lol_foreground() } else { false };

                // Update ChatGuard with Enter / Escape inside LoL window
                let enter_down = is_vk_down(VK_RETURN.0 as i32);
                let esc_down = is_vk_down(VK_ESCAPE.0 as i32);
                if lol_fg {
                    if enter_down && !was_enter {
                        chat_guard.on_enter(now_ms);
                    }
                    if esc_down && !was_esc {
                        chat_guard.on_escape();
                    }
                }
                was_enter = enter_down;
                was_esc = esc_down;

                // Low-latency TAB overlay visibility state
                let tab_overlay_now = should_show_tab_overlay(
                    active_game,
                    lol_fg,
                    tab_down,
                    alt_down,
                    ctrl_down,
                    chat_guard.is_typing(now_ms),
                );
                if tab_overlay_now != was_tab_overlay {
                    was_tab_overlay = tab_overlay_now;
                    tab_held_clone.store(tab_overlay_now, Ordering::Relaxed);
                    let _ = tab_held_tx.send(tab_overlay_now);
                }

                // Push-to-Talk voice polling (active both in-game & out-of-game when enabled)
                let ptt_vk = voice_ptt_vk_clone.load(Ordering::Relaxed);
                let ptt_raw_down = voice_on && ptt_vk > 0 && is_vk_down(ptt_vk);
                let ptt_allowed = if active_game && lol_fg && !is_mouse_vk(ptt_vk) {
                    !chat_guard.is_typing(now_ms)
                } else {
                    true
                };
                let ptt_now = ptt_raw_down && ptt_allowed;
                if ptt_now != was_ptt {
                    was_ptt = ptt_now;
                    let _ = ptt_tx.send(ptt_now);
                }

                // Telemetry gameplay keystrokes (B=recall, P=shop, R/D/F=spells, Q/W/E=combat)
                let b_down = is_vk_down(0x42);
                let p_down = is_vk_down(0x50);
                let r_down = is_vk_down(0x52);
                let d_down = is_vk_down(0x44);
                let f_down = is_vk_down(0x46);
                let q_down = is_vk_down(0x51);
                let w_down = is_vk_down(0x57);
                let e_down = is_vk_down(0x45);

                if active_game && lol_fg && !ctrl_down && !alt_down && !chat_guard.is_typing(now_ms)
                {
                    if b_down && !was_b && now_ms.saturating_sub(last_b_ms) >= 3000 {
                        last_b_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.last_recall_ms = Some(now_ms);
                        }
                        let _ = action_tx.send(PlayerActionEvent {
                            kind: "RecallStarted".into(),
                            detail: "Player pressed B (Recall)".into(),
                            urgent_llm: true,
                            timestamp_epoch_ms: now_ms,
                        });
                    }

                    if p_down && !was_p && now_ms.saturating_sub(last_p_ms) >= 2500 {
                        last_p_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.last_shop_ms = Some(now_ms);
                        }
                        let _ = action_tx.send(PlayerActionEvent {
                            kind: "ShopToggled".into(),
                            detail: "Player pressed P (Shop)".into(),
                            urgent_llm: true,
                            timestamp_epoch_ms: now_ms,
                        });
                    }

                    if r_down && !was_r && now_ms.saturating_sub(last_r_ms) >= 4000 {
                        last_r_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.last_ult_ms = Some(now_ms);
                        }
                        let _ = action_tx.send(PlayerActionEvent {
                            kind: "UltCast".into(),
                            detail: "Player pressed R (Ultimate)".into(),
                            urgent_llm: false,
                            timestamp_epoch_ms: now_ms,
                        });
                    }

                    if d_down && !was_d && now_ms.saturating_sub(last_d_ms) >= 4000 {
                        last_d_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.last_summoner_d_ms = Some(now_ms);
                        }
                        let _ = action_tx.send(PlayerActionEvent {
                            kind: "SummonerD".into(),
                            detail: "Player pressed D (Summoner Spell)".into(),
                            urgent_llm: false,
                            timestamp_epoch_ms: now_ms,
                        });
                    }

                    if f_down && !was_f && now_ms.saturating_sub(last_f_ms) >= 4000 {
                        last_f_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.last_summoner_f_ms = Some(now_ms);
                        }
                        let _ = action_tx.send(PlayerActionEvent {
                            kind: "SummonerF".into(),
                            detail: "Player pressed F (Summoner Spell)".into(),
                            urgent_llm: false,
                            timestamp_epoch_ms: now_ms,
                        });
                    }

                    if ((q_down && !was_q) || (w_down && !was_w) || (e_down && !was_e))
                        && now_ms.saturating_sub(last_basic_cast_ms) >= 350
                    {
                        last_basic_cast_ms = now_ms;
                        if let Ok(mut st) = action_state_clone.write() {
                            st.recent_combat_casts
                                .retain(|&t| now_ms.saturating_sub(t) <= 6_000);
                            st.recent_combat_casts.push(now_ms);
                        }
                    }
                }

                was_b = b_down;
                was_p = p_down;
                was_r = r_down;
                was_d = d_down;
                was_f = f_down;
                was_q = q_down;
                was_w = w_down;
                was_e = e_down;

                if tab_down && !was_tab && !alt_down {
                    if is_armed {
                        if capture_in_flight
                            .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
                            .is_ok()
                        {
                            armed_clone.store(false, Ordering::Relaxed);
                            armed_since = None;
                            let flag = capture_in_flight.clone();
                            let last_cap_c = last_cap_clone.clone();
                            let tts_c = tts.clone();
                            let on_status_c = on_status.clone();
                            let tx_c = tx_clone.clone();
                            tokio::spawn(async move {
                                tokio::time::sleep(Duration::from_millis(140)).await;
                                let cap = tokio::task::spawn_blocking(|| {
                                    capture_region(CaptureMode::FullPrimary, "tab_latest.jpg")
                                })
                                .await;

                                match cap {
                                    Ok(Ok(res)) => {
                                        last_cap_c.store(now_epoch_secs(), Ordering::Relaxed);
                                        tts_c.speak_async("OK", true);
                                        on_status_c("captured");
                                        let _ = tx_c.send(TabCaptureEvent {
                                            capture: res,
                                            requested: true,
                                        });
                                    }
                                    _ => {
                                        on_status_c("idle");
                                    }
                                }
                                tokio::time::sleep(Duration::from_millis(250)).await;
                                flag.store(false, Ordering::Relaxed);
                            });
                        }
                    } else {
                        let last = last_cap_clone.load(Ordering::Relaxed);
                        let age = if last == 0 {
                            None
                        } else {
                            Some(now_epoch_secs().saturating_sub(last))
                        };
                        let passive_ok = should_passive_capture(
                            active_game,
                            vision_clone.load(Ordering::Relaxed),
                            lol_fg,
                            alt_down,
                            age,
                            12,
                        );
                        if passive_ok
                            && capture_in_flight
                                .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
                                .is_ok()
                        {
                            let flag = capture_in_flight.clone();
                            let last_cap_c = last_cap_clone.clone();
                            let on_status_c = on_status.clone();
                            let tx_c = tx_clone.clone();
                            tokio::spawn(async move {
                                tokio::time::sleep(Duration::from_millis(140)).await;
                                let cap = tokio::task::spawn_blocking(|| {
                                    capture_region(CaptureMode::FullPrimary, "tab_latest.jpg")
                                })
                                .await;
                                if let Ok(Ok(res)) = cap {
                                    last_cap_c.store(now_epoch_secs(), Ordering::Relaxed);
                                    on_status_c("captured");
                                    let _ = tx_c.send(TabCaptureEvent {
                                        capture: res,
                                        requested: false,
                                    });
                                }
                                tokio::time::sleep(Duration::from_millis(250)).await;
                                flag.store(false, Ordering::Relaxed);
                            });
                        }
                    }
                }

                was_tab = tab_down;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        });

        (
            Self {
                armed,
                in_game,
                vision_enabled,
                tab_held,
                voice_enabled,
                voice_ptt_vk,
                last_capture_epoch_secs,
                action_state,
                tx,
            },
            rx,
            action_rx,
            tab_held_rx,
            ptt_rx,
        )
    }

    pub fn is_tab_held(&self) -> bool {
        self.tab_held.load(Ordering::Relaxed)
    }

    pub fn set_voice_config(&self, enabled: bool, key_name: &str) {
        self.voice_enabled.store(enabled, Ordering::Relaxed);
        let vk = key_name_to_vk(key_name).unwrap_or(0x04);
        self.voice_ptt_vk.store(vk, Ordering::Relaxed);
    }

    pub fn request_tab(&self, tts: &TtsEngine) -> bool {
        if self.armed.swap(true, Ordering::SeqCst) {
            return false;
        }
        let cue = if tts.is_vietnamese() {
            "TAB giùm mình"
        } else {
            "TAB for me"
        };
        tts.speak_async(cue, true);
        true
    }

    pub fn set_in_game(&self, val: bool) {
        self.in_game.store(val, Ordering::Relaxed);
    }

    pub fn set_vision_enabled(&self, val: bool) {
        self.vision_enabled.store(val, Ordering::Relaxed);
    }

    pub fn seconds_since_last_capture(&self) -> Option<u64> {
        let last = self.last_capture_epoch_secs.load(Ordering::Relaxed);
        if last == 0 {
            None
        } else {
            Some(now_epoch_secs().saturating_sub(last))
        }
    }

    pub fn reset_capture_history(&self) {
        self.last_capture_epoch_secs.store(0, Ordering::Relaxed);
    }

    pub fn action_state(&self) -> LiveActionState {
        self.action_state
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn reset_action_state(&self) {
        if let Ok(mut s) = self.action_state.write() {
            *s = LiveActionState::default();
        }
    }

    pub fn disarm(&self) {
        self.armed.store(false, Ordering::Relaxed);
    }

    #[allow(dead_code)]
    pub fn sender(&self) -> mpsc::UnboundedSender<TabCaptureEvent> {
        self.tx.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_passive_capture_and_alt_tab_guards() {
        assert!(should_passive_capture(true, true, true, false, None, 12));
        assert!(should_passive_capture(true, true, true, false, Some(15), 12));
        assert!(!should_passive_capture(true, true, true, false, Some(5), 12));
        assert!(!should_passive_capture(true, true, true, true, None, 12));
        assert!(!should_passive_capture(true, true, false, false, None, 12));
        assert!(!should_passive_capture(false, true, true, false, None, 12));
        assert!(!should_passive_capture(true, false, true, false, None, 12));
    }

    #[test]
    fn test_should_prompt_for_tab_respects_recent_capture() {
        assert!(should_prompt_for_tab(None, 60, 75));
        assert!(!should_prompt_for_tab(Some(10), 60, 75));
        assert!(should_prompt_for_tab(Some(65), 60, 75));
        assert!(!should_prompt_for_tab(None, 0, 200));
    }

    #[test]
    fn test_chat_guard_blocks_keys_while_typing() {
        let mut cg = ChatGuard::default();
        assert!(!cg.is_typing(1000));
        cg.on_enter(1000); // Open chat
        assert!(cg.is_typing(2000));
        cg.on_enter(3000); // Send chat
        assert!(!cg.is_typing(3100));
        cg.on_enter(5000); // Open chat again
        assert!(cg.is_typing(6000));
        cg.on_escape(); // Cancel chat
        assert!(!cg.is_typing(6100));
        cg.on_enter(10_000);
        assert!(!cg.is_typing(25_000)); // Auto-expires after 12s
    }

    #[test]
    fn test_live_action_state_summary_and_combat_detection() {
        let now = 50_000u64;
        let st = LiveActionState {
            last_recall_ms: Some(48_000),
            last_shop_ms: Some(40_000),
            last_ult_ms: Some(42_000),
            last_summoner_d_ms: None,
            last_summoner_f_ms: Some(49_000),
            recent_combat_casts: vec![46_500, 47_500, 49_000],
        };
        assert!(st.is_recalling_recently(now, 8_000));
        assert!(st.in_active_combat(now));
        let summary = st.summary_line(now).expect("summary");
        assert!(summary.contains("Recall(B)"));
        assert!(summary.contains("Ult(R)"));
        assert!(summary.contains("ActiveCombat"));
    }

    #[test]
    fn test_should_show_tab_overlay_guards() {
        assert!(should_show_tab_overlay(true, true, true, false, false, false));
        assert!(!should_show_tab_overlay(false, true, true, false, false, false));
        assert!(!should_show_tab_overlay(true, false, true, false, false, false));
        assert!(!should_show_tab_overlay(true, true, false, false, false, false));
        assert!(!should_show_tab_overlay(true, true, true, true, false, false));
        assert!(!should_show_tab_overlay(true, true, true, false, true, false));
        assert!(!should_show_tab_overlay(true, true, true, false, false, true));
    }
}
