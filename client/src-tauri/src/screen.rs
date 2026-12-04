//! High-speed Win32 GDI primary display capture, frame change detection, and JPEG encoding.

use anyhow::{bail, ensure, Context, Result};
use image::{codecs::jpeg::JpegEncoder, ColorType};
use std::{
    ffi::c_void,
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
        ReleaseDC, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HBITMAP, HDC, HGDIOBJ, RGBQUAD,
        SRCCOPY,
    },
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
};

const MAX_FRAME_WIDTH: u32 = 1920;
const MAX_FRAME_HEIGHT: u32 = 1080;
const SHARP_JPEG_QUALITY: u8 = 80;
const TARGET_CAPTURE_INTERVAL: Duration = Duration::from_millis(16);
const UNCHANGED_WAIT_TIMEOUT: Duration = Duration::from_millis(24);
const IDLE_PAUSE_AFTER_MS: u64 = 800;

#[derive(Clone)]
pub struct EncodedFrame {
    pub seq: u64,
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub enum FrameUpdate {
    Image(Arc<EncodedFrame>),
    Unchanged,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn scaled_dimensions(src_w: u32, src_h: u32) -> (u32, u32) {
    if src_w <= MAX_FRAME_WIDTH && src_h <= MAX_FRAME_HEIGHT {
        return (src_w.max(1), src_h.max(1));
    }
    let scale_w = MAX_FRAME_WIDTH as f64 / src_w as f64;
    let scale_h = MAX_FRAME_HEIGHT as f64 / src_h as f64;
    let scale = scale_w.min(scale_h);
    let dst_w = ((src_w as f64 * scale).round() as u32).clamp(1, MAX_FRAME_WIDTH);
    let dst_h = ((src_h as f64 * scale).round() as u32).clamp(1, MAX_FRAME_HEIGHT);
    (dst_w, dst_h)
}

/// Converts tightly packed top-down BGRA pixels into RGB bytes without reallocating `rgb_buf`.
pub fn bgra_to_rgb(bgra: &[u8], rgb_buf: &mut Vec<u8>) {
    rgb_buf.clear();
    rgb_buf.reserve((bgra.len() / 4) * 3);
    let (chunks, _) = bgra.as_chunks::<4>();
    for px in chunks {
        rgb_buf.extend_from_slice(&[px[2], px[1], px[0]]);
    }
}

/// Reusable Win32 GDI DIB-section capturer avoiding per-frame DC/bitmap/row allocations.
struct FastCapturer {
    screen_dc: HDC,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *const u8,
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
}

// `FastCapturer` stays pinned inside its capture thread/blocking call and owns its GDI handles exclusively.
unsafe impl Send for FastCapturer {}

impl FastCapturer {
    fn new() -> Result<Self> {
        let src_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let src_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        ensure!(src_w > 0 && src_h > 0, "No hay monitor principal");

        let (src_w, src_h) = (src_w as u32, src_h as u32);
        let (dst_w, dst_h) = scaled_dimensions(src_w, src_h);

        let screen_dc = unsafe { GetDC(ptr::null_mut() as HWND) };
        ensure!(!screen_dc.is_null(), "No se pudo abrir DC de pantalla");

        let mem_dc = unsafe { CreateCompatibleDC(screen_dc) };
        if mem_dc.is_null() {
            unsafe { ReleaseDC(ptr::null_mut(), screen_dc) };
            bail!("No se pudo crear DC compatible");
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: dst_w as i32,
                biHeight: -(dst_h as i32), // Top-down DIB avoids vertical row flipping
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD {
                rgbBlue: 0,
                rgbGreen: 0,
                rgbRed: 0,
                rgbReserved: 0,
            }; 1],
        };

        let mut bits_ptr: *mut c_void = ptr::null_mut();
        let bitmap = unsafe {
            CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits_ptr,
                ptr::null_mut(),
                0,
            )
        };
        if bitmap.is_null() || bits_ptr.is_null() {
            if !bitmap.is_null() {
                unsafe { DeleteObject(bitmap as HGDIOBJ) };
            }
            unsafe {
                DeleteDC(mem_dc);
                ReleaseDC(ptr::null_mut(), screen_dc);
            }
            bail!("No se pudo asignar DIB de captura");
        }

        let old_obj = unsafe { SelectObject(mem_dc, bitmap as HGDIOBJ) };
        if dst_w != src_w || dst_h != src_h {
            unsafe {
                SetStretchBltMode(mem_dc, HALFTONE);
                SetBrushOrgEx(mem_dc, 0, 0, ptr::null_mut());
            }
        }

        Ok(Self {
            screen_dc,
            mem_dc,
            bitmap,
            old_obj,
            bits: bits_ptr as *const u8,
            src_w,
            src_h,
            dst_w,
            dst_h,
        })
    }

    fn matches_current_desktop(&self) -> bool {
        let cur_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let cur_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        cur_w > 0 && cur_h > 0 && cur_w as u32 == self.src_w && cur_h as u32 == self.src_h
    }

    fn capture_bgra(&self) -> Result<&[u8]> {
        let ok = if self.dst_w == self.src_w && self.dst_h == self.src_h {
            unsafe {
                BitBlt(
                    self.mem_dc,
                    0,
                    0,
                    self.dst_w as i32,
                    self.dst_h as i32,
                    self.screen_dc,
                    0,
                    0,
                    SRCCOPY,
                )
            }
        } else {
            unsafe {
                StretchBlt(
                    self.mem_dc,
                    0,
                    0,
                    self.dst_w as i32,
                    self.dst_h as i32,
                    self.screen_dc,
                    0,
                    0,
                    self.src_w as i32,
                    self.src_h as i32,
                    SRCCOPY,
                )
            }
        };
        ensure!(ok != 0, "Error capturando la pantalla (GDI)");
        unsafe { GdiFlush() };
        let byte_len = (self.dst_w * self.dst_h * 4) as usize;
        Ok(unsafe { std::slice::from_raw_parts(self.bits, byte_len) })
    }
}

impl Drop for FastCapturer {
    fn drop(&mut self) {
        unsafe {
            if !self.old_obj.is_null() {
                SelectObject(self.mem_dc, self.old_obj);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap as HGDIOBJ);
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
            }
            if !self.screen_dc.is_null() {
                ReleaseDC(ptr::null_mut(), self.screen_dc);
            }
        }
    }
}

fn encode_bgra_jpeg(
    bgra: &[u8],
    width: u32,
    height: u32,
    quality: u8,
    rgb_buf: &mut Vec<u8>,
) -> Result<Vec<u8>> {
    bgra_to_rgb(bgra, rgb_buf);
    let mut jpeg = Vec::with_capacity(96 * 1024);
    JpegEncoder::new_with_quality(&mut jpeg, quality).encode(
        rgb_buf,
        width,
        height,
        ColorType::Rgb8,
    )?;
    Ok(jpeg)
}

/// Captures one crisp primary monitor frame and encodes it as JPEG.
pub fn capture_primary_screen() -> Result<(Vec<u8>, u32, u32)> {
    let capturer = FastCapturer::new()?;
    let bgra = capturer.capture_bgra()?;
    let mut rgb_buf = Vec::new();
    let jpeg = encode_bgra_jpeg(
        bgra,
        capturer.dst_w,
        capturer.dst_h,
        SHARP_JPEG_QUALITY,
        &mut rgb_buf,
    )?;
    Ok((jpeg, capturer.dst_w, capturer.dst_h))
}

/// Asynchronous background capture producer with unchanged-frame skipping and up to ~60 FPS pacing.
pub struct ScreenFeed {
    stop: Arc<AtomicBool>,
    last_request_ms: Arc<AtomicU64>,
    rx: watch::Receiver<Option<Arc<EncodedFrame>>>,
    last_sent_seq: u64,
}

impl ScreenFeed {
    /// Starts the dedicated background screen capture loop for an authorized screen session.
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let last_request_ms = Arc::new(AtomicU64::new(now_millis()));
        let (tx, rx) = watch::channel::<Option<Arc<EncodedFrame>>>(None);

        let stop_bg = stop.clone();
        let last_req_bg = last_request_ms.clone();

        std::thread::spawn(move || {
            let mut seq = 0u64;
            let mut capturer: Option<FastCapturer> = None;
            let mut prev_bgra: Vec<u8> = Vec::new();
            let mut rgb_buf: Vec<u8> = Vec::with_capacity(1920 * 1080 * 3);

            while !stop_bg.load(Ordering::Relaxed) {
                if now_millis().saturating_sub(last_req_bg.load(Ordering::Relaxed))
                    > IDLE_PAUSE_AFTER_MS
                {
                    std::thread::sleep(Duration::from_millis(60));
                    continue;
                }

                let tick = Instant::now();
                let need_recreate = capturer
                    .as_ref()
                    .map(|c| !c.matches_current_desktop())
                    .unwrap_or(true);
                if need_recreate {
                    capturer = FastCapturer::new().ok();
                    prev_bgra.clear();
                }

                if let Some(ref cap) = capturer {
                    match cap.capture_bgra() {
                        Ok(bgra) => {
                            if prev_bgra.len() != bgra.len() || prev_bgra.as_slice() != bgra {
                                prev_bgra.resize(bgra.len(), 0);
                                prev_bgra.copy_from_slice(bgra);

                                if let Ok(jpeg) = encode_bgra_jpeg(
                                    bgra,
                                    cap.dst_w,
                                    cap.dst_h,
                                    SHARP_JPEG_QUALITY,
                                    &mut rgb_buf,
                                ) {
                                    seq += 1;
                                    let _ = tx.send(Some(Arc::new(EncodedFrame {
                                        seq,
                                        jpeg,
                                        width: cap.dst_w,
                                        height: cap.dst_h,
                                    })));
                                }
                            }
                        }
                        Err(_) => {
                            capturer = None;
                            prev_bgra.clear();
                        }
                    }
                }

                let elapsed = tick.elapsed();
                if elapsed < TARGET_CAPTURE_INTERVAL {
                    std::thread::sleep(TARGET_CAPTURE_INTERVAL - elapsed);
                }
            }
        });

        Self {
            stop,
            last_request_ms,
            rx,
            last_sent_seq: 0,
        }
    }

    /// Returns a fresh frame immediately if available, or `Unchanged` after a short wait when idle.
    pub async fn next_frame(&mut self) -> Result<FrameUpdate> {
        self.last_request_ms.store(now_millis(), Ordering::Relaxed);

        if let Some(frame) = self.rx.borrow().clone() {
            if frame.seq > self.last_sent_seq {
                self.last_sent_seq = frame.seq;
                return Ok(FrameUpdate::Image(frame));
            }
        }

        let wait_timeout = if self.last_sent_seq == 0 {
            Duration::from_millis(400)
        } else {
            UNCHANGED_WAIT_TIMEOUT
        };

        let wait_result = tokio::time::timeout(wait_timeout, async {
            loop {
                self.rx.changed().await?;
                if let Some(frame) = self.rx.borrow().clone() {
                    if frame.seq > self.last_sent_seq {
                        return Ok::<Arc<EncodedFrame>, anyhow::Error>(frame);
                    }
                }
            }
        })
        .await;

        if let Ok(Ok(frame)) = wait_result {
            self.last_sent_seq = frame.seq;
            return Ok(FrameUpdate::Image(frame));
        }

        if self.last_sent_seq > 0 {
            return Ok(FrameUpdate::Unchanged);
        }

        let (jpeg, width, height) = tokio::task::spawn_blocking(capture_primary_screen)
            .await
            .context("Error al capturar pantalla")??;
        self.last_sent_seq += 1;
        Ok(FrameUpdate::Image(Arc::new(EncodedFrame {
            seq: self.last_sent_seq,
            jpeg,
            width,
            height,
        })))
    }
}

impl Drop for ScreenFeed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
