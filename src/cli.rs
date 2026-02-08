use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PageSizeArg {
    A4,
    Letter,
}

#[derive(Debug, Clone, Copy)]
pub enum PageSize {
    A4,
    Letter,
}

impl From<PageSizeArg> for PageSize {
    fn from(value: PageSizeArg) -> Self {
        match value {
            PageSizeArg::A4 => Self::A4,
            PageSizeArg::Letter => Self::Letter,
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "photo-book")]
#[command(about = "Create a tiled PDF photo book from subdirectories")]
pub struct Args {
    #[arg(value_name = "INPUT_DIR")]
    pub input_dir: PathBuf,

    #[arg(long, default_value_t = 25)]
    pub max_size_mb: usize,

    #[arg(long)]
    pub output: Option<PathBuf>,

    #[arg(long, value_enum, default_value_t = PageSizeArg::A4)]
    page_size_arg: PageSizeArg,

    #[arg(long, default_value_t = 12.0)]
    pub margin_mm: f32,

    #[arg(long, default_value_t = 3.0)]
    pub gap_mm: f32,

    #[arg(long, default_value_t = 2400)]
    pub initial_long_edge: u32,

    #[arg(long, default_value_t = 85)]
    pub initial_jpeg_quality: u8,

    #[arg(short, long, default_value_t = false)]
    pub verbose: bool,
}

impl Args {
    pub fn parse_args() -> Self {
        <Self as Parser>::parse()
    }

    pub fn output_path(&self) -> PathBuf {
        if let Some(p) = &self.output {
            return p.clone();
        }

        let dir_name = self
            .input_dir
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.to_ascii_lowercase())
            .unwrap_or_else(|| String::from("output"));

        Path::new(&format!("{dir_name}.pdf")).to_path_buf()
    }

    pub fn page_size(&self) -> PageSize {
        self.page_size_arg.into()
    }
}
