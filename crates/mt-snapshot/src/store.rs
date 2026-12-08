//! Atomic per-pane `SnapshotStore` enforcing the hard 500 MiB storage ceiling
//! with smart LRU eviction and tail-trimming fallback.

use crate::HARD_STORAGE_CAP_BYTES;
use crate::codec::{decode_snapshot, encode_snapshot, trim_snapshot_data};
use crate::quota::{
    BudgetedWriter, SNAP_EXT, dir_snapshot_bytes, evict_lru_to_make_room, prune_orphans_and_temps,
};
use mt_vt::EngineSnapshotData;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

/// Errors returned when loading or clearing snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotError {
    NotFound,
    Io(String),
    Corrupt(String),
}

/// Outcome of attempting to persist a pane snapshot under the 500 MiB hard cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved {
        bytes: u64,
        trimmed: bool,
        evicted_bytes: u64,
    },
    /// Even after smart LRU cleanup + trimming, the snapshot would exceed the hard cap.
    /// Nothing was written past the cap and the app is never blocked.
    QuotaExceeded {
        used_bytes: u64,
        cap_bytes: u64,
    },
    Failed(String),
}

/// Disk-backed snapshot store with atomic `.tmp -> .mtsnap` replacement.
#[derive(Debug, Clone)]
pub struct SnapshotStore {
    dir: PathBuf,
    cap_bytes: u64,
}

impl SnapshotStore {
    pub fn new(dir: PathBuf, requested_cap_bytes: u64) -> Self {
        let cap_bytes = requested_cap_bytes.clamp(1024 * 64, HARD_STORAGE_CAP_BYTES);
        let _ = fs::create_dir_all(&dir);
        Self { dir, cap_bytes }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn cap_bytes(&self) -> u64 {
        self.cap_bytes
    }

    pub fn usage_bytes(&self) -> u64 {
        dir_snapshot_bytes(&self.dir)
    }

    pub fn pane_path(&self, pane_key: &str) -> PathBuf {
        let safe: String = pane_key
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        self.dir.join(format!("{safe}.{SNAP_EXT}"))
    }

    /// Saves a pane snapshot atomically while strictly guaranteeing total disk usage `<= cap_bytes`.
    pub fn save_pane(
        &self,
        pane_key: &str,
        data: &EngineSnapshotData,
        protected_keys: &HashSet<String>,
    ) -> SaveOutcome {
        if let Err(e) = fs::create_dir_all(&self.dir) {
            return SaveOutcome::Failed(e.to_string());
        }

        let final_path = self.pane_path(pane_key);
        let existing_len = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
        let used_others = self.usage_bytes().saturating_sub(existing_len);
        let budget = self.cap_bytes.saturating_sub(used_others);

        // Attempt 1: direct write within remaining budget
        if let Some(bytes) = self.try_write_budgeted(&final_path, data, budget) {
            return SaveOutcome::Saved {
                bytes,
                trimmed: false,
                evicted_bytes: 0,
            };
        }

        // Attempt 2: smart LRU eviction of oldest non-protected snapshots
        let target_free = (self.cap_bytes / 8).max(256 * 1024).min(self.cap_bytes);
        let evicted = evict_lru_to_make_room(
            &self.dir,
            protected_keys,
            pane_key,
            self.cap_bytes,
            target_free,
        );
        let used_after_evict = self.usage_bytes().saturating_sub(existing_len);
        let budget2 = self.cap_bytes.saturating_sub(used_after_evict);
        if let Some(bytes) = self.try_write_budgeted(&final_path, data, budget2) {
            return SaveOutcome::Saved {
                bytes,
                trimmed: false,
                evicted_bytes: evicted,
            };
        }

        // Attempt 3: progressive tail-preserving trim on this pane (50% then 20%)
        let mut trimmed = data.clone();
        for ratio in [0.5_f32, 0.2_f32] {
            trim_snapshot_data(&mut trimmed, ratio);
            if let Some(bytes) = self.try_write_budgeted(&final_path, &trimmed, budget2) {
                return SaveOutcome::Saved {
                    bytes,
                    trimmed: true,
                    evicted_bytes: evicted,
                };
            }
        }

        SaveOutcome::QuotaExceeded {
            used_bytes: self.usage_bytes(),
            cap_bytes: self.cap_bytes,
        }
    }

    fn try_write_budgeted(
        &self,
        final_path: &Path,
        data: &EngineSnapshotData,
        max_bytes: u64,
    ) -> Option<u64> {
        if max_bytes == 0 {
            return None;
        }
        let tmp_path = final_path.with_extension("tmp");
        let file = File::create(&tmp_path).ok()?;
        let mut writer = BudgetedWriter::new(BufWriter::new(file), max_bytes);
        match encode_snapshot(data, &mut writer) {
            Ok(()) => {
                let bytes = writer.written();
                drop(writer);
                if fs::rename(&tmp_path, final_path).is_ok() {
                    Some(bytes)
                } else {
                    let _ = fs::remove_file(&tmp_path);
                    None
                }
            }
            Err(err) if err.kind() == io::ErrorKind::StorageFull => {
                drop(writer);
                let _ = fs::remove_file(&tmp_path);
                None
            }
            Err(_) => {
                drop(writer);
                let _ = fs::remove_file(&tmp_path);
                None
            }
        }
    }

    pub fn load_pane(&self, pane_key: &str) -> Result<EngineSnapshotData, SnapshotError> {
        let path = self.pane_path(pane_key);
        if !path.exists() {
            return Err(SnapshotError::NotFound);
        }
        let file = File::open(&path).map_err(|e| SnapshotError::Io(e.to_string()))?;
        decode_snapshot(BufReader::new(file)).map_err(|e| SnapshotError::Corrupt(e.to_string()))
    }

    pub fn delete_pane(&self, pane_key: &str) {
        let _ = fs::remove_file(self.pane_path(pane_key));
    }

    pub fn prune_orphans(&self, active_keys: &HashSet<String>) -> usize {
        prune_orphans_and_temps(&self.dir, active_keys)
    }

    pub fn clear_all(&self) -> Result<(), SnapshotError> {
        let empty = HashSet::new();
        prune_orphans_and_temps(&self.dir, &empty);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::PaneMode;
    use mt_vt::TerminalEngine;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_store(name: &str, cap_bytes: u64) -> SnapshotStore {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mt-snap-{name}-{nanos}"));
        SnapshotStore::new(dir, cap_bytes)
    }

    fn make_noisy_snapshot(lines: usize) -> EngineSnapshotData {
        let mut eng =
            TerminalEngine::new(PathBuf::from("/tmp"), 100, 24, 50, 4000, PaneMode::Blocks);
        eng.start_command_block("stress".into(), None);
        let mut buf = Vec::new();
        buf.extend_from_slice(b"\x1b]133;C\x07");
        for i in 0..lines {
            let line = format!(
                "\x1b[38;2;{};{};{}mLINE-{i:06}-payload-{:016x}\x1b[0m\r\n",
                (i * 37) % 255,
                (i * 73) % 255,
                (i * 19) % 255,
                (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            );
            buf.extend_from_slice(line.as_bytes());
        }
        buf.extend_from_slice(b"\x1b]133;D;0\x07");
        let _ = eng.process_bytes(&buf);
        eng.export_snapshot_data()
    }

    #[test]
    fn saves_and_loads_pane_snapshot_losslessly_with_compression() {
        let store = temp_store("roundtrip", HARD_STORAGE_CAP_BYTES);
        let data = make_noisy_snapshot(120);
        let outcome = store.save_pane("pane-a", &data, &HashSet::new());
        assert!(matches!(outcome, SaveOutcome::Saved { bytes, .. } if bytes > 0 && bytes < 30_000));

        let restored = store.load_pane("pane-a").expect("load pane");
        assert_eq!(restored.blocks.len(), 1);
        assert_eq!(restored.blocks[0].lines.len(), 120);
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn enforces_hard_cap_with_smart_eviction_and_never_exceeds_limit() {
        // Use a tight 70 KiB cap to exercise smart LRU eviction & hard ceiling cleanly.
        let cap = 70 * 1024;
        let store = temp_store("quota", cap);
        let medium = make_noisy_snapshot(800);

        let r1 = store.save_pane("old-pane", &medium, &HashSet::new());
        assert!(matches!(r1, SaveOutcome::Saved { .. }));
        assert!(store.usage_bytes() <= cap);

        // Saving a second large pane triggers smart LRU eviction or trimming without exceeding cap.
        let r2 = store.save_pane("new-pane", &medium, &HashSet::new());
        assert!(matches!(
            r2,
            SaveOutcome::Saved { .. } | SaveOutcome::QuotaExceeded { .. }
        ));
        assert!(
            store.usage_bytes() <= cap,
            "disk usage {} exceeded hard cap {}",
            store.usage_bytes(),
            cap
        );
        let _ = fs::remove_dir_all(store.dir());
    }
}
