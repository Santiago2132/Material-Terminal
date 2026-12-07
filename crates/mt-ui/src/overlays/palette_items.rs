//! Command Palette catalog, fuzzy scoring (`SkimMatcherV2`), and action execution.

use crate::state::{ActiveOverlay, MaterialApp};
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use mt_core::BuiltinTheme;
use mt_workspace::{InspectorTab, SplitAxis};

#[derive(Clone)]
pub(super) enum PaletteCmd {
    NewTab,
    NewSpace,
    EditSpace,
    SplitVertical,
    SplitHorizontal,
    ToggleZoom,
    ToggleMode,
    ToggleSidebar,
    ToggleFiles,
    ToggleChanges,
    ClearBlocks,
    OpenSettings,
    OpenConfig,
    SetTheme(String),
    FocusSpace(usize),
    LaunchAgent {
        name: String,
        bin: String,
        args: Vec<String>,
    },
    RunHistory(String),
}

pub(super) struct PaletteRow {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub shortcut: &'static str,
    pub cmd: PaletteCmd,
}

impl MaterialApp {
    pub(super) fn build_palette_rows(&self, query: &str) -> Vec<PaletteRow> {
        let mut items = static_palette_rows();

        for agent in self.installed_agents.iter().filter(|a| a.installed) {
            items.push(PaletteRow {
                category: "Agent",
                title: format!("Launch {}", agent.name),
                subtitle: format!("Start `{}` in a new tab", agent.binary),
                shortcut: "",
                cmd: PaletteCmd::LaunchAgent {
                    name: agent.name.into(),
                    bin: agent.binary.into(),
                    args: agent.args.iter().map(|s| (*s).into()).collect(),
                },
            });
        }

        for (idx, sp) in self.workspace.spaces.iter().enumerate() {
            items.push(PaletteRow {
                category: "Space",
                title: format!("Switch to Space: {}", sp.name),
                subtitle: sp.root_dir.display().to_string(),
                shortcut: "",
                cmd: PaletteCmd::FocusSpace(idx),
            });
        }

        for theme in BuiltinTheme::ALL {
            items.push(PaletteRow {
                category: "Theme",
                title: format!("Theme: {}", theme.display_name()),
                subtitle: format!("Switch Material Tonal palette to {}", theme.id()),
                shortcut: "",
                cmd: PaletteCmd::SetTheme(theme.id().into()),
            });
        }
        for custom in self.config_manager.custom_themes() {
            items.push(PaletteRow {
                category: "Theme",
                title: format!("Theme: {} (custom)", custom.name),
                subtitle: format!("~/.config/material-terminal/themes/{}.toml", custom.id),
                shortcut: "",
                cmd: PaletteCmd::SetTheme(custom.id),
            });
        }

        for h in self.history.recent_snapshot(60) {
            items.push(PaletteRow {
                category: "History",
                title: h.command.clone(),
                subtitle: h.working_dir,
                shortcut: "",
                cmd: PaletteCmd::RunHistory(h.command),
            });
        }

        let q = query.trim();
        if q.is_empty() {
            return items;
        }
        let matcher = SkimMatcherV2::default();
        let mut scored: Vec<(i64, PaletteRow)> = items
            .into_iter()
            .filter_map(|row| {
                let hay = format!("{} {} {}", row.category, row.title, row.subtitle);
                matcher.fuzzy_match(&hay, q).map(|s| (s, row))
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
        scored.into_iter().map(|(_, r)| r).collect()
    }

    pub(super) fn execute_palette_cmd(&mut self, cmd: PaletteCmd) {
        self.overlay = ActiveOverlay::None;
        match cmd {
            PaletteCmd::NewTab => self.create_tab_in_active_space(None, None, Vec::new()),
            PaletteCmd::NewSpace => {
                let dir = self.active_pane_dir();
                self.create_space_with_pty(None, dir, None, Vec::new());
            }
            PaletteCmd::EditSpace => {
                if let Some(sid) = self.workspace.active_space().map(|s| s.id) {
                    self.open_space_editor(sid);
                }
            }
            PaletteCmd::SplitVertical => {
                if let Some(pid) = self.workspace.active_pane_id() {
                    self.split_pane(pid, SplitAxis::Vertical);
                }
            }
            PaletteCmd::SplitHorizontal => {
                if let Some(pid) = self.workspace.active_pane_id() {
                    self.split_pane(pid, SplitAxis::Horizontal);
                }
            }
            PaletteCmd::ToggleZoom => self.workspace.toggle_zoom_active_pane(),
            PaletteCmd::ToggleMode => {
                if let Some(pid) = self.workspace.active_pane_id() {
                    self.toggle_pane_mode(pid);
                }
            }
            PaletteCmd::ToggleSidebar => {
                self.workspace.sidebar_collapsed = !self.workspace.sidebar_collapsed;
                self.persist_session();
            }
            PaletteCmd::ToggleFiles => self.toggle_inspector(InspectorTab::Files),
            PaletteCmd::ToggleChanges => self.toggle_inspector(InspectorTab::Changes),
            PaletteCmd::ClearBlocks => {
                if let Some(pid) = self.workspace.active_pane_id()
                    && let Some(pty) = self.ptys.get(&pid)
                {
                    pty.engine().lock().clear_blocks();
                }
            }
            PaletteCmd::OpenSettings => self.overlay = ActiveOverlay::Settings,
            PaletteCmd::OpenConfig => self.open_config_file(),
            PaletteCmd::SetTheme(id) => self.switch_theme(&id),
            PaletteCmd::FocusSpace(idx) => {
                if idx < self.workspace.spaces.len() {
                    self.workspace.active_space_idx = idx;
                    self.refresh_active_inspector();
                    self.persist_session();
                }
            }
            PaletteCmd::LaunchAgent { name, bin, args } => {
                self.create_tab_in_active_space(Some(name), Some(bin), args);
            }
            PaletteCmd::RunHistory(cmd) => {
                if let Some(pid) = self.workspace.active_pane_id() {
                    self.submit_block_command(pid, cmd);
                }
            }
        }
    }
}

fn static_palette_rows() -> Vec<PaletteRow> {
    vec![
        PaletteRow {
            category: "Tab",
            title: "New Terminal Tab".into(),
            subtitle: "Open a new terminal in the active Space".into(),
            shortcut: "⌘T",
            cmd: PaletteCmd::NewTab,
        },
        PaletteRow {
            category: "Space",
            title: "New Space".into(),
            subtitle: "Create a project workspace Space".into(),
            shortcut: "⇧⌘N",
            cmd: PaletteCmd::NewSpace,
        },
        PaletteRow {
            category: "Space",
            title: "Edit Space: Name, Icon & Color".into(),
            subtitle: "Rename the active Space and choose its avatar".into(),
            shortcut: "",
            cmd: PaletteCmd::EditSpace,
        },
        PaletteRow {
            category: "Pane",
            title: "Split Pane Right (Vertical)".into(),
            subtitle: "Open a side-by-side split pane".into(),
            shortcut: "⌘D",
            cmd: PaletteCmd::SplitVertical,
        },
        PaletteRow {
            category: "Pane",
            title: "Split Pane Down (Horizontal)".into(),
            subtitle: "Open a stacked split pane below".into(),
            shortcut: "⇧⌘D",
            cmd: PaletteCmd::SplitHorizontal,
        },
        PaletteRow {
            category: "Pane",
            title: "Toggle Zoom Active Pane".into(),
            subtitle: "Maximize or restore focused split pane".into(),
            shortcut: "⇧⌘↵",
            cmd: PaletteCmd::ToggleZoom,
        },
        PaletteRow {
            category: "Pane",
            title: "Toggle Blocks / Stream Mode".into(),
            subtitle: "Switch active pane between Material Blocks and direct stream".into(),
            shortcut: "⇧⌘M",
            cmd: PaletteCmd::ToggleMode,
        },
        PaletteRow {
            category: "View",
            title: "Toggle Sidebar Rail".into(),
            subtitle: "Collapse or expand Spaces & Agents sidebar".into(),
            shortcut: "⌘B",
            cmd: PaletteCmd::ToggleSidebar,
        },
        PaletteRow {
            category: "View",
            title: "Toggle Files Inspector".into(),
            subtitle: "Open or close right-hand Files browser".into(),
            shortcut: "⇧⌘E",
            cmd: PaletteCmd::ToggleFiles,
        },
        PaletteRow {
            category: "View",
            title: "Toggle Git Changes Inspector".into(),
            subtitle: "Open or close Git status, diff, and commit drawer".into(),
            shortcut: "⇧⌘G",
            cmd: PaletteCmd::ToggleChanges,
        },
        PaletteRow {
            category: "View",
            title: "Clear Command Blocks".into(),
            subtitle: "Clear completed blocks in active pane".into(),
            shortcut: "⌘L",
            cmd: PaletteCmd::ClearBlocks,
        },
        PaletteRow {
            category: "App",
            title: "Settings & Themes".into(),
            subtitle: "Switch themes, font size, and default mode".into(),
            shortcut: "⌘,",
            cmd: PaletteCmd::OpenSettings,
        },
        PaletteRow {
            category: "App",
            title: "Open config.toml".into(),
            subtitle: "Edit ~/.config/material-terminal/config.toml (live reload)".into(),
            shortcut: "",
            cmd: PaletteCmd::OpenConfig,
        },
    ]
}
