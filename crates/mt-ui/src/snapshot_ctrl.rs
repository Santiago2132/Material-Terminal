//! Quick-Resume session snapshot controller:
//! - Lazy per-tab hydration from compressed `.mtsnap` files (hibernated panes use 0 PTY/VT RAM)
//! - Dirty-only background checkpoints every `checkpoint_interval_secs`
//! - Bounded-timeout flush on app quit / window close under the hard 500 MiB storage cap.

use crate::actions::default_start_dir;
use crate::state::{BlockInputState, MaterialApp};
use mt_pty::process::ProgramInfo;
use mt_snapshot::SnapshotEvent;
use mt_workspace::{SavedSession, load_session, save_session};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

impl MaterialApp {
    /// Restores all Spaces, Tabs, and Split topologies lazily, hydrating only the active tab.
    pub fn bootstrap_initial_spaces(&mut self) {
        if let Some(saved) = load_session(&self.session_path) {
            self.workspace.sidebar_collapsed = saved.sidebar_collapsed;
            self.workspace.sidebar_width = saved.sidebar_width.clamp(180.0, 420.0);
            self.workspace.agent_sort = saved.agent_sort;

            let default_prog = ProgramInfo::classify(&mt_pty::resolve_shell_program(
                self.config.shell.program.as_deref(),
            ));
            let default_mode = self.config.window.default_pane_mode;
            let fallback_dir = default_start_dir();

            for sp in &saved.spaces {
                let (sid, specs) = self.workspace.restore_space_topology(
                    sp,
                    fallback_dir.clone(),
                    default_prog.clone(),
                    default_mode,
                );
                self.git.request_repo(sid, sp.root_dir.clone(), true);
                for spec in specs {
                    let mut ed = BlockInputState::default();
                    if !spec.input_draft.is_empty() {
                        ed.insert_str(&spec.input_draft);
                    }
                    self.editors.insert(spec.pane_id, ed);
                    self.pending_restore.insert(spec.pane_id, spec);
                }
            }

            if !self.workspace.spaces.is_empty() {
                self.workspace.active_space_idx =
                    saved.active_space_idx.min(self.workspace.spaces.len() - 1);
                self.ensure_active_tab_hydrated();
                self.prune_orphan_snapshots();
                self.refresh_active_inspector();
                return;
            }
        }
        let dir = std::env::current_dir().unwrap_or_else(|_| default_start_dir());
        self.create_space_with_pty(None, dir, None, Vec::new());
        self.prune_orphan_snapshots();
    }

    /// Hydrates any hibernated panes in the currently visible tab on demand.
    pub fn ensure_active_tab_hydrated(&mut self) {
        let visible_panes: Vec<u64> = self
            .workspace
            .active_space()
            .and_then(|s| s.active_tab_ref())
            .map(|t| t.root.leaves())
            .unwrap_or_default();

        for pid in visible_panes {
            self.ensure_pane_hydrated(pid);
        }
    }

    /// Spawns the PTY for a hibernated pane and restores its compressed disk snapshot into `mt-vt`.
    pub fn ensure_pane_hydrated(&mut self, pane_id: u64) {
        if self.ptys.contains_key(&pane_id) {
            self.pending_restore.remove(&pane_id);
            return;
        }
        let Some(spec) = self.pending_restore.remove(&pane_id) else {
            return;
        };

        self.spawn_pty_for_pane(
            pane_id,
            spec.current_dir.clone(),
            None,
            Vec::new(),
            spec.mode,
        );

        if self.config.session.restore_snapshots
            && let Ok(snap) = self.snapshots.store().load_pane(&spec.snapshot_key)
            && let Some(pty) = self.ptys.get(&pane_id)
        {
            let mut eng = pty.engine().lock();
            eng.hydrate_from_snapshot(snap);
            let fp = eng.snapshot_fingerprint();
            self.last_snap_fingerprints.insert(pane_id, fp);
        }
    }

    /// Persists full V2 session topology including active input drafts.
    pub fn persist_session(&self) {
        let drafts: HashMap<u64, String> = self
            .editors
            .iter()
            .filter(|(_, e)| !e.buffer.is_empty())
            .map(|(&pid, e)| (pid, e.buffer.clone()))
            .collect();
        let saved = SavedSession::from_model_with_drafts(&self.workspace, &drafts);
        let _ = save_session(&self.session_path, &saved);
    }

    /// Enqueues dirty-only compressed pane snapshots onto the background worker.
    pub fn checkpoint_dirty_panes(&mut self, force_all: bool) {
        self.last_checkpoint_at = Instant::now();
        self.persist_session();
        if !self.config.session.restore_snapshots {
            return;
        }

        let protected_keys: HashSet<String> = self
            .workspace
            .active_space()
            .and_then(|s| s.active_tab_ref())
            .map(|t| t.root.leaves())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|pid| {
                self.workspace
                    .panes
                    .get(&pid)
                    .map(|m| m.snapshot_key.clone())
            })
            .collect();

        let pane_ids: Vec<u64> = self.ptys.keys().copied().collect();
        for pid in pane_ids {
            let Some(meta) = self.workspace.panes.get(&pid) else {
                continue;
            };
            let snap_key = meta.snapshot_key.clone();
            let Some(pty) = self.ptys.get(&pid) else {
                continue;
            };
            let (fp, export_opt) = {
                let eng = pty.engine().lock();
                let fp = eng.snapshot_fingerprint();
                let changed = force_all || self.last_snap_fingerprints.get(&pid) != Some(&fp);
                let data = changed.then(|| eng.export_snapshot_data());
                (fp, data)
            };
            if let Some(data) = export_opt {
                self.last_snap_fingerprints.insert(pid, fp);
                self.snapshots
                    .enqueue_save(snap_key, data, protected_keys.clone());
            }
        }
    }

    /// Non-blocking bounded quit flush: saves modified panes + topology, waiting at most 1.2s
    /// so app close or OS shutdown is never blocked.
    pub fn flush_before_quit(&mut self) {
        self.checkpoint_dirty_panes(false);
        self.prune_orphan_snapshots();
        let _ = self.snapshots.flush_bounded(Duration::from_millis(1200));
    }

    /// Deletes on-disk snapshots not referenced by any live or hibernated pane.
    pub fn prune_orphan_snapshots(&self) {
        let active_keys: HashSet<String> = self
            .workspace
            .panes
            .values()
            .map(|m| m.snapshot_key.clone())
            .collect();
        self.snapshots.enqueue_prune_orphans(active_keys);
    }

    /// Drains background snapshot worker events and triggers periodic dirty-only checkpoints.
    pub fn poll_snapshot_events(&mut self) -> bool {
        let mut changed = false;
        for ev in self.snapshots.poll_events() {
            match ev {
                SnapshotEvent::UsageUpdated(bytes) => {
                    if self.snapshot_usage_bytes != bytes {
                        self.snapshot_usage_bytes = bytes;
                        changed = true;
                    }
                }
                SnapshotEvent::QuotaExceeded {
                    used_bytes,
                    cap_bytes,
                } => {
                    self.snapshot_usage_bytes = used_bytes;
                    let mb_used = used_bytes as f64 / (1024.0 * 1024.0);
                    let mb_cap = cap_bytes as f64 / (1024.0 * 1024.0);
                    self.show_toast(format!(
                        "Snapshot storage full ({mb_used:.0}/{mb_cap:.0} MB) — pane skipped"
                    ));
                    changed = true;
                }
                SnapshotEvent::Cleared => {
                    self.snapshot_usage_bytes = 0;
                    self.last_snap_fingerprints.clear();
                    self.show_toast("Cleared saved session snapshots");
                    changed = true;
                }
            }
        }

        let interval = Duration::from_secs(self.config.session.checkpoint_interval_secs.max(5));
        if self.config.session.restore_snapshots && self.last_checkpoint_at.elapsed() >= interval {
            self.checkpoint_dirty_panes(false);
        }
        changed
    }
}
