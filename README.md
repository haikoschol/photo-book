# photo-book

Command line tool that scans an input directory and builds a PDF photo book from its subdirectories.

## What it does

- Reads subdirectories (for example `Japan/Osaka`, `Japan/Hiroshima`).
- Accepts `.jpg`, `.jpeg`, `.heic`, `.heif`.
- Re-encodes images as JPEG and attempts to keep total processed image bytes under a target size.
- Generates a PDF named after the input directory by default (for example `japan.pdf`).
- For each subdirectory:
  - writes the subdirectory name as a heading
  - tiles photos below the heading with configurable whitespace (`--gap-mm`)

## Build prerequisites

Rust toolchain and Cargo.

The included Nix flake provides all non-Rust build requirements: `libheif` and
`pkg-config`. Rust remains managed separately, for example with rustup.

```bash
nix develop
cargo build
```

With direnv and nix-direnv, add `use flake` to a local `.envrc` to load the
environment automatically.

## Usage

```bash
cargo run -- /path/to/Japan
```

Options:

```bash
cargo run -- /path/to/Japan \
  --max-size-mb 25 \
  --output japan.pdf \
  --page-size a4 \
  --margin-mm 12 \
  --gap-mm 3 \
  --initial-long-edge 2400 \
  --initial-jpeg-quality 85 \
  --verbose
```

## Project structure

- `src/main.rs`: pipeline wiring
- `src/cli.rs`: argument parsing and defaults
- `src/scanner.rs`: section and image discovery
- `src/image_pipeline.rs`: resize/compress pass to fit total size
- `src/pdf.rs`: PDF heading + tiled image layout

## Notes

- HEIC and HEIF images are decoded through `libheif`.
- Compression strategy is iterative with quality/size fallback and can be refined to binary search for tighter targeting.
