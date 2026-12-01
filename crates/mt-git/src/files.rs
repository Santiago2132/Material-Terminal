//! Fast `.gitignore`-aware lazy directory listing and bounded UTF-8 file preview reader.

use ignore::WalkBuilder;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_DIR_ENTRIES: usize = 500;
const MAX_PREVIEW_BYTES: usize = 256 * 1024;
const MAX_PREVIEW_LINES: usize = 4000;

/// Single directory entry shown in the workspace Files inspector drawer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub is_dir: bool,
    pub size_bytes: u64,
}

/// Bounded read-only text preview for a workspace file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePreview {
    pub path: PathBuf,
    pub lines: Vec<String>,
    pub truncated: bool,
    pub is_binary: bool,
}

/// Lists immediate children of `dir` respecting `.gitignore` rules inside `root`.
pub fn list_directory_sync(dir: &Path, root: &Path) -> Result<Vec<FileEntry>, String> {
    let mut entries = Vec::new();
    let walker = WalkBuilder::new(dir)
        .max_depth(Some(1))
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|e| e.file_name() != ".git")
        .build();

    for res in walker {
        let Ok(entry) = res else { continue };
        if entry.depth() == 0 {
            continue;
        }
        let abs_path = entry.path().to_path_buf();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel_path = abs_path
            .strip_prefix(root)
            .unwrap_or(&abs_path)
            .to_string_lossy()
            .into_owned();
        let meta = entry.metadata().ok();
        let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
        let size_bytes = meta.map(|m| m.len()).unwrap_or(0);
        entries.push(FileEntry {
            name,
            rel_path,
            abs_path,
            is_dir,
            size_bytes,
        });
        if entries.len() >= MAX_DIR_ENTRIES {
            break;
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
    Ok(entries)
}

/// Reads a bounded UTF-8 preview of `path` safely off the UI thread.
pub fn read_preview_sync(path: &Path) -> Result<FilePreview, String> {
    let raw = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let truncated_bytes = raw.len() > MAX_PREVIEW_BYTES;
    let slice = &raw[..raw.len().min(MAX_PREVIEW_BYTES)];
    if slice.iter().take(4096).any(|&b| b == 0) {
        return Ok(FilePreview {
            path: path.to_path_buf(),
            lines: Vec::new(),
            truncated: false,
            is_binary: true,
        });
    }
    let text = String::from_utf8_lossy(slice);
    let mut lines: Vec<String> = text
        .lines()
        .take(MAX_PREVIEW_LINES)
        .map(str::to_string)
        .collect();
    let truncated = truncated_bytes || text.lines().count() > MAX_PREVIEW_LINES;
    if lines.is_empty() && !text.is_empty() {
        lines.push(String::new());
    }
    Ok(FilePreview {
        path: path.to_path_buf(),
        lines,
        truncated,
        is_binary: false,
    })
}
