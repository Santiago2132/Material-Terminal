//! Background event draining for config hot-reload, PTY semantic events, process polling,
//! async history completions, and Git service updates.

use crate::state::MaterialApp;
use crate::theme::UiTheme;
use mt_core::ConfigEvent;
use mt_git::GitUpdate;
use mt_history::HistoryResult;
use mt_pty::PtySemanticEvent;
use mt_pty::process::ProgramKind;
use mt_vt::EngineEvent;
use mt_workspace::{ActivityStatus, infer_pane_status};
use std::time::{Duration, Instant};

impl MaterialApp {
    /// Drains all background queues without blocking; returns `true` if a UI redraw is warranted.
    pub fn poll_background_events(&mut self) -> bool {
        let mut changed = false;
        while self.wake_rx.try_recv().is_ok() {
            changed = true;
        }

        if let Some((_, exp)) = &self.toast
            && Instant::now() >= *exp
        {
            self.toast = None;
            changed = true;
        }

        changed |= self.poll_config_events();
        changed |= self.poll_pty_events();
        changed |= self.poll_foreground_processes();
        changed |= self.poll_history_results();
        changed |= self.poll_git_updates();
        changed |= self.poll_snapshot_events();
        changed
    }

    fn poll_config_events(&mut self) -> bool {
        let mut changed = false;
        for ev in self.config_manager.poll_events() {
            changed = true;
            match ev {
                ConfigEvent::Reloaded(cfg) => {
                    self.config = *cfg;
                    self.tokens = self.config_manager.active_tokens();
                    self.theme = UiTheme::from_tokens(&self.tokens);
                    self.config_error = None;
                    for pty in self.ptys.values() {
                        pty.engine()
                            .lock()
                            .set_max_blocks(self.config.shell.max_blocks);
                    }
                    self.show_toast(format!("Config reloaded · {}", self.tokens.name));
                }
                ConfigEvent::ReloadError(err) => self.config_error = Some(err),
            }
        }
        changed
    }

    fn poll_pty_events(&mut self) -> bool {
        let mut changed = false;
        let pane_ids: Vec<u64> = self.ptys.keys().copied().collect();
        for pid in pane_ids {
            let (dirty, events) = match self.ptys.get(&pid) {
                Some(pty) => (pty.take_dirty(), pty.drain_events()),
                None => continue,
            };
            if dirty {
                changed = true;
            }
            for ev in events {
                changed = true;
                match ev {
                    PtySemanticEvent::Engine(EngineEvent::DirChanged(dir)) => {
                        if let Some(meta) = self.workspace.panes.get_mut(&pid) {
                            meta.current_dir = dir.clone();
                        }
                        self.git.request_repo(pid, dir, true);
                    }
                    PtySemanticEvent::Engine(EngineEvent::TitleChanged(title)) => {
                        if let Some(meta) = self.workspace.panes.get_mut(&pid) {
                            meta.live_title = Some(title);
                        }
                    }
                    PtySemanticEvent::Engine(EngineEvent::Notification(msg)) => {
                        self.show_toast(msg);
                    }
                    PtySemanticEvent::Engine(EngineEvent::BlockCompleted {
                        history_row_id,
                        exit_code,
                        ..
                    }) => {
                        if let Some(row_id) = history_row_id {
                            self.history.update_exit_code(row_id, exit_code);
                        }
                    }
                    PtySemanticEvent::Exited(code) => {
                        if let Some(meta) = self.workspace.panes.get_mut(&pid) {
                            meta.exited = Some(code.unwrap_or(0));
                        }
                    }
                    PtySemanticEvent::Error(err) => self.show_toast(err),
                    PtySemanticEvent::Engine(_) => {}
                }
            }
        }
        changed
    }

    fn poll_foreground_processes(&mut self) -> bool {
        if self.last_process_poll.elapsed() < Duration::from_millis(350) {
            return false;
        }
        self.last_process_poll = Instant::now();
        let focused_pane = self.workspace.active_pane_id();
        let mut changed = false;

        for (&pid, pty) in &self.ptys {
            let prog = pty.foreground_program();
            let (has_running, last_out, bells, title) = {
                let eng = pty.engine().lock();
                (
                    eng.has_running_block(),
                    eng.last_output_at(),
                    eng.bell_count(),
                    eng.title().map(str::to_string),
                )
            };
            if let Some(meta) = self.workspace.panes.get_mut(&pid) {
                let bell_new = bells > meta.last_bell_seen;
                meta.last_bell_seen = bells;
                let is_focused = focused_pane == Some(pid);
                let next_status = infer_pane_status(
                    &prog,
                    has_running,
                    last_out,
                    bell_new,
                    meta.was_busy,
                    is_focused,
                    meta.status,
                    title.as_deref(),
                );
                meta.was_busy =
                    next_status == ActivityStatus::Working || prog.kind == ProgramKind::Command;
                if meta.program != prog {
                    meta.program = prog;
                    changed = true;
                }
                if meta.status != next_status {
                    meta.status = next_status;
                    meta.status_since = Instant::now();
                    changed = true;
                }
            }
        }
        changed
    }

    fn poll_history_results(&mut self) -> bool {
        let mut changed = false;
        for res in self.history.poll_results() {
            match res {
                HistoryResult::Recorded {
                    pane_id,
                    block_id,
                    row_id,
                } => {
                    if let Some(pty) = self.ptys.get(&pane_id) {
                        let mut eng = pty.engine().lock();
                        if let Some(b) =
                            eng.blocks_mut().iter_mut().rev().find(|b| b.id == block_id)
                        {
                            b.history_row_id = Some(row_id);
                        }
                    }
                }
                HistoryResult::PathSuggestion {
                    pane_id,
                    input,
                    suffix,
                } => {
                    if let Some(ed) = self.editors.get_mut(&pane_id)
                        && ed.buffer == input
                        && let Some(suf) = suffix
                    {
                        ed.ghost_suffix = Some(suf);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    fn poll_git_updates(&mut self) -> bool {
        let mut changed = false;
        for up in self.git.poll_updates() {
            changed = true;
            match up {
                GitUpdate::RepoInspected {
                    request_key,
                    dir,
                    info,
                } => {
                    let branch = info.as_ref().map(|g| g.branch.clone());
                    if let Some(pty) = self.ptys.get(&request_key) {
                        pty.engine().lock().update_git_branch(&dir, None, branch);
                    }
                    for sp in &mut self.workspace.spaces {
                        if sp.id == request_key || sp.root_dir == dir {
                            sp.git_info = info.clone();
                        }
                    }
                }
                GitUpdate::StatusLoaded { repo_root, files } => {
                    if self.inspector.repo_root.as_ref() == Some(&repo_root) {
                        match files {
                            Ok(list) => {
                                self.inspector.changed_files = list;
                                self.inspector.status_error = None;
                            }
                            Err(e) => self.inspector.status_error = Some(e),
                        }
                    }
                }
                GitUpdate::DiffLoaded {
                    rel_path, lines, ..
                } => {
                    if self.inspector.selected_diff_path.as_deref() == Some(rel_path.as_str()) {
                        match lines {
                            Ok(rows) => self.inspector.diff_lines = rows,
                            Err(e) => self.inspector.status_error = Some(e),
                        }
                    }
                }
                GitUpdate::CommitFinished { repo_root, result } => match result {
                    Ok(_) => {
                        self.inspector.commit_message.clear();
                        self.inspector.commit_editing = false;
                        self.show_toast("Committed changes");
                        self.git.request_status(repo_root);
                    }
                    Err(e) => self.show_toast(format!("Commit failed: {e}")),
                },
                GitUpdate::DirListed { dir, entries } => {
                    if let Ok(list) = entries {
                        self.inspector.dir_entries.insert(dir, list);
                    }
                }
                GitUpdate::PreviewLoaded { preview, .. } => match preview {
                    Ok(prev) => {
                        self.inspector.preview = Some(prev);
                        self.inspector.preview_error = None;
                    }
                    Err(e) => self.inspector.preview_error = Some(e),
                },
            }
        }
        changed
    }
}
