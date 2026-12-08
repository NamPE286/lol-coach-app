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
    Speak { text: String, urgent: bool },
    SetRate(i32),
    SetProvider(String),
}

#[derive(Clone)]
pub struct TtsEngine {
    tx: mpsc::UnboundedSender<TtsCommand>,
    enabled: Arc<AtomicBool>,
    vietnamese_flag: Arc<AtomicBool>,
}

pub fn voice_name_for_provider(provider: &str) -> Option<&'static str> {
    match provider {
        "edge_vi_male" => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, NamMinhNeural)"),
        "edge_vi_female" => Some("Microsoft Server Speech Text to Speech Voice (vi-VN, HoaiMyNeural)"),
        "edge_multi_emma" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, EmmaMultilingualNeural)")
        }
        "edge_multi_andrew" => {
            Some("Microsoft Server Speech Text to Speech Voice (en-US, AndrewMultilingualNeural)")
        }
        _ => None,
    }
}

pub fn provider_is_vietnamese(provider: &str) -> bool {
    voice_name_for_provider(provider).is_some()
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

const PREWARM_PHRASES_VI: &[&str] = &[
    "TAB giùm mình",
    "OK",
    "Xem tin nhắn coach",
    "Máu yếu, biến về ngay",
    "Vào trận rồi",
    "Hết trận, xem tổng kết",
];

fn synthesize_edge_with_reconnect<T>(
    client_slot: &mut Option<msedge_tts::tts::client::MSEdgeTTSClient<T>>,
    connect_fn: impl Fn() -> Result<msedge_tts::tts::client::MSEdgeTTSClient<T>, msedge_tts::error::Error>,
    text: &str,
    cfg: &SpeechConfig,
) -> Option<Vec<u8>>
where
    T: std::io::Read + std::io::Write,
{
    for _attempt in 0..2 {
        if client_slot.is_none() {
            *client_slot = connect_fn().ok();
        }
        if let Some(ref mut client) = client_slot {
            match client.synthesize(text, cfg) {
                Ok(audio) if !audio.audio_bytes.is_empty() => {
                    return Some(audio.audio_bytes);
                }
                _ => {
                    *client_slot = None;
                }
            }
        }
    }
    None
}

impl TtsEngine {
    pub fn new(enabled: bool, initial_rate: i32, initial_provider: String) -> Self {
        ensure_rustls_provider();
        let (tx, mut rx) = mpsc::unbounded_channel::<TtsCommand>();
        let enabled_flag = Arc::new(AtomicBool::new(enabled));
        let enabled_worker = enabled_flag.clone();
        let vi_flag = Arc::new(AtomicBool::new(provider_is_vietnamese(&initial_provider)));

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

                // Keep `_audio_stream` alive on the worker thread for rodio playback
                let audio_out: Option<(OutputStream, OutputStreamHandle)> =
                    OutputStream::try_default().ok();
                let stream_handle = audio_out.as_ref().map(|(_, h)| h);

                let mut current_rate = initial_rate;
                let mut current_provider = initial_provider;
                let mut edge_client = None;
                let mut mp3_cache: HashMap<(String, String, i32), Vec<u8>> = HashMap::new();
                let mut prewarm_idx: usize = 0;

                let mut last_spoken = String::new();
                let mut last_spoken_at = Instant::now() - Duration::from_secs(60);
                let mut deferred: VecDeque<TtsCommand> = VecDeque::new();

                // Background pre-warm common phrases only while rx is empty
                let try_prewarm_step = |provider: &str,
                                            rate: i32,
                                            idx: &mut usize,
                                            edge_cli: &mut Option<_>,
                                            cache: &mut HashMap<(String, String, i32), Vec<u8>>| {
                    let Some(vname) = voice_name_for_provider(provider) else {
                        return;
                    };
                    if *idx >= PREWARM_PHRASES_VI.len() {
                        return;
                    }
                    let phrase = sanitize_for_ssml(PREWARM_PHRASES_VI[*idx]);
                    *idx += 1;
                    let erate = edge_rate_from_ui_rate(rate);
                    let key = (vname.to_string(), phrase.clone(), erate);
                    if cache.contains_key(&key) {
                        return;
                    }
                    let scfg = SpeechConfig {
                        voice_name: vname.to_string(),
                        audio_format: "audio-24khz-48kbitrate-mono-mp3".to_string(),
                        pitch: 0,
                        rate: erate,
                        volume: 0,
                    };
                    if let Some(bytes) =
                        synthesize_edge_with_reconnect(edge_cli, connect, &phrase, &scfg)
                    {
                        if cache.len() >= 128 {
                            cache.clear();
                        }
                        cache.insert(key, bytes);
                    }
                };

                loop {
                    // Opportunistically pre-warm one phrase if idle and nothing waiting in queue
                    if deferred.is_empty()
                        && rx.is_empty()
                        && prewarm_idx < PREWARM_PHRASES_VI.len()
                        && voice_name_for_provider(&current_provider).is_some()
                    {
                        try_prewarm_step(
                            &current_provider,
                            current_rate,
                            &mut prewarm_idx,
                            &mut edge_client,
                            &mut mp3_cache,
                        );
                        continue;
                    }

                    let cmd = if let Some(c) = deferred.pop_front() {
                        c
                    } else {
                        match rx.blocking_recv() {
                            Some(c) => c,
                            None => break,
                        }
                    };

                    match cmd {
                        TtsCommand::SetRate(rate) => {
                            current_rate = rate;
                            if let Some(ref v) = sapi_voice {
                                let _ = v.SetRate(rate.clamp(-10, 10));
                            }
                        }
                        TtsCommand::SetProvider(prov) => {
                            if prov != current_provider {
                                current_provider = prov;
                                prewarm_idx = 0;
                            }
                        }
                        TtsCommand::Speak {
                            mut text,
                            mut urgent,
                        } => {
                            // Drain any stale queued items; keep the latest urgent or most recent item
                            while let Ok(next_cmd) = rx.try_recv() {
                                match next_cmd {
                                    TtsCommand::SetRate(rate) => {
                                        current_rate = rate;
                                        if let Some(ref v) = sapi_voice {
                                            let _ = v.SetRate(rate.clamp(-10, 10));
                                        }
                                    }
                                    TtsCommand::SetProvider(prov) => {
                                        if prov != current_provider {
                                            current_provider = prov;
                                            prewarm_idx = 0;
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
                            if let (Some(vname), Some(handle)) =
                                (voice_name_for_provider(&current_provider), stream_handle)
                            {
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
                                    let fetched = synthesize_edge_with_reconnect(
                                        &mut edge_client,
                                        connect,
                                        &clean,
                                        &scfg,
                                    );
                                    if let Some(ref bytes) = fetched {
                                        if mp3_cache.len() >= 128 {
                                            mp3_cache.clear();
                                        }
                                        mp3_cache.insert(cache_key, bytes.clone());
                                    }
                                    fetched
                                };

                                if let Some(mp3_bytes) = mp3_opt {
                                    if let (Ok(sink), Ok(decoder)) = (
                                        Sink::try_new(handle),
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

                            if !spoke_edge {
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

    pub fn set_provider(&self, provider: String) {
        self.vietnamese_flag
            .store(provider_is_vietnamese(&provider), Ordering::Relaxed);
        let _ = self.tx.send(TtsCommand::SetProvider(provider));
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
        assert!(provider_is_vietnamese("edge_vi_female"));
        assert!(provider_is_vietnamese("edge_vi_male"));
        assert!(provider_is_vietnamese("edge_multi_emma"));
        assert!(provider_is_vietnamese("edge_multi_andrew"));
        assert!(!provider_is_vietnamese("sapi_en"));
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
        assert!(voice_name_for_provider("sapi_en").is_none());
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
