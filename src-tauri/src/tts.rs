use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Instant;
use tokio::sync::mpsc;
use windows::core::PCWSTR;
use windows::Win32::Media::Speech::{ISpVoice, SpVoice, SPF_DEFAULT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};

#[derive(Debug)]
enum TtsCommand {
    Speak { text: String, urgent: bool },
    SetRate(i32),
}

#[derive(Clone)]
pub struct TtsEngine {
    tx: mpsc::UnboundedSender<TtsCommand>,
    enabled: Arc<AtomicBool>,
}

impl TtsEngine {
    pub fn new(enabled: bool, initial_rate: i32) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<TtsCommand>();
        let enabled_flag = Arc::new(AtomicBool::new(enabled));
        let enabled_worker = enabled_flag.clone();

        std::thread::Builder::new()
            .name("sapi-tts-worker".to_string())
            .spawn(move || unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let com_ok = hr.is_ok();
                let voice: Option<ISpVoice> = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok();
                if let Some(ref v) = voice {
                    let _ = v.SetRate(initial_rate);
                    let _ = v.SetVolume(100);
                }

                let mut last_spoken = String::new();
                let mut last_spoken_at = Instant::now() - std::time::Duration::from_secs(60);

                while let Some(cmd) = rx.blocking_recv() {
                    match cmd {
                        TtsCommand::SetRate(rate) => {
                            if let Some(ref v) = voice {
                                let _ = v.SetRate(rate.clamp(-10, 10));
                            }
                        }
                        TtsCommand::Speak { mut text, mut urgent } => {
                            // Drain any stale queued items; keep the latest urgent or most recent item
                            while let Ok(next_cmd) = rx.try_recv() {
                                match next_cmd {
                                    TtsCommand::SetRate(rate) => {
                                        if let Some(ref v) = voice {
                                            let _ = v.SetRate(rate.clamp(-10, 10));
                                        }
                                    }
                                    TtsCommand::Speak {
                                        text: next_text,
                                        urgent: next_urgent,
                                    } => {
                                        if next_urgent || !urgent {
                                            text = next_text;
                                            urgent = next_urgent;
                                        }
                                    }
                                }
                            }

                            if !enabled_worker.load(Ordering::Relaxed) {
                                continue;
                            }

                            let clean = text.trim().to_string();
                            if clean.is_empty() {
                                continue;
                            }

                            let same_recent = clean.eq_ignore_ascii_case(&last_spoken)
                                && last_spoken_at.elapsed().as_secs() < 6;
                            if same_recent && !urgent {
                                continue;
                            }

                            if let Some(ref v) = voice {
                                let wide: Vec<u16> =
                                    clean.encode_utf16().chain(std::iter::once(0)).collect();
                                let _ = v.Speak(PCWSTR(wide.as_ptr()), SPF_DEFAULT.0 as u32, None);
                                last_spoken = clean;
                                last_spoken_at = Instant::now();
                            }
                        }
                    }
                }

                drop(voice);
                if com_ok {
                    CoUninitialize();
                }
            })
            .expect("failed to spawn SAPI TTS worker");

        Self {
            tx,
            enabled: enabled_flag,
        }
    }

    /// Non-blocking async TTS dispatch (<1ms). Never uses beep sounds.
    pub fn speak_async(&self, text: impl Into<String>, urgent: bool) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let _ = self.tx.send(TtsCommand::Speak {
            text: text.into(),
            urgent,
        });
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_rate(&self, rate: i32) {
        let _ = self.tx.send(TtsCommand::SetRate(rate));
    }
}
