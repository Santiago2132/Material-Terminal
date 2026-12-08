//! Hard storage cap enforcement (`BudgetedWriter`), disk accounting, orphan cleanup,
//! and smart LRU eviction for the on-disk snapshot directory.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Extension used for committed pane snapshots.
pub const SNAP_EXT: &str = "mtsnap";

/// Streaming writer that refuses to write even 1 byte past `max_bytes`.
pub struct BudgetedWriter<W> {
    inner: W,
    written: u64,
    max_bytes: u64,
}

impl<W: Write> BudgetedWriter<W> {
    pub fn new(inner: W, max_bytes: u64) -> Self {
        Self {
            inner,
            written: 0,
            max_bytes,
        }
    }

    pub fn written(&self) -> u64 {
        self.written
    }
}

impl<W: Write> Write for BudgetedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written.saturating_add(buf.len() as u64) > self.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                format!("Snapshot exceeded hard cap of {} bytes", self.max_bytes),
            ));
        }
        let n = self.inner.write(buf)?;
        self.written = self.written.saturating_add(n as u64);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Metadata for an existing `.mtsnap` file on disk.
#[derive(Debug, Clone)]
pub struct SnapshotFileMeta {
    pub key: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: SystemTime,
}

/// Lists all `.mtsnap` files inside `dir` sorted oldest-first (LRU eviction order).
pub fn list_snapshots_oldest_first(dir: &Path) -> Vec<SnapshotFileMeta> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some(SNAP_EXT) {
            continue;
        }
        let Some(key) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else {
            continue;
        };
        if let Ok(meta) = entry.metadata() {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            out.push(SnapshotFileMeta {
                key,
                path,
                bytes: meta.len(),
                modified,
            });
        }
    }
    out.sort_by_key(|m| m.modified);
    out
}

/// Computes total committed `.mtsnap` bytes currently stored in `dir`.
pub fn dir_snapshot_bytes(dir: &Path) -> u64 {
    list_snapshots_oldest_first(dir)
        .iter()
        .map(|m| m.bytes)
        .sum()
}

/// Deletes any `.tmp` leftovers and any `.mtsnap` whose key is not in `active_keys`.
pub fn prune_orphans_and_temps(dir: &Path, active_keys: &HashSet<String>) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if ext == Some("tmp") {
            let _ = fs::remove_file(&path);
            removed += 1;
        } else if ext == Some(SNAP_EXT)
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && !active_keys.contains(stem)
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// Smart LRU eviction: deletes oldest non-protected snapshots until at least `target_free`
/// bytes are available under `cap_bytes`. Returns total bytes freed.
pub fn evict_lru_to_make_room(
    dir: &Path,
    protected_keys: &HashSet<String>,
    excluding_key: &str,
    cap_bytes: u64,
    target_free: u64,
) -> u64 {
    let files = list_snapshots_oldest_first(dir);
    let mut used: u64 = files
        .iter()
        .filter(|m| m.key != excluding_key)
        .map(|m| m.bytes)
        .sum();
    let mut freed = 0u64;

    for meta in files {
        if cap_bytes.saturating_sub(used) >= target_free {
            break;
        }
        if meta.key == excluding_key || protected_keys.contains(&meta.key) {
            continue;
        }
        if fs::remove_file(&meta.path).is_ok() {
            used = used.saturating_sub(meta.bytes);
            freed = freed.saturating_add(meta.bytes);
        }
    }
    freed
}
