use crate::capture::{capture_region, CaptureMode, CaptureResult};
use crate::tts::TtsEngine;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_TAB};

pub struct TabTrigger {
    pub armed: Arc<AtomicBool>,
    tx: mpsc::UnboundedSender<CaptureResult>,
}

impl TabTrigger {
    pub fn spawn(tts: TtsEngine, on_status: impl Fn(&str) + Send + Sync + 'static) -> (Self, mpsc::UnboundedReceiver<CaptureResult>) {
        let armed = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::unbounded_channel::<CaptureResult>();

        let armed_clone = armed.clone();
        let tx_clone = tx.clone();

        tokio::spawn(async move {
            let mut was_down = false;
            let mut armed_since: Option<Instant> = None;

            loop {
                if !armed_clone.load(Ordering::Relaxed) {
                    was_down = false;
                    armed_since = None;
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    continue;
                }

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

                let is_down = unsafe { (GetAsyncKeyState(VK_TAB.0 as i32) as u16 & 0x8000) != 0 };
                if is_down && !was_down {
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
                            tts.speak_async("OK", true);
                            on_status("captured");
                            let _ = tx_clone.send(res);
                        }
                        _ => {
                            on_status("idle");
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }

                was_down = is_down;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        });

        (Self { armed, tx }, rx)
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

    pub fn disarm(&self) {
        self.armed.store(false, Ordering::Relaxed);
    }

    #[allow(dead_code)]
    pub fn sender(&self) -> mpsc::UnboundedSender<CaptureResult> {
        self.tx.clone()
    }
}
