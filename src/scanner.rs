use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct PhotoRef {
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub photos: Vec<PathBuf>,
}

pub fn discover_sections(root: &Path) -> Result<Vec<Section>> {
    let mut sections = Vec::new();

    for entry in std::fs::read_dir(root).with_context(|| format!("read_dir {}", root.display()))? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if !ft.is_dir() {
            continue;
        }

        let section_name = entry.file_name().to_string_lossy().to_string();
        let mut photos = Vec::new();
        for photo_entry in std::fs::read_dir(entry.path())? {
            let photo_entry = photo_entry?;
            if !photo_entry.file_type()?.is_file() {
                continue;
            }
            if is_supported_image(photo_entry.path().as_path()) {
                photos.push(photo_entry.path());
            }
        }

        photos.sort();
        if !photos.is_empty() {
            sections.push(Section {
                name: section_name,
                photos,
            });
        }
    }

    sections.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(sections)
}

pub fn flatten_photos(sections: &[Section]) -> Vec<PhotoRef> {
    sections
        .iter()
        .flat_map(|section| {
            section
                .photos
                .iter()
                .map(|path| PhotoRef { path: path.clone() })
        })
        .collect()
}

fn is_supported_image(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    matches!(ext.as_deref(), Some("jpg" | "jpeg" | "heic" | "heif"))
}
