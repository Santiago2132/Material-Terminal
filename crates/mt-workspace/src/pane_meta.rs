//! Per-pane metadata tracked independently of PTY/UI handles.

use super::agents::ActivityStatus;
use mt_core::PaneMode;
use mt_pty::process::{ProgramInfo, ProgramKind};
use std::path::PathBuf;
use std::time::Instant;

/// Metadata tracked per live terminal pane (independent of PTY/UI handles).
#[derive(Debug, Clone)]
pub struct PaneMeta {
    pub id: u64,
    pub space_id: u64,
    pub tab_id: u64,
    pub custom_title: Option<String>,
    pub live_title: Option<String>,
    pub current_dir: PathBuf,
    pub program: ProgramInfo,
    pub mode: PaneMode,
    pub status: ActivityStatus,
    pub status_since: Instant,
    pub pinned: bool,
    pub exited: Option<i32>,
    pub last_bell_seen: u64,
    pub was_busy: bool,
    /// Stable key identifying this pane's compressed `.mtsnap` file on disk.
    pub snapshot_key: String,
}

impl PaneMeta {
    pub fn new(
        id: u64,
        space_id: u64,
        tab_id: u64,
        current_dir: PathBuf,
        program: ProgramInfo,
        mode: PaneMode,
    ) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self {
            id,
            space_id,
            tab_id,
            custom_title: None,
            live_title: None,
            current_dir,
            program,
            mode,
            status: ActivityStatus::Idle,
            status_since: Instant::now(),
            pinned: false,
            exited: None,
            last_bell_seen: 0,
            was_busy: false,
            snapshot_key: format!("p-{nanos:x}-{id}"),
        }
    }

    pub fn display_title(&self) -> String {
        if let Some(custom) = &self.custom_title
            && !custom.trim().is_empty()
        {
            return custom.clone();
        }
        if self.program.kind == ProgramKind::Agent {
            if let Some(live) = &self.live_title
                && !live.is_empty()
                && !live.starts_with('/')
                && !live.starts_with('~')
            {
                return live.clone();
            }
            return self.program.display_name.clone();
        }
        if let Some(live) = &self.live_title
            && !live.is_empty()
        {
            return live.clone();
        }
        self.program.display_name.clone()
    }
}
