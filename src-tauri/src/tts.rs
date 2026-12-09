use msedge_tts::tts::{client::connect, SpeechConfig};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Once,
};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use windows::core::PCWSTR;
use windows::Win32::Media::Speech::{ISpVoice, SpVoice, SPF_DEFAULT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};

static INIT_RUSTLS: Once = Once::new();

pub fn ensure_rustls_provider() {
    INIT_RUSTLS.call_once(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

#[derive(Debug)]
enum TtsCommand {
    Speak {
        text: String,
        urgent: bool,
        enqueued_at: Instant,
        max_age_ms: u64,
    },
    Stop,
    SetRate(i32),
    SetProvider(String),
    SetLanguage(String),
}

#[derive(Clone)]
pub struct TtsEngine {
    tx: mpsc::UnboundedSender<TtsCommand>,
    enabled: Arc<AtomicBool>,
    vietnamese_flag: Arc<AtomicBool>,
    current_provider_is_sapi: Arc<AtomicBool>,
    current_lang_is_vi: Arc<AtomicBool>,
}

pub fn voice_name_for_provider(provider: &str) -> Option<&'static str> {
    match provider {
        "edge_vi_male" => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, NamMinhNeural)"),
        "edge_vi_female" => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, HoaiMyNeural)"),
        "edge_multi_emma" | "edge_en_emma" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, EmmaMultilingualNeural)")
        }
        "edge_multi_andrew" | "edge_en_andrew" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, AndrewMultilingualNeural)")
        }
        "edge_en_brian" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, BrianMultilingualNeural)")
        }
        "edge_en_ava" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, AvaMultilingualNeural)")
        }
        _ => None,
    }
}

pub fn should_use_sapi_fallback(provider: &str) -> bool {
    voice_name_for_provider(provider).is_none()
}

pub fn sanitize_for_ssml(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' | '<' | '>' | '"' | '\'' | '\r' | '\n' => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn edge_rate_from_ui_rate(rate: i32) -> i32 {
    rate.clamp(-5, 5) * 10
}

fn synthesize_edge_fresh<T>(
    connect_fn: impl Fn() -> Result<msedge_tts::tts::client::MSEdgeTTSClient<T>, msedge_tts::error::Error>,
    text: &str,
    cfg: &SpeechConfig,
) -> Option<Vec<u8>>
where
    T: std::io::Read + std::io::Write,
{
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(150));
        }
        if let Ok(mut client) = connect_fn() {
            if let Ok(audio) = client.synthesize(text, cfg) {
                if !audio.audio_bytes.is_empty() {
                    return Some(audio.audio_bytes);
                }
            }
        }
    }
    None
}

impl TtsEngine {
    pub fn new(
        enabled: bool,
        initial_rate: i32,
        initial_provider: String,
        initial_language: String,
    ) -> Self {
        ensure_rustls_provider();
        let (tx, mut rx) = mpsc::unbounded_channel::<TtsCommand>();
        let enabled_flag = Arc::new(AtomicBool::new(enabled));
        let enabled_worker = enabled_flag.clone();

        let is_sapi = voice_name_for_provider(&initial_provider).is_none();
        let is_vi_lang = initial_language.eq_ignore_ascii_case("vi");
        let vi_flag = Arc::new(AtomicBool::new(is_vi_lang && !is_sapi));
        let sapi_flag = Arc::new(AtomicBool::new(is_sapi));
        let lang_vi_flag = Arc::new(AtomicBool::new(is_vi_lang));

        std::thread::Builder::new()
            .name("tts-worker".to_string())
            .spawn(move || unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let com_ok = hr.is_ok();
                let sapi_voice: Option<ISpVoice> =
                    CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok();
                if let Some(ref v) = sapi_voice {
                    let _ = v.SetRate(initial_rate.clamp(-10, 10));
                    let _ = v.SetVolume(100);
                }

                // Keep `audio_out` alive on the worker thread and recover cleanly if device changes
                let mut audio_out: Option<(OutputStream, OutputStreamHandle)> =
                    OutputStream::try_default().ok();

                let mut current_rate = initial_rate;
                let mut current_provider = initial_provider;
                let mut mp3_cache: HashMap<(String, String, i32), Vec<u8>> = HashMap::new();

                let mut last_spoken = String::new();
                let mut last_spoken_at = Instant::now() - Duration::from_secs(60);
                let mut deferred: VecDeque<TtsCommand> = VecDeque::new();

                loop {
                    let cmd = if let Some(c) = deferred.pop_front() {
                        c
                    } else {
                        match rx.blocking_recv() {
                            Some(c) => c,
                            None => break,
                        }
                    };

                    match cmd {
                        TtsCommand::Stop => {
                            deferred.clear();
                            continue;
                        }
                        TtsCommand::SetRate(rate) => {
                            current_rate = rate;
                            if let Some(ref v) = sapi_voice {
                                let _ = v.SetRate(rate.clamp(-10, 10));
                            }
                        }
                        TtsCommand::SetProvider(prov) => {
                            if prov != current_provider {
                                current_provider = prov;
                            }
                        }
                        TtsCommand::SetLanguage(_lang) => {}
                        TtsCommand::Speak {
                            mut text,
                            mut urgent,
                            mut enqueued_at,
                            mut max_age_ms,
                        } => {
                            // Drain any stale queued items; keep the latest urgent or most recent item
                            let mut stopped = false;
                            while let Ok(next_cmd) = rx.try_recv() {
                                match next_cmd {
                                    TtsCommand::Stop => {
                                        stopped = true;
                                        break;
                                    }
                                    TtsCommand::SetRate(rate) => {
                                        current_rate = rate;
                                        if let Some(ref v) = sapi_voice {
                                            let _ = v.SetRate(rate.clamp(-10, 10));
                                        }
                                    }
                                    TtsCommand::SetProvider(prov) => {
                                        if prov != current_provider {
                                            current_provider = prov;
                                        }
                                    }
                                    TtsCommand::SetLanguage(_lang) => {}
                                    TtsCommand::Speak {
                                        text: next_text,
                                        urgent: next_urgent,
                                        enqueued_at: next_at,
                                        max_age_ms: next_ttl,
                                    } => {
                                        if next_urgent || !urgent {
                                            text = next_text;
                                            urgent = next_urgent;
                                            enqueued_at = next_at;
                                            max_age_ms = next_ttl;
                                        }
                                    }
                                }
                            }

                            if stopped || !enabled_worker.load(Ordering::Relaxed) {
                                continue;
                            }

                            if max_age_ms > 0 && enqueued_at.elapsed().as_millis() as u64 > max_age_ms
                            {
                                continue;
                            }

                            let clean = sanitize_for_ssml(&text);
                            if clean.is_empty() {
                                continue;
                            }

                            let same_recent = clean.eq_ignore_ascii_case(&last_spoken)
                                && last_spoken_at.elapsed().as_secs() < 6;
                            if same_recent && !urgent {
                                continue;
                            }

                            let mut spoke_edge = false;
                            if let Some(vname) = voice_name_for_provider(&current_provider) {
                                let erate = edge_rate_from_ui_rate(current_rate);
                                let cache_key = (vname.to_string(), clean.clone(), erate);
                                let mp3_opt = if let Some(cached) = mp3_cache.get(&cache_key) {
                                    Some(cached.clone())
                                } else {
                                    let scfg = SpeechConfig {
                                        voice_name: vname.to_string(),
                                        audio_format: "audio-24khz-48kbitrate-mono-mp3"
                                            .to_string(),
                                        pitch: 0,
                                        rate: erate,
                                        volume: 0,
                                    };
                                    let fetched = synthesize_edge_fresh(connect, &clean, &scfg);
                                    if let Some(ref bytes) = fetched {
                                        if mp3_cache.len() >= 128 {
                                            mp3_cache.clear();
                                        }
                                        mp3_cache.insert(cache_key, bytes.clone());
                                    }
                                    fetched
                                };

                                if !enabled_worker.load(Ordering::Relaxed) {
                                    continue;
                                }

                                if let Some(mp3_bytes) = mp3_opt {
                                    let mut sink_opt = audio_out
                                        .as_ref()
                                        .and_then(|(_, h)| Sink::try_new(h).ok());
                                    if sink_opt.is_none() {
                                        audio_out = OutputStream::try_default().ok();
                                        sink_opt = audio_out
                                            .as_ref()
                                            .and_then(|(_, h)| Sink::try_new(h).ok());
                                    }
                                    if let (Some(sink), Ok(decoder)) = (
                                        sink_opt,
                                        Decoder::new_mp3(Cursor::new(mp3_bytes)),
                                    ) {
                                        sink.append(decoder);
                                        spoke_edge = true;
                                        last_spoken = clean.clone();
                                        last_spoken_at = Instant::now();

                                        while !sink.empty() {
                                            let mut interrupt = false;
                                            while let Ok(incoming) = rx.try_recv() {
                                                match &incoming {
                                                    TtsCommand::Stop => {
                                                        interrupt = true;
                                                        break;
                                                    }
                                                    TtsCommand::Speak { urgent: true, .. } => {
                                                        interrupt = true;
                                                        deferred.push_back(incoming);
                                                        break;
                                                    }
                                                    _ => deferred.push_back(incoming),
                                                }
                                            }
                                            if interrupt || !enabled_worker.load(Ordering::Relaxed)
                                            {
                                                sink.stop();
                                                break;
                                            }
                                            std::thread::sleep(Duration::from_millis(25));
                                        }
                                    }
                                }
                            }

                            // Never fall back to basic Windows English SAPI5 when an Edge Neural provider is active
                            if !spoke_edge && should_use_sapi_fallback(&current_provider) {
                                if let Some(ref v) = sapi_voice {
                                    let wide: Vec<u16> =
                                        clean.encode_utf16().chain(std::iter::once(0)).collect();
                                    let _ = v.Speak(
                                        PCWSTR(wide.as_ptr()),
                                        SPF_DEFAULT.0 as u32,
                                        None,
                                    );
                                    last_spoken = clean;
                                    last_spoken_at = Instant::now();
                                }
                            }
                        }
                    }
                }

                drop(sapi_voice);
                if com_ok {
                    CoUninitialize();
                }
            })
            .expect("failed to spawn TTS worker");

        Self {
            tx,
            enabled: enabled_flag,
            vietnamese_flag: vi_flag,
            current_provider_is_sapi: sapi_flag,
            current_lang_is_vi: lang_vi_flag,
        }
    }

    fn refresh_vietnamese_flag(&self) {
        let vi = self.current_lang_is_vi.load(Ordering::Relaxed)
            && !self.current_provider_is_sapi.load(Ordering::Relaxed);
        self.vietnamese_flag.store(vi, Ordering::Relaxed);
    }

    /// Non-blocking async TTS dispatch (<1ms). Never uses beep sounds.
    pub fn speak_async(&self, text: impl Into<String>, urgent: bool) {
        let ttl = if urgent { 15_000 } else { 20_000 };
        self.speak_async_with_ttl(text, urgent, ttl);
    }

    pub fn speak_async_with_ttl(&self, text: impl Into<String>, urgent: bool, max_age_ms: u64) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let _ = self.tx.send(TtsCommand::Speak {
            text: text.into(),
            urgent,
            enqueued_at: Instant::now(),
            max_age_ms,
        });
    }

    pub fn stop_current(&self) {
        let _ = self.tx.send(TtsCommand::Stop);
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_rate(&self, rate: i32) {
        let _ = self.tx.send(TtsCommand::SetRate(rate));
    }

    pub fn set_provider(&self, provider: String) {
        self.current_provider_is_sapi.store(
            voice_name_for_provider(&provider).is_none(),
            Ordering::Relaxed,
        );
        self.refresh_vietnamese_flag();
        let _ = self.tx.send(TtsCommand::SetProvider(provider));
    }

    pub fn set_language(&self, language: &str) {
        self.current_lang_is_vi
            .store(language.eq_ignore_ascii_case("vi"), Ordering::Relaxed);
        self.refresh_vietnamese_flag();
        let _ = self
            .tx
            .send(TtsCommand::SetLanguage(language.to_string()));
    }

    pub fn is_vietnamese(&self) -> bool {
        self.vietnamese_flag.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_and_voice_mapping() {
        assert_eq!(sanitize_for_ssml("  Đẩy <top> & lấy \"giáp\"\n"), "Đẩy top lấy giáp");
        assert!(voice_name_for_provider("edge_vi_female")
            .unwrap()
            .contains("HoaiMyNeural"));
        assert!(voice_name_for_provider("edge_vi_male")
            .unwrap()
            .contains("NamMinhNeural"));
        assert!(voice_name_for_provider("edge_multi_emma")
            .unwrap()
            .contains("EmmaMultilingualNeural"));
        assert!(voice_name_for_provider("edge_multi_andrew")
            .unwrap()
            .contains("AndrewMultilingualNeural"));
        assert!(voice_name_for_provider("edge_en_brian")
            .unwrap()
            .contains("BrianMultilingualNeural"));
        assert!(voice_name_for_provider("edge_en_ava")
            .unwrap()
            .contains("AvaMultilingualNeural"));
        assert!(voice_name_for_provider("sapi_en").is_none());
    }

    #[test]
    fn test_edge_provider_never_falls_back_to_sapi() {
        for provider in [
            "edge_vi_male",
            "edge_vi_female",
            "edge_multi_emma",
            "edge_multi_andrew",
            "edge_en_brian",
            "edge_en_ava",
        ] {
            assert!(
                !should_use_sapi_fallback(provider),
                "Edge provider {provider} must never fall back to Windows SAPI5"
            );
        }
        assert!(should_use_sapi_fallback("sapi_en"));
    }

    #[test]
    #[ignore = "Live network test for Microsoft Edge Neural VI TTS"]
    fn test_edge_tts_vietnamese_live() {
        ensure_rustls_provider();
        let t0 = Instant::now();
        let mut client = connect().expect("connect to edge tts");
        let connect_ms = t0.elapsed().as_millis();

        let t1 = Instant::now();
        let cfg = SpeechConfig {
            voice_name: voice_name_for_provider("edge_vi_female")
                .unwrap()
                .to_string(),
            audio_format: "audio-24khz-48kbitrate-mono-mp3".to_string(),
            pitch: 0,
            rate: 20,
            volume: 0,
        };
        let audio = client
            .synthesize("Đẩy lính lấy giáp trụ ngay", &cfg)
            .expect("synthesize vi-VN");
        let synth_ms = t1.elapsed().as_millis();
        println!(
            "Edge VI TTS connect={}ms synth={}ms total={}ms bytes={}",
            connect_ms,
            synth_ms,
            t0.elapsed().as_millis(),
            audio.audio_bytes.len()
        );
        assert!(audio.audio_bytes.len() > 500);

        let t2 = Instant::now();
        let audio2 = client
            .synthesize("TAB giùm mình", &cfg)
            .expect("synthesize cached warm ws");
        println!(
            "Edge VI TTS warm-ws synth={}ms bytes={}",
            t2.elapsed().as_millis(),
            audio2.audio_bytes.len()
        );
        assert!(audio2.audio_bytes.len() > 500);
    }
}
