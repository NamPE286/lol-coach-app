use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use image::{codecs::jpeg::JpegEncoder, RgbImage};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Once;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

static DPI_INIT: Once = Once::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    FullPrimary,
    MinimapQuarter,
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub file_path: PathBuf,
    #[allow(dead_code)]
    pub dir_path: PathBuf,
    pub preview_b64: String,
    #[allow(dead_code)]
    pub width: u32,
    #[allow(dead_code)]
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn compute_capture_rect(screen_w: i32, screen_h: i32, mode: CaptureMode) -> CaptureRect {
    let sw = screen_w.max(1);
    let sh = screen_h.max(1);
    match mode {
        CaptureMode::FullPrimary => CaptureRect {
            x: 0,
            y: 0,
            width: sw as u32,
            height: sh as u32,
        },
        // Bottom-right 1/4 quadrant of the primary monitor for fast minimap extraction
        CaptureMode::MinimapQuarter => {
            let x = sw / 2;
            let y = sh / 2;
            CaptureRect {
                x,
                y,
                width: (sw - x).max(1) as u32,
                height: (sh - y).max(1) as u32,
            }
        }
    }
}

pub fn captures_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("lol-coach-captures");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn capture_region(mode: CaptureMode, file_name: &str) -> Result<CaptureResult, String> {
    DPI_INIT.call_once(|| unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });

    let (screen_w, screen_h) = unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    };
    if screen_w <= 0 || screen_h <= 0 {
        return Err("Invalid primary screen dimensions".to_string());
    }

    let rect = compute_capture_rect(screen_w, screen_h, mode);
    let w = rect.width as i32;
    let h = rect.height as i32;

    let bgra = unsafe {
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.is_invalid() {
            return Err("GetDC failed".to_string());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_invalid() {
            ReleaseDC(HWND::default(), hdc_screen);
            return Err("CreateCompatibleDC failed".to_string());
        }

        let hbitmap = CreateCompatibleBitmap(hdc_screen, w, h);
        if hbitmap.is_invalid() {
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(HWND::default(), hdc_screen);
            return Err("CreateCompatibleBitmap failed".to_string());
        }

        let old_obj = SelectObject(hdc_mem, hbitmap);
        let blt_res = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, rect.x, rect.y, SRCCOPY);

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // Top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut buffer = vec![0u8; (w * h * 4) as usize];
        let lines = if blt_res.is_ok() {
            GetDIBits(
                hdc_mem,
                hbitmap,
                0,
                h as u32,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(hdc_mem, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        if blt_res.is_err() || lines == 0 {
            return Err("BitBlt / GetDIBits screen capture failed".to_string());
        }
        buffer
    };

    // Convert BGRA -> RGB
    let mut rgb = Vec::with_capacity((rect.width * rect.height * 3) as usize);
    for px in bgra.chunks_exact(4) {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }

    let img = RgbImage::from_raw(rect.width, rect.height, rgb)
        .ok_or_else(|| "Failed to build RGB image buffer".to_string())?;

    let mut jpeg_bytes = Vec::new();
    {
        let mut cursor = Cursor::new(&mut jpeg_bytes);
        let mut enc = JpegEncoder::new_with_quality(&mut cursor, 78);
        enc.encode_image(&img)
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
    }

    let dir = captures_dir();
    let final_path = dir.join(file_name);
    let tmp_path = dir.join(format!("{file_name}.tmp"));
    fs::write(&tmp_path, &jpeg_bytes).map_err(|e| format!("Write capture failed: {e}"))?;
    let _ = fs::rename(&tmp_path, &final_path).or_else(|_| fs::write(&final_path, &jpeg_bytes));

    // Create a smaller thumbnail for UI preview if full-screen
    let preview_b64 = if mode == CaptureMode::FullPrimary && rect.width > 960 {
        let thumb = image::DynamicImage::ImageRgb8(img).thumbnail(960, 540);
        let mut thumb_bytes = Vec::new();
        let mut cursor = Cursor::new(&mut thumb_bytes);
        let mut enc = JpegEncoder::new_with_quality(&mut cursor, 70);
        if enc.encode_image(&thumb).is_ok() {
            BASE64.encode(&thumb_bytes)
        } else {
            BASE64.encode(&jpeg_bytes)
        }
    } else {
        BASE64.encode(&jpeg_bytes)
    };

    Ok(CaptureResult {
        file_path: final_path,
        dir_path: dir,
        preview_b64,
        width: rect.width,
        height: rect.height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bottom_right_quarter_rect_1080p() {
        let rect = compute_capture_rect(1920, 1080, CaptureMode::MinimapQuarter);
        assert_eq!(rect.x, 960);
        assert_eq!(rect.y, 540);
        assert_eq!(rect.width, 960);
        assert_eq!(rect.height, 540);
    }

    #[test]
    fn test_full_primary_rect_1440p() {
        let rect = compute_capture_rect(2560, 1440, CaptureMode::FullPrimary);
        assert_eq!(rect.x, 0);
        assert_eq!(rect.y, 0);
        assert_eq!(rect.width, 2560);
        assert_eq!(rect.height, 1440);
    }
}
