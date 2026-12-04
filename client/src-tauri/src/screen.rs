//! Primary display capture and JPEG compression.

use anyhow::{Context, Result};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage};
use screenshots::Screen;

const MAX_FRAME_WIDTH: u32 = 1600;
const MAX_FRAME_HEIGHT: u32 = 900;
const JPEG_QUALITY: u8 = 65;

/// Captures the primary monitor, scales it to fit 1600x900, and encodes it as JPEG.
pub fn capture_primary_screen() -> Result<(Vec<u8>, u32, u32)> {
    let screen = Screen::all()?
        .into_iter()
        .find(|s| s.display_info.is_primary)
        .context("No hay monitor principal")?;

    let capture = screen.capture()?;
    let image = DynamicImage::ImageRgba8(capture)
        .resize(MAX_FRAME_WIDTH, MAX_FRAME_HEIGHT, FilterType::Triangle)
        .to_rgb8();

    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&image)?;

    Ok((jpeg, image.width(), image.height()))
}
