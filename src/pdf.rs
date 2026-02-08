use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use printpdf::{
    BuiltinFont, ColorBits, ColorSpace, Image, ImageFilter, ImageTransform, ImageXObject, Mm,
    PdfDocument, PdfLayerReference, Px,
};

use crate::cli::PageSize;
use crate::image_pipeline::ProcessedPhoto;
use crate::scanner::Section;

const HEADING_FONT_SIZE_PT: f32 = 20.0;
const HEADING_SPACE_MM: f32 = 16.0;

#[derive(Debug, Clone, Copy)]
struct PageDims {
    width_mm: f32,
    height_mm: f32,
}

pub fn build_pdf(
    output: &Path,
    sections: &[Section],
    processed: &HashMap<PathBuf, ProcessedPhoto>,
    page_size: PageSize,
    margin_mm: f32,
    gap_mm: f32,
    verbose: bool,
) -> Result<()> {
    let page_dims = page_dims(page_size);
    let (doc, first_page, first_layer) = PdfDocument::new(
        "Photo Book",
        Mm(page_dims.width_mm),
        Mm(page_dims.height_mm),
        "Layer 1",
    );
    let font = doc.add_builtin_font(BuiltinFont::Helvetica)?;
    let mut page = doc.get_page(first_page);
    let mut layer = page.get_layer(first_layer);
    let mut page_count: usize = 1;

    let margin = margin_mm;
    let gap = gap_mm;
    let content_width = page_dims.width_mm - (2.0 * margin);
    let mut cursor_y = page_dims.height_mm - margin;

    for section in sections {
        if verbose {
            eprintln!(
                "  - section: {} ({} photos)",
                section.name,
                section.photos.len()
            );
        }

        if cursor_y - HEADING_SPACE_MM < margin {
            let (new_page, new_layer) = doc.add_page(
                Mm(page_dims.width_mm),
                Mm(page_dims.height_mm),
                "Layer Continued",
            );
            page = doc.get_page(new_page);
            layer = page.get_layer(new_layer);
            cursor_y = page_dims.height_mm - margin;
            page_count += 1;
            if verbose {
                eprintln!("    * new page ({page_count})");
            }
        }

        let heading_baseline = cursor_y - 2.0;
        layer.use_text(
            section.name.as_str(),
            HEADING_FONT_SIZE_PT,
            Mm(margin),
            Mm(heading_baseline),
            &font,
        );
        cursor_y -= HEADING_SPACE_MM + gap;

        let mut row: Vec<&ProcessedPhoto> = Vec::new();
        let mut row_aspect_sum = 0.0_f32;
        let target_row_h = 42.0;

        for path in &section.photos {
            let Some(photo) = processed.get(path) else {
                continue;
            };
            let aspect = photo.width_px as f32 / photo.height_px as f32;
            row.push(photo);
            row_aspect_sum += aspect;

            let expected_w =
                row_aspect_sum * target_row_h + (row.len().saturating_sub(1) as f32 * gap);
            let last = path == section.photos.last().unwrap_or(path);
            if expected_w < content_width * 0.95 && !last {
                continue;
            }

            let row_gap_total = gap * (row.len().saturating_sub(1) as f32);
            let row_h = ((content_width - row_gap_total) / row_aspect_sum).min(56.0);

            if cursor_y - row_h < margin {
                let (new_page, new_layer) = doc.add_page(
                    Mm(page_dims.width_mm),
                    Mm(page_dims.height_mm),
                    "Layer Continued",
                );
                page = doc.get_page(new_page);
                layer = page.get_layer(new_layer);
                cursor_y = page_dims.height_mm - margin;
                page_count += 1;
                if verbose {
                    eprintln!("    * new page ({page_count})");
                }
            }

            let mut x = margin;
            for p in &row {
                let w = (p.width_px as f32 / p.height_px as f32) * row_h;
                draw_jpeg(&layer, p, x, cursor_y - row_h, w, row_h)?;
                x += w + gap;
            }

            cursor_y -= row_h + gap;
            row.clear();
            row_aspect_sum = 0.0;
        }

        cursor_y -= gap;
    }

    let file =
        File::create(output).with_context(|| format!("failed to create {}", output.display()))?;
    let mut writer = BufWriter::new(file);
    doc.save(&mut writer)?;
    if verbose {
        eprintln!("  - wrote {} page(s)", page_count);
    }
    Ok(())
}

fn draw_jpeg(
    layer: &PdfLayerReference,
    photo: &ProcessedPhoto,
    x_mm: f32,
    y_mm: f32,
    w_mm: f32,
    h_mm: f32,
) -> Result<()> {
    let image = Image::from(ImageXObject {
        width: Px(photo.width_px as usize),
        height: Px(photo.height_px as usize),
        color_space: ColorSpace::Rgb,
        bits_per_component: ColorBits::Bit8,
        interpolate: true,
        image_data: photo.jpeg_bytes.clone(),
        image_filter: Some(ImageFilter::DCT),
        clipping_bbox: None,
        smask: None,
    });

    let base_w_pt = photo.width_px as f32 * 72.0_f32 / 300.0_f32;
    let base_h_pt = photo.height_px as f32 * 72.0_f32 / 300.0_f32;
    let target_w_pt = w_mm * 72.0_f32 / 25.4_f32;
    let target_h_pt = h_mm * 72.0_f32 / 25.4_f32;

    image.add_to_layer(
        layer.clone(),
        ImageTransform {
            translate_x: Some(Mm(x_mm)),
            translate_y: Some(Mm(y_mm)),
            rotate: None,
            scale_x: Some(target_w_pt / base_w_pt),
            scale_y: Some(target_h_pt / base_h_pt),
            dpi: Some(300.0_f32),
        },
    );

    Ok(())
}

fn page_dims(size: PageSize) -> PageDims {
    match size {
        PageSize::A4 => PageDims {
            width_mm: 210.0,
            height_mm: 297.0,
        },
        PageSize::Letter => PageDims {
            width_mm: 215.9,
            height_mm: 279.4,
        },
    }
}
