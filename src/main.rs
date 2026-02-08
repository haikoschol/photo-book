mod cli;
mod image_pipeline;
mod pdf;
mod scanner;

use anyhow::{Context, Result};
use cli::Args;
use image_pipeline::fit_images_to_size_limit;
use pdf::build_pdf;
use scanner::{discover_sections, flatten_photos};

fn main() -> Result<()> {
    let args = Args::parse_args();
    if args.verbose {
        eprintln!("[1/4] Scanning {}", args.input_dir.display());
    }

    let sections = discover_sections(&args.input_dir)
        .with_context(|| format!("failed to scan {}", args.input_dir.display()))?;

    if sections.is_empty() {
        anyhow::bail!("no subdirectories found under {}", args.input_dir.display());
    }

    let photos = flatten_photos(&sections);
    if photos.is_empty() {
        anyhow::bail!("no supported images found in subdirectories");
    }

    if args.verbose {
        eprintln!(
            "[2/4] Found {} sections and {} photos",
            sections.len(),
            photos.len()
        );
        eprintln!(
            "[3/4] Processing images to fit under {} MiB",
            args.max_size_mb
        );
    }

    let processed = fit_images_to_size_limit(
        &photos,
        args.max_size_mb * 1024 * 1024,
        args.initial_long_edge,
        args.initial_jpeg_quality,
        args.verbose,
    )?;

    let output = args.output_path();
    if args.verbose {
        eprintln!("[4/4] Building PDF: {}", output.display());
    }
    build_pdf(
        &output,
        &sections,
        &processed,
        args.page_size(),
        args.margin_mm,
        args.gap_mm,
        args.verbose,
    )?;

    let total_bytes: usize = processed.values().map(|p| p.jpeg_bytes.len()).sum();
    println!("Created {}", output.display());
    println!(
        "Sections: {}, Photos: {}, JPEG bytes: {}",
        sections.len(),
        processed.len(),
        total_bytes
    );

    Ok(())
}
