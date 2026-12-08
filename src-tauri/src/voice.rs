use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

pub fn voice_temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("lol_coach_voice");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn key_name_to_vk(key: &str) -> Option<i32> {
    let norm = key.trim().to_lowercase();
    match norm.as_str() {
        "mouse3" | "middle" | "mbutton" => Some(0x04),
        "mouse4" | "xbutton1" => Some(0x05),
        "mouse5" | "xbutton2" => Some(0x06),
        "capslock" => Some(0x14),
        "space" => Some(0x20),
        "~" | "`" | "backquote" | "grave" => Some(0xC0),
        "lshift" | "shift" => Some(0xA0),
        "lctrl" | "ctrl" => Some(0xA2),
        "rctrl" => Some(0xA3),
        "lalt" | "alt" => Some(0xA4),
        "ralt" => Some(0xA5),
        "insert" => Some(0x2D),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "pageup" => Some(0x21),
        "pagedown" => Some(0x22),
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f5" => Some(0x74),
        "f6" => Some(0x75),
        "f7" => Some(0x76),
        "f8" => Some(0x77),
        "f9" => Some(0x78),
        "f10" => Some(0x79),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        _ => {
            let bytes = norm.as_bytes();
            if bytes.len() == 1 {
                let b = bytes[0];
                if b.is_ascii_lowercase() {
                    return Some((b.to_ascii_uppercase()) as i32);
                }
                if b.is_ascii_digit() {
                    return Some(b as i32);
                }
            }
            None
        }
    }
}

pub fn is_mouse_vk(vk: i32) -> bool {
    matches!(vk, 0x04 | 0x05 | 0x06)
}

const BINDABLE_KEYS: &[(&str, i32)] = &[
    ("mouse3", 0x04),
    ("mouse4", 0x05),
    ("mouse5", 0x06),
    ("capslock", 0x14),
    ("backquote", 0xC0),
    ("space", 0x20),
    ("lshift", 0xA0),
    ("lctrl", 0xA2),
    ("rctrl", 0xA3),
    ("lalt", 0xA4),
    ("ralt", 0xA5),
    ("insert", 0x2D),
    ("home", 0x24),
    ("end", 0x23),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("f1", 0x70),
    ("f2", 0x71),
    ("f3", 0x72),
    ("f4", 0x73),
    ("f5", 0x74),
    ("f6", 0x75),
    ("f7", 0x76),
    ("f8", 0x77),
    ("f9", 0x78),
    ("f10", 0x79),
    ("f11", 0x7A),
    ("f12", 0x7B),
    ("a", 0x41),
    ("b", 0x42),
    ("c", 0x43),
    ("d", 0x44),
    ("e", 0x45),
    ("f", 0x46),
    ("g", 0x47),
    ("h", 0x48),
    ("i", 0x49),
    ("j", 0x4A),
    ("k", 0x4B),
    ("l", 0x4C),
    ("m", 0x4D),
    ("n", 0x4E),
    ("o", 0x4F),
    ("p", 0x50),
    ("q", 0x51),
    ("r", 0x52),
    ("s", 0x53),
    ("t", 0x54),
    ("u", 0x55),
    ("v", 0x56),
    ("w", 0x57),
    ("x", 0x58),
    ("y", 0x59),
    ("z", 0x5A),
    ("0", 0x30),
    ("1", 0x31),
    ("2", 0x32),
    ("3", 0x33),
    ("4", 0x34),
    ("5", 0x35),
    ("6", 0x36),
    ("7", 0x37),
    ("8", 0x38),
    ("9", 0x39),
];

fn vk_is_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn capture_next_ptt_key_blocking(timeout_ms: u64) -> Option<String> {
    // 1. Wait up to 1.5s for any initially pressed keys/buttons (e.g. left click on Bind button) to release
    let release_start = Instant::now();
    while release_start.elapsed() < Duration::from_millis(1500) {
        let any_down = vk_is_down(0x01)
            || vk_is_down(0x02)
            || vk_is_down(0x1B)
            || BINDABLE_KEYS.iter().any(|(_, vk)| vk_is_down(*vk));
        if !any_down {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    // 2. Poll until user presses a bindable key/mouse button or Escape to cancel
    let wait_start = Instant::now();
    let max_dur = Duration::from_millis(timeout_ms);
    let mut prev_down = vec![false; BINDABLE_KEYS.len()];

    while wait_start.elapsed() < max_dur {
        if vk_is_down(0x1B) {
            return None;
        }
        for (idx, (name, vk)) in BINDABLE_KEYS.iter().enumerate() {
            let down = vk_is_down(*vk);
            if down && !prev_down[idx] {
                return Some((*name).to_string());
            }
            prev_down[idx] = down;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

pub fn resample_to_16k_mono(input: &[f32], channels: usize, src_rate: u32) -> Vec<i16> {
    let ch = channels.max(1);
    let frame_count = input.len() / ch;
    if frame_count == 0 || src_rate == 0 {
        return Vec::new();
    }

    let mut mono = Vec::with_capacity(frame_count);
    for frame in input.chunks_exact(ch) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum / ch as f32);
    }

    let target_rate = 16_000.0f64;
    let src_r = src_rate as f64;
    let out_len = ((frame_count as f64) * target_rate / src_r).round().max(1.0) as usize;
    let ratio = src_r / target_rate;

    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = (i as f64) * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = mono.get(idx).copied().unwrap_or(0.0);
        let s1 = mono.get(idx + 1).copied().unwrap_or(s0);
        let val = (s0 + (s1 - s0) * frac).clamp(-1.0, 1.0);
        out.push((val * 32767.0).round() as i16);
    }
    out
}

pub fn write_wav_16k_mono(path: &Path, samples: &[i16]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create voice dir: {e}"))?;
    }
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format = 1
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono = 1 channel
    buf.extend_from_slice(&16_000u32.to_le_bytes()); // Sample rate = 16kHz
    buf.extend_from_slice(&32_000u32.to_le_bytes()); // Byte rate = 16000 * 1 * 2
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align = 2 bytes
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample = 16
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }

    let mut file = fs::File::create(path).map_err(|e| format!("Failed to create wav file: {e}"))?;
    file.write_all(&buf)
        .map_err(|e| format!("Failed to write wav file: {e}"))?;
    Ok(())
}

pub struct RecordingHandle {
    stop_flag: Arc<AtomicBool>,
    join_handle: std::thread::JoinHandle<Result<(Vec<i16>, u64), String>>,
}

pub fn start_recording() -> Result<RecordingHandle, String> {
    let host = cpal::default_host();
    if host.default_input_device().is_none() {
        return Err("No default microphone input device found".to_string());
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);

    let join_handle = std::thread::spawn(move || -> Result<(Vec<i16>, u64), String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "No default microphone input device found".to_string())?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("Microphone config error: {e}"))?;
        let channels = supported.channels() as usize;
        let sample_rate = supported.sample_rate().0;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();

        let captured: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::with_capacity(
            (sample_rate as usize) * channels.max(1) * 4,
        )));
        let cap_cb = Arc::clone(&captured);
        let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let err_cb = Arc::clone(&err_slot);

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    if let Ok(mut guard) = cap_cb.lock() {
                        guard.extend_from_slice(data);
                    }
                },
                move |err| {
                    if let Ok(mut e) = err_cb.lock() {
                        *e = Some(err.to_string());
                    }
                },
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    if let Ok(mut guard) = cap_cb.lock() {
                        guard.extend(data.iter().map(|&s| s as f32 / 32768.0));
                    }
                },
                move |err| {
                    if let Ok(mut e) = err_cb.lock() {
                        *e = Some(err.to_string());
                    }
                },
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    if let Ok(mut guard) = cap_cb.lock() {
                        guard.extend(data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0));
                    }
                },
                move |err| {
                    if let Ok(mut e) = err_cb.lock() {
                        *e = Some(err.to_string());
                    }
                },
                None,
            ),
            other => {
                return Err(format!("Unsupported microphone sample format: {other:?}"));
            }
        }
        .map_err(|e| format!("Failed to build audio input stream: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start microphone capture: {e}"))?;

        let started = Instant::now();
        while !stop_clone.load(Ordering::Relaxed) && started.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(20));
        }

        let duration_ms = started.elapsed().as_millis() as u64;
        drop(stream);

        if let Ok(err_guard) = err_slot.lock() {
            if let Some(ref e) = *err_guard {
                if captured.lock().map(|g| g.is_empty()).unwrap_or(true) {
                    return Err(format!("Microphone stream error: {e}"));
                }
            }
        }

        let raw = captured.lock().map(|g| g.clone()).unwrap_or_default();
        let resampled = resample_to_16k_mono(&raw, channels, sample_rate);
        Ok((resampled, duration_ms))
    });

    Ok(RecordingHandle {
        stop_flag,
        join_handle,
    })
}

pub fn stop_recording(handle: RecordingHandle) -> Result<Option<(PathBuf, u64)>, String> {
    handle.stop_flag.store(true, Ordering::Relaxed);
    let (samples, duration_ms) = handle
        .join_handle
        .join()
        .map_err(|_| "Voice recorder thread panicked".to_string())??;

    if duration_ms < 250 || samples.is_empty() {
        return Ok(None);
    }

    let peak = samples
        .iter()
        .map(|s| s.saturating_abs())
        .max()
        .unwrap_or(0);
    if peak < 180 {
        return Ok(None);
    }

    let wav_path = voice_temp_dir().join("voice_latest.wav");
    write_wav_16k_mono(&wav_path, &samples)?;
    Ok(Some((wav_path, duration_ms)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_name_to_vk_and_defaults() {
        assert_eq!(key_name_to_vk("mouse3"), Some(0x04));
        assert_eq!(key_name_to_vk("Mouse4"), Some(0x05));
        assert_eq!(key_name_to_vk("MOUSE5"), Some(0x06));
        assert!(is_mouse_vk(0x04));
        assert!(!is_mouse_vk(0x56));
        assert_eq!(key_name_to_vk("v"), Some(0x56));
        assert_eq!(key_name_to_vk("backquote"), Some(0xC0));
        assert_eq!(key_name_to_vk("F5"), Some(0x74));
        assert_eq!(key_name_to_vk("invalid_key_xyz"), None);
    }

    #[test]
    fn test_resample_and_write_wav_header() {
        // 1 second of 48kHz stereo sine-ish -> 16k mono
        let mut stereo = Vec::with_capacity(48_000 * 2);
        for i in 0..48_000 {
            let val = ((i as f32) * 0.05).sin() * 0.5;
            stereo.push(val);
            stereo.push(val);
        }
        let mono_16k = resample_to_16k_mono(&stereo, 2, 48_000);
        assert_eq!(mono_16k.len(), 16_000);

        let path = voice_temp_dir().join("test_unit_wav.wav");
        write_wav_16k_mono(&path, &mono_16k).expect("write wav");
        let bytes = fs::read(&path).expect("read wav");
        let _ = fs::remove_file(&path);

        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 44 + 16_000 * 2);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 1);
    }
}
