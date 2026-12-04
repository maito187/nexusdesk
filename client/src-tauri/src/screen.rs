//! Primary display capture, fast integer scaling, JPEG compression, and background frame feed.

use anyhow::{Context, Result};
use image::{codecs::jpeg::JpegEncoder, ColorType};
use screenshots::Screen;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{watch, Notify};

const MAX_FRAME_WIDTH: u32 = 1280;
const MAX_FRAME_HEIGHT: u32 = 720;
const JPEG_QUALITY: u8 = 62;
const TARGET_CAPTURE_INTERVAL: Duration = Duration::from_millis(28);
const IDLE_PAUSE_AFTER: u64 = 800;
const DISPLAY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct EncodedFrame {
    pub seq: u64,
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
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

/// Converts RGBA pixels into a tightly packed RGB buffer, downscaling with integer index mapping when needed.
fn rgba_to_scaled_rgb(rgba: &[u8], src_w: u32, src_h: u32, rgb_buf: &mut Vec<u8>) -> (u32, u32) {
    let (dst_w, dst_h) = scaled_dimensions(src_w, src_h);
    rgb_buf.clear();
    rgb_buf.reserve((dst_w * dst_h * 3) as usize);

    if dst_w == src_w && dst_h == src_h {
        let (chunks, _) = rgba.as_chunks::<4>();
        for px in chunks {
            rgb_buf.extend_from_slice(&px[..3]);
        }
        return (dst_w, dst_h);
    }

    let x_map: Vec<usize> = (0..dst_w)
        .map(|dx| ((dx as u64 * src_w as u64) / dst_w as u64) as usize * 4)
        .collect();
    let src_stride = src_w as usize * 4;

    for dy in 0..dst_h {
        let sy = ((dy as u64 * src_h as u64) / dst_h as u64) as usize;
        let row = &rgba[sy * src_stride..(sy + 1) * src_stride];
        for &sx_off in &x_map {
            rgb_buf.extend_from_slice(&row[sx_off..sx_off + 3]);
        }
    }

    (dst_w, dst_h)
}

/// Captures the primary monitor, scales it to fit 1280x720, and encodes it as JPEG.
pub fn capture_primary_screen() -> Result<(Vec<u8>, u32, u32)> {
    let screen = Screen::all()?
        .into_iter()
        .find(|s| s.display_info.is_primary)
        .context("No hay monitor principal")?;

    let capture = screen.capture()?;
    let (src_w, src_h) = capture.dimensions();
    let raw = capture.into_raw();

    let mut rgb_buf = Vec::new();
    let (dst_w, dst_h) = rgba_to_scaled_rgb(&raw, src_w, src_h, &mut rgb_buf);

    let mut jpeg = Vec::with_capacity(64 * 1024);
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode(
        &rgb_buf,
        dst_w,
        dst_h,
        ColorType::Rgb8,
    )?;

    Ok((jpeg, dst_w, dst_h))
}

/// Asynchronous background screen capture producer so TCP/Noise input is never stalled by encoding.
pub struct ScreenFeed {
    stop: Arc<AtomicBool>,
    last_request_ms: Arc<AtomicU64>,
    wake: Arc<Notify>,
    rx: watch::Receiver<Option<Arc<EncodedFrame>>>,
    last_sent_seq: u64,
}

impl ScreenFeed {
    /// Starts a dedicated background capture loop for an authorized screen session.
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let last_request_ms = Arc::new(AtomicU64::new(now_millis()));
        let wake = Arc::new(Notify::new());
        let (tx, rx) = watch::channel::<Option<Arc<EncodedFrame>>>(None);

        let stop_bg = stop.clone();
        let last_req_bg = last_request_ms.clone();
        let wake_bg = wake.clone();

        tokio::spawn(async move {
            let mut seq = 0u64;
            let mut rgb_buf = Vec::with_capacity(1280 * 720 * 3);
            let mut cached_screen: Option<(Screen, Instant)> = None;

            while !stop_bg.load(Ordering::Relaxed) {
                if now_millis().saturating_sub(last_req_bg.load(Ordering::Relaxed))
                    > IDLE_PAUSE_AFTER
                {
                    tokio::select! {
                        _ = wake_bg.notified() => {}
                        _ = tokio::time::sleep(Duration::from_millis(250)) => {}
                    }
                    continue;
                }

                let tick = Instant::now();
                let (result, next_rgb, next_screen) = tokio::task::spawn_blocking(move || {
                    let screen = match cached_screen {
                        Some((s, at)) if at.elapsed() < DISPLAY_REFRESH_INTERVAL => Some(s),
                        _ => Screen::all()
                            .ok()
                            .and_then(|all| all.into_iter().find(|s| s.display_info.is_primary)),
                    };

                    let res = (|| -> Result<(Vec<u8>, u32, u32)> {
                        let primary = screen.context("No hay monitor principal")?;
                        let capture = primary.capture()?;
                        let (src_w, src_h) = capture.dimensions();
                        let raw = capture.into_raw();
                        let (dst_w, dst_h) = rgba_to_scaled_rgb(&raw, src_w, src_h, &mut rgb_buf);
                        let mut jpeg = Vec::with_capacity(64 * 1024);
                        JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode(
                            &rgb_buf,
                            dst_w,
                            dst_h,
                            ColorType::Rgb8,
                        )?;
                        Ok((jpeg, dst_w, dst_h))
                    })();

                    let next_cache = if res.is_ok() {
                        screen.map(|s| match cached_screen {
                            Some((prev, at))
                                if prev.display_info.id == s.display_info.id
                                    && at.elapsed() < DISPLAY_REFRESH_INTERVAL =>
                            {
                                (prev, at)
                            }
                            _ => (s, Instant::now()),
                        })
                    } else {
                        None
                    };
                    (res, rgb_buf, next_cache)
                })
                .await
                .unwrap_or_else(|e| {
                    (
                        Err(anyhow::anyhow!("Error de captura: {e}")),
                        Vec::new(),
                        None,
                    )
                });

                rgb_buf = next_rgb;
                cached_screen = next_screen;

                if let Ok((jpeg, width, height)) = result {
                    seq += 1;
                    let _ = tx.send(Some(Arc::new(EncodedFrame {
                        seq,
                        jpeg,
                        width,
                        height,
                    })));
                }

                let elapsed = tick.elapsed();
                if elapsed < TARGET_CAPTURE_INTERVAL {
                    tokio::time::sleep(TARGET_CAPTURE_INTERVAL - elapsed).await;
                }
            }
        });

        Self {
            stop,
            last_request_ms,
            wake,
            rx,
            last_sent_seq: 0,
        }
    }

    /// Returns the newest captured frame, waiting briefly only if no newer frame exists yet.
    pub async fn next_frame(&mut self) -> Result<Arc<EncodedFrame>> {
        self.last_request_ms.store(now_millis(), Ordering::Relaxed);
        self.wake.notify_one();

        if let Some(frame) = self.rx.borrow().clone() {
            if frame.seq > self.last_sent_seq {
                self.last_sent_seq = frame.seq;
                return Ok(frame);
            }
        }

        let wait_result = tokio::time::timeout(Duration::from_millis(500), async {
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
            return Ok(frame);
        }

        if let Some(frame) = self.rx.borrow().clone() {
            return Ok(frame);
        }

        let (jpeg, width, height) = tokio::task::spawn_blocking(capture_primary_screen).await??;
        self.last_sent_seq += 1;
        Ok(Arc::new(EncodedFrame {
            seq: self.last_sent_seq,
            jpeg,
            width,
            height,
        }))
    }
}

impl Drop for ScreenFeed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wake.notify_one();
    }
}
