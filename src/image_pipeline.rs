use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::io::Reader as ImageReader;
use image::{DynamicImage, GenericImageView};
use libheif_rs::{check_file_type, ColorSpace, FileTypeResult, HeifContext, LibHeif, RgbChroma};
use rayon::prelude::*;

use crate::scanner::PhotoRef;

#[derive(Debug, Clone)]
pub struct ProcessedPhoto {
    pub jpeg_bytes: Vec<u8>,
    pub width_px: u32,
    pub height_px: u32,
}

#[derive(Debug, Clone, Copy)]
struct CompressionParams {
    long_edge: u32,
    quality: u8,
}

pub fn fit_images_to_size_limit(
    photos: &[PhotoRef],
    max_total_bytes: usize,
    initial_long_edge: u32,
    initial_quality: u8,
    verbose: bool,
) -> Result<HashMap<PathBuf, ProcessedPhoto>> {
    let mut params = CompressionParams {
        long_edge: initial_long_edge.max(640),
        quality: initial_quality.clamp(40, 95),
    };

    let mut best: Option<(usize, HashMap<PathBuf, ProcessedPhoto>)> = None;

    for _ in 0..12 {
        let current = process_all(photos, params)?;
        let total_bytes: usize = current.values().map(|p| p.jpeg_bytes.len()).sum();
        if verbose {
            eprintln!(
                "  - compress attempt: long_edge={} quality={} total={} bytes",
                params.long_edge, params.quality, total_bytes
            );
        }

        if total_bytes <= max_total_bytes {
            best = Some((total_bytes, current));
            if verbose {
                eprintln!("  - size target reached");
            }
            break;
        }

        if params.quality > 55 {
            params.quality = params.quality.saturating_sub(8).max(55);
        } else if params.long_edge > 1100 {
            params.long_edge = ((params.long_edge as f32) * 0.82) as u32;
        } else {
            best = Some((total_bytes, current));
            if verbose {
                eprintln!("  - hit compression floor; using best-effort output");
            }
            break;
        }
    }

    if let Some((_, result)) = best {
        return Ok(result);
    }

    anyhow::bail!("failed to process images");
}

fn process_all(
    photos: &[PhotoRef],
    params: CompressionParams,
) -> Result<HashMap<PathBuf, ProcessedPhoto>> {
    let pairs: Result<Vec<(PathBuf, ProcessedPhoto)>> = photos
        .par_iter()
        .map(|photo| {
            let img = decode_image(&photo.path)?;
            let resized = resize_to_long_edge(img, params.long_edge);
            let (w, h) = resized.dimensions();
            let jpeg_bytes = encode_jpeg(&resized, params.quality)?;
            Ok((
                photo.path.clone(),
                ProcessedPhoto {
                    jpeg_bytes,
                    width_px: w,
                    height_px: h,
                },
            ))
        })
        .collect();

    Ok(pairs?.into_iter().collect())
}

fn decode_image(path: &PathBuf) -> Result<DynamicImage> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "heic" || ext == "heif" {
        match decode_heif(path) {
            Ok(img) => return Ok(img),
            Err(heif_err) => {
                // Some files are mislabeled as HEIC but are actually JPEG/PNG.
                if let Ok(img) = decode_standard_image(path) {
                    return Ok(img);
                }

                bail!(
                    "failed to decode {} as HEIC ({heif_err}) and as standard image. \
                     File may be mislabeled or corrupted",
                    path.display()
                );
            }
        }
    }

    decode_standard_image(path).with_context(|| format!("failed to decode {}", path.display()))
}

fn decode_heif(path: &PathBuf) -> Result<DynamicImage> {
    let probe =
        std::fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    match check_file_type(&probe[..probe.len().min(64)]) {
        FileTypeResult::No => {
            bail!("not a HEIF/HEIC container (missing HEIF signature)");
        }
        FileTypeResult::Supported | FileTypeResult::MayBe | FileTypeResult::Unsupported => {}
    }

    let path_str = path
        .to_str()
        .with_context(|| format!("non-utf8 path is not supported: {}", path.display()))?;

    let lib_heif = LibHeif::new();
    let ctx = HeifContext::read_from_file(path_str)?;
    let handle = ctx.primary_image_handle()?;
    let image = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)?;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| anyhow::anyhow!("missing interleaved RGB plane"))?;

    let width = plane.width;
    let height = plane.height;
    let bytes_per_row = (width as usize) * 3;
    let mut packed = Vec::with_capacity(bytes_per_row * height as usize);

    for y in 0..height as usize {
        let start = y * plane.stride;
        let end = start + bytes_per_row;
        if end > plane.data.len() {
            bail!("invalid plane stride for {}", path.display());
        }
        packed.extend_from_slice(&plane.data[start..end]);
    }

    let rgb = image::RgbImage::from_raw(width, height, packed)
        .ok_or_else(|| anyhow::anyhow!("failed to construct RGB buffer for {}", path.display()))?;
    Ok(DynamicImage::ImageRgb8(rgb))
}

fn decode_standard_image(path: &PathBuf) -> Result<DynamicImage> {
    let reader = ImageReader::open(path)?;
    let reader = reader.with_guessed_format()?;
    Ok(reader.decode()?)
}

fn resize_to_long_edge(img: DynamicImage, target_long_edge: u32) -> DynamicImage {
    let (w, h) = img.dimensions();
    let long = w.max(h);
    if long <= target_long_edge {
        return img;
    }

    let scale = target_long_edge as f32 / long as f32;
    let new_w = ((w as f32) * scale).round().max(1.0) as u32;
    let new_h = ((h as f32) * scale).round().max(1.0) as u32;
    img.resize_exact(new_w, new_h, FilterType::Lanczos3)
}

fn encode_jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = img.to_rgb8();
    let mut out = Vec::new();
    let mut cursor = Cursor::new(&mut out);
    let mut enc = JpegEncoder::new_with_quality(&mut cursor, quality);
    enc.encode_image(&rgb)?;
    Ok(out)
}
