//! Disk-backed compressed Quick-Resume terminal snapshot store with a hard 500 MiB storage cap,
//! smart LRU + tail-trim eviction, and a non-blocking background checkpoint worker.

pub mod codec;
pub mod quota;
pub mod service;
pub mod store;

use mt_core::default_data_dir;
use std::path::PathBuf;

/// Absolute hard storage ceiling for on-disk terminal snapshots (500 MiB).
pub const HARD_STORAGE_CAP_BYTES: u64 = 500 * 1024 * 1024;

/// Returns the default directory for compressed pane snapshots (`~/.local/share/material-terminal/snapshots`).
pub fn default_snapshots_dir() -> PathBuf {
    default_data_dir().join("snapshots")
}

pub use service::{SnapshotEvent, SnapshotService};
pub use store::{SaveOutcome, SnapshotError, SnapshotStore};
