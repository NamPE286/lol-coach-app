use crate::capture::{capture_region, CaptureMode, CaptureResult};
use crate::tts::TtsEngine;
use crate::window_tracker::is_lol_foreground;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU, VK_TAB};

pub struct TabCaptureEvent {
    pub capture: CaptureResult,
    pub requested: bool,
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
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

pub struct TabTrigger {
    pub armed: Arc<AtomicBool>,
    pub in_game: Arc<AtomicBool>,
    pub vision_enabled: Arc<AtomicBool>,
    pub last_capture_epoch_secs: Arc<AtomicU64>,
    tx: mpsc::UnboundedSender<TabCaptureEvent>,
}

impl TabTrigger {
    pub fn spawn(
        tts: TtsEngine,
        on_status: impl Fn(&str) + Send + Sync + 'static,
    ) -> (Self, mpsc::UnboundedReceiver<TabCaptureEvent>) {
        let armed = Arc::new(AtomicBool::new(false));
        let in_game = Arc::new(AtomicBool::new(false));
        let vision_enabled = Arc::new(AtomicBool::new(true));
        let last_capture_epoch_secs = Arc::new(AtomicU64::new(0));
        let (tx, rx) = mpsc::unbounded_channel::<TabCaptureEvent>();

        let armed_clone = armed.clone();
        let in_game_clone = in_game.clone();
        let vision_clone = vision_enabled.clone();
        let last_cap_clone = last_capture_epoch_secs.clone();
        let tx_clone = tx.clone();

        tokio::spawn(async move {
            let mut was_down = false;
            let mut armed_since: Option<Instant> = None;

            loop {
                let is_armed = armed_clone.load(Ordering::Relaxed);
                let active_game = in_game_clone.load(Ordering::Relaxed);

                if !is_armed && !active_game {
                    was_down = false;
                    armed_since = None;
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

                let tab_down =
                    unsafe { (GetAsyncKeyState(VK_TAB.0 as i32) as u16 & 0x8000) != 0 };
                let alt_down =
                    unsafe { (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };

                if tab_down && !was_down && !alt_down {
                    if is_armed {
                        // Wait slightly so LoL renders the scoreboard overlay cleanly
                        tokio::time::sleep(Duration::from_millis(140)).await;
                        let cap = tokio::task::spawn_blocking(|| {
                            capture_region(CaptureMode::FullPrimary, "tab_latest.jpg")
                        })
                        .await;

                        armed_clone.store(false, Ordering::Relaxed);
                        armed_since = None;

                        match cap {
                            Ok(Ok(res)) => {
                                last_cap_clone.store(now_epoch_secs(), Ordering::Relaxed);
                                tts.speak_async("OK", true);
                                on_status("captured");
                                let _ = tx_clone.send(TabCaptureEvent {
                                    capture: res,
                                    requested: true,
                                });
                            }
                            _ => {
                                on_status("idle");
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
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
                            is_lol_foreground(),
                            alt_down,
                            age,
                            12,
                        );
                        if passive_ok {
                            // Passive natural TAB press -> silent capture (no "OK" TTS spam)
                            tokio::time::sleep(Duration::from_millis(140)).await;
                            let cap = tokio::task::spawn_blocking(|| {
                                capture_region(CaptureMode::FullPrimary, "tab_latest.jpg")
                            })
                            .await;
                            if let Ok(Ok(res)) = cap {
                                last_cap_clone.store(now_epoch_secs(), Ordering::Relaxed);
                                on_status("captured");
                                let _ = tx_clone.send(TabCaptureEvent {
                                    capture: res,
                                    requested: false,
                                });
                            }
                            tokio::time::sleep(Duration::from_millis(250)).await;
                        }
                    }
                }

                was_down = tab_down;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        });

        (
            Self {
                armed,
                in_game,
                vision_enabled,
                last_capture_epoch_secs,
                tx,
            },
            rx,
        )
    }

    pub fn request_tab(&self, tts: &TtsEngine) -> bool {
        if self.armed.swap(true, Ordering::SeqCst) {
            return false; // Already armed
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
        // Requires in_game + vision_enabled + lol_foreground + !alt_down + >=12s cooldown
        assert!(should_passive_capture(true, true, true, false, None, 12));
        assert!(should_passive_capture(true, true, true, false, Some(15), 12));
        assert!(!should_passive_capture(true, true, true, false, Some(5), 12));
        assert!(!should_passive_capture(true, true, true, true, None, 12)); // Alt+Tab ignored
        assert!(!should_passive_capture(true, true, false, false, None, 12)); // Not LoL window
        assert!(!should_passive_capture(false, true, true, false, None, 12)); // Out of game
        assert!(!should_passive_capture(true, false, true, false, None, 12)); // Vision disabled
    }

    #[test]
    fn test_should_prompt_for_tab_respects_recent_capture() {
        // Never captured yet & enough time passed -> should prompt
        assert!(should_prompt_for_tab(None, 60, 75));
        // Captured 10s ago -> fresh enough, do NOT ask user to press TAB again
        assert!(!should_prompt_for_tab(Some(10), 60, 75));
        // Captured 65s ago -> stale, ask user if prompt interval elapsed
        assert!(should_prompt_for_tab(Some(65), 60, 75));
        // Prompt interval disabled
        assert!(!should_prompt_for_tab(None, 0, 200));
    }
}
