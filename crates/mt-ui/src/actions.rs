//! Workspace actions and PTY lifecycle orchestration.

use crate::state::{ActiveOverlay, BlockInputState, MaterialApp, RenameTarget};
use crate::theme::UiTheme;
use gpui::{Context, ScrollHandle};
use mt_core::PaneMode;
use mt_pty::process::ProgramInfo;
use mt_pty::{PtySession, PtySpawnConfig};
use mt_workspace::{InspectorTab, SavedSession, SplitAxis, load_session, save_session};
use std::path::PathBuf;

impl MaterialApp {
    pub fn bootstrap_initial_spaces(&mut self) {
        if let Some(saved) = load_session(&self.session_path) {
            self.workspace.sidebar_collapsed = saved.sidebar_collapsed;
            self.workspace.sidebar_width = saved.sidebar_width.clamp(180.0, 420.0);
            self.workspace.agent_sort = saved.agent_sort;
            for sp in saved.spaces {
                let dir = if sp.root_dir.is_dir() {
                    sp.root_dir
                } else {
                    default_start_dir()
                };
                self.create_space_with_pty(Some(sp.name), dir, None, Vec::new());
                if let Some(last) = self.workspace.spaces.last_mut() {
                    last.color_idx = sp.color_idx;
                    last.icon_idx = sp.icon_idx;
                    last.expanded = sp.expanded;
                    last.inspector_open = sp.inspector_open;
                }
            }
            if !self.workspace.spaces.is_empty() {
                self.workspace.active_space_idx =
                    saved.active_space_idx.min(self.workspace.spaces.len() - 1);
                self.refresh_active_inspector();
                return;
            }
        }
        let dir = std::env::current_dir().unwrap_or_else(|_| default_start_dir());
        self.create_space_with_pty(None, dir, None, Vec::new());
    }

    pub fn persist_session(&self) {
        let saved = SavedSession::from_model(&self.workspace);
        let _ = save_session(&self.session_path, &saved);
    }

    fn spawn_pty_for_pane(
        &mut self,
        pane_id: u64,
        dir: PathBuf,
        program_override: Option<String>,
        args_override: Vec<String>,
        mode: PaneMode,
    ) {
        let (cols, rows) = (110u16, 34u16);
        let cfg = PtySpawnConfig {
            program: program_override.or_else(|| self.config.shell.program.clone()),
            args: if args_override.is_empty() {
                self.config.shell.args.clone()
            } else {
                args_override
            },
            working_dir: dir.clone(),
            cols,
            rows,
            enable_osc133_hooks: self.config.shell.enable_osc133_hooks,
            max_blocks: self.config.shell.max_blocks,
            scrollback_lines: self.config.shell.scrollback_lines,
            initial_mode: mode,
            extra_env: Vec::new(),
            custom_data_dir: None,
        };
        match PtySession::spawn(cfg, Some(self.wake_callback())) {
            Ok(session) => {
                self.ptys.insert(pane_id, session);
                self.editors.insert(pane_id, BlockInputState::default());
                self.block_scroll_handles
                    .insert(pane_id, ScrollHandle::new());
                self.scroll_offsets.insert(pane_id, 0);
                self.git.request_repo(pane_id, dir, true);
            }
            Err(err) => {
                self.show_toast(format!("Failed to launch terminal: {err}"));
            }
        }
    }

    pub fn create_space_with_pty(
        &mut self,
        name: Option<String>,
        dir: PathBuf,
        program: Option<String>,
        args: Vec<String>,
    ) {
        let prog_info = program
            .as_deref()
            .map(ProgramInfo::classify)
            .unwrap_or_else(|| {
                ProgramInfo::classify(&mt_pty::resolve_shell_program(
                    self.config.shell.program.as_deref(),
                ))
            });
        let mode = if prog_info.is_agent() {
            PaneMode::Stream
        } else {
            self.config.window.default_pane_mode
        };
        let (space_id, _, pane_id) =
            self.workspace
                .create_space(name, dir.clone(), prog_info, mode);
        self.spawn_pty_for_pane(pane_id, dir.clone(), program, args, mode);
        self.git.request_repo(space_id, dir, true);
        self.persist_session();
    }

    pub fn create_tab_in_active_space(
        &mut self,
        custom_name: Option<String>,
        program: Option<String>,
        args: Vec<String>,
    ) {
        let dir = self.active_pane_dir();
        let prog_info = program
            .as_deref()
            .map(ProgramInfo::classify)
            .unwrap_or_else(|| {
                ProgramInfo::classify(&mt_pty::resolve_shell_program(
                    self.config.shell.program.as_deref(),
                ))
            });
        let mode = if prog_info.is_agent() {
            PaneMode::Stream
        } else {
            self.config.window.default_pane_mode
        };
        if let Some((_, pane_id)) =
            self.workspace
                .create_tab(None, custom_name, dir.clone(), prog_info, mode)
        {
            self.spawn_pty_for_pane(pane_id, dir, program, args, mode);
        }
    }

    pub fn split_pane(&mut self, target_pane: u64, axis: SplitAxis) {
        let dir = self
            .workspace
            .panes
            .get(&target_pane)
            .map(|p| p.current_dir.clone())
            .unwrap_or_else(|| self.active_pane_dir());
        let prog = ProgramInfo::classify(&mt_pty::resolve_shell_program(
            self.config.shell.program.as_deref(),
        ));
        let mode = self.config.window.default_pane_mode;
        if let Some(new_id) = self
            .workspace
            .split_pane(target_pane, axis, dir.clone(), prog, mode)
        {
            self.spawn_pty_for_pane(new_id, dir, None, Vec::new(), mode);
        }
    }

    pub fn close_pane(&mut self, pane_id: u64) {
        let closed = self.workspace.close_pane(pane_id);
        for id in closed {
            self.ptys.remove(&id);
            self.editors.remove(&id);
            self.scroll_offsets.remove(&id);
            self.block_scroll_handles.remove(&id);
            self.selections.remove(&id);
            self.last_terminal_dims.remove(&id);
        }
        if self.workspace.spaces.is_empty() {
            self.create_space_with_pty(None, default_start_dir(), None, Vec::new());
        }
        self.persist_session();
    }

    pub fn toggle_pane_mode(&mut self, pane_id: u64) {
        if let Some(meta) = self.workspace.panes.get_mut(&pane_id) {
            meta.mode = match meta.mode {
                PaneMode::Blocks => PaneMode::Stream,
                PaneMode::Stream => PaneMode::Blocks,
            };
            if let Some(pty) = self.ptys.get(&pane_id) {
                pty.engine().lock().set_mode(meta.mode);
            }
        }
    }

    pub fn submit_block_command(&mut self, pane_id: u64, command: String) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(pty) = self.ptys.get(&pane_id) else {
            return;
        };
        let (cwd, block_id, is_running) = {
            let mut eng = pty.engine().lock();
            if eng.has_running_block() {
                (eng.current_dir().to_path_buf(), 0, true)
            } else {
                let bid = eng.start_command_block(command.clone(), None);
                (eng.current_dir().to_path_buf(), bid, false)
            }
        };
        if is_running {
            let mut bytes = command.into_bytes();
            bytes.push(b'\r');
            pty.write_bytes(&bytes);
        } else {
            pty.send_command(&command);
            self.history
                .record_command(pane_id, block_id, &command, &cwd);
            self.git.request_repo(pane_id, cwd, false);
        }
        if let Some(handle) = self.block_scroll_handles.get(&pane_id) {
            handle.scroll_to_bottom();
        }
    }

    pub fn switch_theme(&mut self, theme_id: &str) {
        match self.config_manager.set_theme_id(theme_id) {
            Ok(cfg) => {
                self.config = cfg;
                self.tokens = self.config_manager.active_tokens();
                self.theme = UiTheme::from_tokens(&self.tokens);
                self.config_error = None;
                self.show_toast(format!("Theme: {}", self.tokens.name));
            }
            Err(e) => self.config_error = Some(e),
        }
    }

    pub fn toggle_inspector(&mut self, tab: InspectorTab) {
        if let Some(space) = self.workspace.active_space_mut() {
            if space.inspector_open && space.inspector_tab == tab {
                space.inspector_open = false;
            } else {
                space.inspector_open = true;
                space.inspector_tab = tab;
            }
        }
        self.refresh_active_inspector();
        self.persist_session();
    }

    pub fn refresh_active_inspector(&mut self) {
        let Some(space) = self.workspace.active_space() else {
            return;
        };
        if !space.inspector_open {
            return;
        }
        let dir = self.active_pane_dir();
        let tab = space.inspector_tab;
        if self.inspector.active_root.as_ref() != Some(&dir) {
            self.inspector.active_root = Some(dir.clone());
            self.inspector.dir_entries.clear();
            self.inspector.expanded_dirs.clear();
            self.inspector.preview = None;
            self.inspector.selected_diff_path = None;
            self.inspector.diff_lines.clear();
        }
        match tab {
            InspectorTab::Files => {
                self.git.request_list_dir(dir.clone(), dir);
            }
            InspectorTab::Changes => {
                let repo_root = space
                    .git_info
                    .as_ref()
                    .map(|g| g.repo_root.clone())
                    .unwrap_or(dir);
                self.inspector.repo_root = Some(repo_root.clone());
                self.git.request_status(repo_root);
            }
        }
    }

    pub fn active_pane_dir(&self) -> PathBuf {
        if let Some(pid) = self.workspace.active_pane_id()
            && let Some(meta) = self.workspace.panes.get(&pid)
        {
            return meta.current_dir.clone();
        }
        self.workspace
            .active_space()
            .map(|s| s.root_dir.clone())
            .unwrap_or_else(default_start_dir)
    }

    pub fn commit_rename(&mut self) {
        let ActiveOverlay::Rename { target, draft } = std::mem::take(&mut self.overlay) else {
            return;
        };
        let clean = draft.trim().to_string();
        match target {
            RenameTarget::Space(sid) => {
                if let Some(sp) = self.workspace.spaces.iter_mut().find(|s| s.id == sid)
                    && !clean.is_empty()
                {
                    sp.name = clean;
                }
            }
            RenameTarget::Tab(tid) => {
                for sp in &mut self.workspace.spaces {
                    if let Some(tab) = sp.tabs.iter_mut().find(|t| t.id == tid) {
                        tab.custom_name = (!clean.is_empty()).then_some(clean);
                        break;
                    }
                }
            }
            RenameTarget::Pane(pid) => {
                if let Some(meta) = self.workspace.panes.get_mut(&pid) {
                    meta.custom_title = (!clean.is_empty()).then_some(clean);
                }
            }
        }
        self.persist_session();
    }

    pub fn open_config_file(&mut self) {
        let path = self.config_manager.path().to_path_buf();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&path).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(&path)
            .spawn();
        self.show_toast(format!("Opened {}", path.display()));
    }

    pub fn refresh_ghost_for_pane(&mut self, pane_id: u64) {
        let cwd = self
            .workspace
            .panes
            .get(&pane_id)
            .map(|p| p.current_dir.clone())
            .unwrap_or_else(default_start_dir);
        let Some(ed) = self.editors.get_mut(&pane_id) else {
            return;
        };
        if ed.buffer.is_empty() || ed.buffer.contains('\n') {
            ed.ghost_suffix = None;
            return;
        }
        ed.ghost_suffix = self.history.suggest_history_suffix(&ed.buffer);
        if ed.last_path_query != ed.buffer {
            ed.last_path_query = ed.buffer.clone();
            self.history
                .request_path_suggestion(pane_id, ed.buffer.clone(), cwd);
        }
    }

    pub fn focus_window_and_notify(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }
}

pub fn default_start_dir() -> PathBuf {
    dirs::home_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}
