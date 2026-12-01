//! Core UI-agnostic `WorkspaceModel` orchestrating Spaces, Tabs, Panes, Worktree nesting, and Agents.

use super::agents::{ActivityStatus, AgentSortMode};
use super::pane_tree::{PaneNode, SplitAxis};
use super::queries::folder_display_name;
use mt_core::PaneMode;
use mt_git::GitRepoInfo;
use mt_pty::process::{ProgramInfo, ProgramKind};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

/// Active tab inside the right-hand workspace inspector drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Files,
    Changes,
}

/// Workspace tab holding a recursive split-pane tree and optional zoom focus.
#[derive(Debug, Clone)]
pub struct TabState {
    pub id: u64,
    pub custom_name: Option<String>,
    pub root: PaneNode,
    pub focused_pane: u64,
    pub zoomed_pane: Option<u64>,
}

/// Project-scoped Space grouping tabs, git metadata, color avatar, and remembered drawer state.
#[derive(Debug, Clone)]
pub struct SpaceState {
    pub id: u64,
    pub name: String,
    pub root_dir: PathBuf,
    pub color_idx: usize,
    pub tabs: Vec<TabState>,
    pub active_tab: usize,
    pub expanded: bool,
    pub inspector_open: bool,
    pub inspector_tab: InspectorTab,
    pub git_info: Option<GitRepoInfo>,
}

impl SpaceState {
    pub fn active_tab_ref(&self) -> Option<&TabState> {
        self.tabs
            .get(self.active_tab.min(self.tabs.len().saturating_sub(1)))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut TabState> {
        let idx = self.active_tab.min(self.tabs.len().saturating_sub(1));
        self.active_tab = idx;
        self.tabs.get_mut(idx)
    }

    pub fn all_pane_ids(&self) -> Vec<u64> {
        self.tabs.iter().flat_map(|t| t.root.leaves()).collect()
    }
}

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

/// Ordered Space entry for the sidebar Spaces tree, with linked worktree nesting indicator.
#[derive(Debug, Clone)]
pub struct OrderedSpaceRow {
    pub space_id: u64,
    pub is_nested_worktree: bool,
    pub is_last_worktree: bool,
}

/// Complete UI-agnostic state of Material Terminal's multi-space workspace.
pub struct WorkspaceModel {
    pub spaces: Vec<SpaceState>,
    pub active_space_idx: usize,
    pub panes: HashMap<u64, PaneMeta>,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub agent_sort: AgentSortMode,
    next_id: u64,
}

impl Default for WorkspaceModel {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceModel {
    pub fn new() -> Self {
        Self {
            spaces: Vec::new(),
            active_space_idx: 0,
            panes: HashMap::new(),
            sidebar_collapsed: false,
            sidebar_width: 256.0,
            agent_sort: AgentSortMode::Priority,
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn pick_least_used_color(&self) -> usize {
        let mut counts = [0usize; 6];
        for s in &self.spaces {
            counts[s.color_idx % 6] += 1;
        }
        counts
            .iter()
            .enumerate()
            .min_by_key(|&(_, &c)| c)
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    /// Creates a new Space with an initial Tab and Pane, making it active. Returns `(space_id, tab_id, pane_id)`.
    pub fn create_space(
        &mut self,
        name: Option<String>,
        root_dir: PathBuf,
        program: ProgramInfo,
        mode: PaneMode,
    ) -> (u64, u64, u64) {
        let space_id = self.alloc_id();
        let tab_id = self.alloc_id();
        let pane_id = self.alloc_id();
        let color_idx = self.pick_least_used_color();
        let resolved_name = name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| folder_display_name(&root_dir));

        let tab = TabState {
            id: tab_id,
            custom_name: None,
            root: PaneNode::Leaf(pane_id),
            focused_pane: pane_id,
            zoomed_pane: None,
        };
        let space = SpaceState {
            id: space_id,
            name: resolved_name,
            root_dir: root_dir.clone(),
            color_idx,
            tabs: vec![tab],
            active_tab: 0,
            expanded: true,
            inspector_open: false,
            inspector_tab: InspectorTab::Files,
            git_info: None,
        };
        self.panes.insert(
            pane_id,
            PaneMeta::new(pane_id, space_id, tab_id, root_dir, program, mode),
        );
        self.spaces.push(space);
        self.active_space_idx = self.spaces.len() - 1;
        (space_id, tab_id, pane_id)
    }

    /// Creates a new Tab inside `space_id` (or active space) and focuses it. Returns `(tab_id, pane_id)`.
    pub fn create_tab(
        &mut self,
        space_id: Option<u64>,
        custom_name: Option<String>,
        dir: PathBuf,
        program: ProgramInfo,
        mode: PaneMode,
    ) -> Option<(u64, u64)> {
        let s_idx = match space_id {
            Some(id) => self.spaces.iter().position(|s| s.id == id)?,
            None => self
                .active_space_idx
                .min(self.spaces.len().saturating_sub(1)),
        };
        let sid = self.spaces.get(s_idx)?.id;
        let tab_id = self.alloc_id();
        let pane_id = self.alloc_id();

        self.panes.insert(
            pane_id,
            PaneMeta::new(pane_id, sid, tab_id, dir, program, mode),
        );

        let space = &mut self.spaces[s_idx];
        space.tabs.push(TabState {
            id: tab_id,
            custom_name,
            root: PaneNode::Leaf(pane_id),
            focused_pane: pane_id,
            zoomed_pane: None,
        });
        space.active_tab = space.tabs.len() - 1;
        self.active_space_idx = s_idx;
        Some((tab_id, pane_id))
    }

    /// Splits `target_pane` along `axis`, creating a new pane ID and focusing it.
    pub fn split_pane(
        &mut self,
        target_pane: u64,
        axis: SplitAxis,
        dir: PathBuf,
        program: ProgramInfo,
        mode: PaneMode,
    ) -> Option<u64> {
        let meta = self.panes.get(&target_pane)?;
        let space_id = meta.space_id;
        let tab_id = meta.tab_id;
        let new_pane_id = self.alloc_id();

        let space = self.spaces.iter_mut().find(|s| s.id == space_id)?;
        let tab = space.tabs.iter_mut().find(|t| t.id == tab_id)?;
        if !tab.root.split_leaf(target_pane, new_pane_id, axis) {
            return None;
        }
        tab.focused_pane = new_pane_id;
        tab.zoomed_pane = None;

        self.panes.insert(
            new_pane_id,
            PaneMeta::new(new_pane_id, space_id, tab_id, dir, program, mode),
        );
        Some(new_pane_id)
    }

    /// Removes `pane_id`, collapsing its tab/space if empty. Returns closed pane IDs.
    pub fn close_pane(&mut self, pane_id: u64) -> Vec<u64> {
        let Some(meta) = self.panes.remove(&pane_id) else {
            return Vec::new();
        };
        let Some(s_idx) = self.spaces.iter().position(|s| s.id == meta.space_id) else {
            return vec![pane_id];
        };
        let Some(t_idx) = self.spaces[s_idx]
            .tabs
            .iter()
            .position(|t| t.id == meta.tab_id)
        else {
            return vec![pane_id];
        };

        let old_root = self.spaces[s_idx].tabs[t_idx].root.clone();
        match old_root.remove_leaf(pane_id) {
            Some(new_root) => {
                let next_focus = new_root.leaves().first().copied().unwrap_or(0);
                let tab = &mut self.spaces[s_idx].tabs[t_idx];
                tab.root = new_root;
                if tab.focused_pane == pane_id {
                    tab.focused_pane = next_focus;
                }
                if tab.zoomed_pane == Some(pane_id) {
                    tab.zoomed_pane = None;
                }
            }
            None => {
                self.spaces[s_idx].tabs.remove(t_idx);
                if self.spaces[s_idx].tabs.is_empty() {
                    self.spaces.remove(s_idx);
                    if !self.spaces.is_empty() {
                        self.active_space_idx = self.active_space_idx.min(self.spaces.len() - 1);
                    }
                } else {
                    self.spaces[s_idx].active_tab = self.spaces[s_idx]
                        .active_tab
                        .min(self.spaces[s_idx].tabs.len() - 1);
                }
            }
        }
        vec![pane_id]
    }

    pub fn active_space(&self) -> Option<&SpaceState> {
        self.spaces.get(
            self.active_space_idx
                .min(self.spaces.len().saturating_sub(1)),
        )
    }

    pub fn active_space_mut(&mut self) -> Option<&mut SpaceState> {
        let idx = self
            .active_space_idx
            .min(self.spaces.len().saturating_sub(1));
        self.active_space_idx = idx;
        self.spaces.get_mut(idx)
    }

    pub fn active_pane_id(&self) -> Option<u64> {
        self.active_space()?
            .active_tab_ref()
            .map(|t| t.focused_pane)
    }

    pub fn focus_pane(&mut self, pane_id: u64) -> bool {
        let Some(meta) = self.panes.get_mut(&pane_id) else {
            return false;
        };
        let sid = meta.space_id;
        let tid = meta.tab_id;
        if meta.status == ActivityStatus::Done {
            meta.status = ActivityStatus::Idle;
            meta.status_since = Instant::now();
        }
        if let Some(s_idx) = self.spaces.iter().position(|s| s.id == sid) {
            self.active_space_idx = s_idx;
            if let Some(t_idx) = self.spaces[s_idx].tabs.iter().position(|t| t.id == tid) {
                self.spaces[s_idx].active_tab = t_idx;
                self.spaces[s_idx].tabs[t_idx].focused_pane = pane_id;
                return true;
            }
        }
        false
    }

    pub fn toggle_zoom_active_pane(&mut self) {
        if let Some(space) = self.active_space_mut()
            && let Some(tab) = space.active_tab_mut()
        {
            if tab.zoomed_pane == Some(tab.focused_pane) {
                tab.zoomed_pane = None;
            } else if tab.root.leaf_count() > 1 {
                tab.zoomed_pane = Some(tab.focused_pane);
            }
        }
    }
}
