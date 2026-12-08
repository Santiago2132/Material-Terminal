//! Root `MaterialApp` GPUI entity state, per-pane input state, inspector state, and overlays.

use crate::theme::UiTheme;
use crossbeam_channel::{Receiver, Sender, unbounded};
use gpui::{Context, FocusHandle, ScrollHandle};
use mt_core::{AppConfig, ConfigManager, ThemeTokens};
use mt_git::{ChangedFile, DiffLine, FileEntry, FilePreview, GitService};
use mt_history::AsyncHistory;
use mt_pty::PtySession;
use mt_snapshot::{SnapshotService, default_snapshots_dir};
use mt_vt::GridPoint;
use mt_workspace::{
    InstalledAgent, RestoredPaneSpec, WorkspaceModel, default_session_path,
    discover_installed_agents,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Active tab inside the Settings Studio modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Themes,
    Fonts,
    Terminal,
}

/// Active floating modal or popover overlay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ActiveOverlay {
    #[default]
    None,
    CommandPalette {
        query: String,
        selected: usize,
    },
    QuickLauncher,
    Settings,
    Rename {
        target: RenameTarget,
        draft: String,
    },
    Search {
        query: String,
        active_idx: usize,
    },
    /// Space identity editor: name, predefined icon, and color.
    EditSpace {
        space_id: u64,
        draft: String,
        icon: Option<usize>,
        color: usize,
    },
}

/// Entity being renamed inside the Rename dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameTarget {
    Space(u64),
    Tab(u64),
    Pane(u64),
}

/// Per-pane Block Mode floating command editor buffer & autocomplete state.
#[derive(Debug, Clone, Default)]
pub struct BlockInputState {
    pub buffer: String,
    pub cursor_byte: usize,
    pub history_idx: Option<usize>,
    pub draft_backup: String,
    pub ghost_suffix: Option<String>,
    pub last_path_query: String,
}

impl BlockInputState {
    pub fn insert_str(&mut self, text: &str) {
        let pos = self.cursor_byte.min(self.buffer.len());
        self.buffer.insert_str(pos, text);
        self.cursor_byte = pos + text.len();
        self.history_idx = None;
    }

    pub fn backspace(&mut self) {
        let pos = self.cursor_byte.min(self.buffer.len());
        if pos == 0 {
            return;
        }
        if let Some((prev_idx, _)) = self.buffer[..pos].char_indices().next_back() {
            self.buffer.drain(prev_idx..pos);
            self.cursor_byte = prev_idx;
            self.history_idx = None;
        }
    }

    pub fn delete_word_back(&mut self) {
        let pos = self.cursor_byte.min(self.buffer.len());
        if pos == 0 {
            return;
        }
        let prefix = &self.buffer[..pos];
        let trimmed_len = prefix.trim_end().len();
        let cut = prefix[..trimmed_len]
            .rfind(|c: char| c.is_whitespace() || c == '/' || c == '-')
            .map(|i| i + 1)
            .unwrap_or(0);
        self.buffer.drain(cut..pos);
        self.cursor_byte = cut;
        self.history_idx = None;
    }

    pub fn move_left(&mut self) {
        let pos = self.cursor_byte.min(self.buffer.len());
        if let Some((prev, _)) = self.buffer[..pos].char_indices().next_back() {
            self.cursor_byte = prev;
        }
    }

    pub fn move_right(&mut self) {
        let pos = self.cursor_byte.min(self.buffer.len());
        if let Some(ch) = self.buffer[pos..].chars().next() {
            self.cursor_byte = pos + ch.len_utf8();
        }
    }

    pub fn move_home(&mut self) {
        self.cursor_byte = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor_byte = self.buffer.len();
    }

    pub fn accept_ghost(&mut self) -> bool {
        if let Some(suffix) = self.ghost_suffix.take() {
            self.buffer.push_str(&suffix);
            self.cursor_byte = self.buffer.len();
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.cursor_byte = 0;
        self.history_idx = None;
        self.draft_backup.clear();
        self.ghost_suffix = None;
        self.last_path_query.clear();
    }
}

/// Cached state for the Right Inspector Drawer (`Files` and `Changes`).
#[derive(Debug, Default)]
pub struct InspectorState {
    pub active_root: Option<PathBuf>,
    pub dir_entries: HashMap<PathBuf, Vec<FileEntry>>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub preview: Option<FilePreview>,
    pub preview_error: Option<String>,
    pub repo_root: Option<PathBuf>,
    pub changed_files: Vec<ChangedFile>,
    pub selected_diff_path: Option<String>,
    pub diff_lines: Vec<DiffLine>,
    pub commit_message: String,
    pub commit_editing: bool,
    pub status_error: Option<String>,
}

/// Top-level native GPUI Material Terminal application view.
pub struct MaterialApp {
    pub config_manager: ConfigManager,
    pub config: AppConfig,
    pub tokens: ThemeTokens,
    pub theme: UiTheme,
    pub config_error: Option<String>,
    pub workspace: WorkspaceModel,
    pub ptys: HashMap<u64, PtySession>,
    pub history: AsyncHistory,
    pub git: GitService,
    pub snapshots: SnapshotService,
    pub pending_restore: HashMap<u64, RestoredPaneSpec>,
    pub last_snap_fingerprints: HashMap<u64, u64>,
    pub last_checkpoint_at: Instant,
    pub snapshot_usage_bytes: u64,
    pub installed_agents: Vec<InstalledAgent>,
    pub editors: HashMap<u64, BlockInputState>,
    pub scroll_offsets: HashMap<u64, usize>,
    pub block_scroll_handles: HashMap<u64, ScrollHandle>,
    pub selections: HashMap<u64, (GridPoint, GridPoint)>,
    pub selecting_pane: Option<u64>,
    pub inspector: InspectorState,
    pub overlay: ActiveOverlay,
    pub settings_tab: SettingsTab,
    pub installed_fonts: HashSet<String>,
    pub toast: Option<(String, Instant)>,
    pub focus_handle: FocusHandle,
    pub hovered_pane_header: Option<u64>,
    pub hovered_space: Option<u64>,
    pub hovered_tree_pane: Option<u64>,
    pub hovered_agent: Option<u64>,
    pub clipboard: Option<arboard::Clipboard>,
    pub wake_tx: Sender<()>,
    pub wake_rx: Receiver<()>,
    pub last_process_poll: Instant,
    pub session_path: PathBuf,
    pub last_terminal_dims: HashMap<u64, (u16, u16)>,
}

impl MaterialApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (wake_tx, wake_rx) = unbounded::<()>();
        let wake_cb_tx = wake_tx.clone();
        let wake_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = wake_cb_tx.try_send(());
        });

        let (config_manager, config_error) =
            ConfigManager::load_or_create_default(Some(wake_cb.clone()));
        let config = config_manager.current();
        let tokens = config_manager.active_tokens();
        let theme = UiTheme::from_tokens(&tokens);

        let history = AsyncHistory::spawn_default(Some(wake_cb.clone()));
        let git = GitService::spawn(Some(wake_cb.clone()));
        let cap_bytes = (config.session.max_storage_mb.clamp(16, 500) as u64) * 1024 * 1024;
        let snapshots = SnapshotService::spawn(default_snapshots_dir(), cap_bytes, Some(wake_cb));
        let snapshot_usage_bytes = snapshots.cached_usage_bytes();
        let installed_agents = discover_installed_agents();
        let installed_fonts: HashSet<String> = cx
            .text_system()
            .all_font_names()
            .into_iter()
            .map(|n| n.to_ascii_lowercase())
            .collect();
        let focus_handle = cx.focus_handle();
        let session_path = default_session_path();

        let mut app = Self {
            config_manager,
            config,
            tokens,
            theme,
            config_error,
            workspace: WorkspaceModel::new(),
            ptys: HashMap::new(),
            history,
            git,
            snapshots,
            pending_restore: HashMap::new(),
            last_snap_fingerprints: HashMap::new(),
            last_checkpoint_at: Instant::now(),
            snapshot_usage_bytes,
            installed_agents,
            editors: HashMap::new(),
            scroll_offsets: HashMap::new(),
            block_scroll_handles: HashMap::new(),
            selections: HashMap::new(),
            selecting_pane: None,
            inspector: InspectorState::default(),
            overlay: ActiveOverlay::None,
            settings_tab: SettingsTab::Themes,
            installed_fonts,
            toast: None,
            focus_handle,
            hovered_pane_header: None,
            hovered_space: None,
            hovered_tree_pane: None,
            hovered_agent: None,
            clipboard: arboard::Clipboard::new().ok(),
            wake_tx,
            wake_rx,
            last_process_poll: Instant::now() - Duration::from_secs(2),
            session_path,
            last_terminal_dims: HashMap::new(),
        };

        app.bootstrap_initial_spaces();
        app.start_event_pump(cx);
        cx.on_app_quit(|app, _| {
            app.flush_before_quit();
            async {}
        })
        .detach();
        app
    }

    pub fn wake_callback(&self) -> Arc<dyn Fn() + Send + Sync> {
        let tx = self.wake_tx.clone();
        Arc::new(move || {
            let _ = tx.try_send(());
        })
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(3)));
    }

    pub fn copy_to_clipboard(&mut self, text: String, label: &str) {
        if let Some(cb) = &mut self.clipboard {
            let _ = cb.set_text(text);
        }
        self.show_toast(format!("Copied {label}"));
    }

    fn start_event_pump(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let ok = this.update(cx, |app, cx| {
                    if app.poll_background_events() {
                        cx.notify();
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
