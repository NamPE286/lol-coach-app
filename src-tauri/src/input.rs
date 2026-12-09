use crate::voice::{is_mouse_vk, key_name_to_vk};
use crate::window_tracker::is_lol_foreground;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, Ordering},
    Arc,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_TAB,
};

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

fn is_vk_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

/// Monitors ONLY the TAB overlay toggle (with ChatGuard) and the user-configured Push-to-Talk hotkey.
/// Does NOT poll gameplay ability or summoner spell keys.
pub struct InputMonitor {
    pub in_game: Arc<AtomicBool>,
    pub tab_held: Arc<AtomicBool>,
    pub voice_enabled: Arc<AtomicBool>,
    pub voice_ptt_vk: Arc<AtomicI32>,
}

impl InputMonitor {
    pub fn spawn(
    ) -> (
        Self,
        mpsc::UnboundedReceiver<bool>,
        mpsc::UnboundedReceiver<bool>,
    ) {
        let in_game = Arc::new(AtomicBool::new(false));
        let tab_held = Arc::new(AtomicBool::new(false));
        let voice_enabled = Arc::new(AtomicBool::new(true));
        let voice_ptt_vk = Arc::new(AtomicI32::new(0x04)); // default mouse3
        let (tab_held_tx, tab_held_rx) = mpsc::unbounded_channel::<bool>();
        let (ptt_tx, ptt_rx) = mpsc::unbounded_channel::<bool>();

        let in_game_clone = in_game.clone();
        let tab_held_clone = tab_held.clone();
        let voice_enabled_clone = voice_enabled.clone();
        let voice_ptt_vk_clone = voice_ptt_vk.clone();

        tokio::spawn(async move {
            let mut was_tab_overlay = false;
            let mut was_ptt = false;
            let mut was_enter = false;
            let mut was_esc = false;
            let mut chat_guard = ChatGuard::default();

            loop {
                let active_game = in_game_clone.load(Ordering::Relaxed);
                let voice_on = voice_enabled_clone.load(Ordering::Relaxed);

                if !active_game && !voice_on {
                    if was_tab_overlay {
                        was_tab_overlay = false;
                        tab_held_clone.store(false, Ordering::Relaxed);
                        let _ = tab_held_tx.send(false);
                    }
                    if was_ptt {
                        was_ptt = false;
                        let _ = ptt_tx.send(false);
                    }
                    was_enter = false;
                    was_esc = false;
                    chat_guard.on_escape();
                    tokio::time::sleep(Duration::from_millis(60)).await;
                    continue;
                }

                let now_ms = now_epoch_ms();
                let tab_down = is_vk_down(VK_TAB.0 as i32);
                let alt_down = is_vk_down(VK_MENU.0 as i32);
                let ctrl_down = is_vk_down(VK_CONTROL.0 as i32);
                let lol_fg = if active_game { is_lol_foreground() } else { false };

                // Update ChatGuard with Enter / Escape inside LoL window so typing in chat does not toggle overlay/PTT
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

                // TAB-held overlay visibility state (no screenshot capture)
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

                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        });

        (
            Self {
                in_game,
                tab_held,
                voice_enabled,
                voice_ptt_vk,
            },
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

    pub fn set_in_game(&self, val: bool) {
        self.in_game.store(val, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
