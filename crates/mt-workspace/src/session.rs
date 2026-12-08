//! Atomic JSON session serialization and restore for Spaces, Tabs, Split PaneTree topology,
//! per-pane snapshot keys, input drafts, Sidebar state, and Agent sort order.

use super::agents::AgentSortMode;
use super::model::{InspectorTab, PaneMeta, SpaceState, TabState, WorkspaceModel};
use super::pane_tree::PaneNode;
use mt_core::{PaneMode, default_data_dir};
use mt_pty::process::ProgramInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Descriptor returned for each pane created while restoring a Space's topology lazily.
#[derive(Debug, Clone)]
pub struct RestoredPaneSpec {
    pub pane_id: u64,
    pub snapshot_key: String,
    pub current_dir: PathBuf,
    pub mode: PaneMode,
    pub input_draft: String,
}

/// Persisted metadata for one terminal pane (its compressed scrollback/blocks live in `mt-snapshot`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedPane {
    pub old_pane_id: u64,
    pub snapshot_key: String,
    pub current_dir: PathBuf,
    pub mode: PaneMode,
    #[serde(default)]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub input_draft: String,
}

/// Persisted tab holding a recursive split-pane layout tree and its pane descriptors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    #[serde(default)]
    pub custom_name: Option<String>,
    pub root: PaneNode,
    pub focused_pane: u64,
    #[serde(default)]
    pub zoomed_pane: Option<u64>,
    #[serde(default)]
    pub panes: Vec<SavedPane>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSpace {
    pub name: String,
    pub root_dir: PathBuf,
    pub color_idx: usize,
    pub expanded: bool,
    pub inspector_open: bool,
    #[serde(default)]
    pub icon_idx: Option<usize>,
    #[serde(default)]
    pub active_tab: usize,
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    #[serde(default = "default_session_version")]
    pub version: u32,
    pub spaces: Vec<SavedSpace>,
    pub active_space_idx: usize,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub agent_sort: AgentSortMode,
}

fn default_session_version() -> u32 {
    2
}

impl SavedSession {
    pub fn from_model(model: &WorkspaceModel) -> Self {
        Self::from_model_with_drafts(model, &HashMap::new())
    }

    pub fn from_model_with_drafts(
        model: &WorkspaceModel,
        input_drafts: &HashMap<u64, String>,
    ) -> Self {
        let spaces = model
            .spaces
            .iter()
            .map(|s| {
                let tabs = s
                    .tabs
                    .iter()
                    .map(|tab| {
                        let panes = tab
                            .root
                            .leaves()
                            .into_iter()
                            .filter_map(|pid| {
                                let meta = model.panes.get(&pid)?;
                                Some(SavedPane {
                                    old_pane_id: pid,
                                    snapshot_key: meta.snapshot_key.clone(),
                                    current_dir: meta.current_dir.clone(),
                                    mode: meta.mode,
                                    custom_title: meta.custom_title.clone(),
                                    pinned: meta.pinned,
                                    input_draft: input_drafts
                                        .get(&pid)
                                        .cloned()
                                        .unwrap_or_default(),
                                })
                            })
                            .collect();
                        SavedTab {
                            custom_name: tab.custom_name.clone(),
                            root: tab.root.clone(),
                            focused_pane: tab.focused_pane,
                            zoomed_pane: tab.zoomed_pane,
                            panes,
                        }
                    })
                    .collect();

                SavedSpace {
                    name: s.name.clone(),
                    root_dir: s.root_dir.clone(),
                    color_idx: s.color_idx,
                    expanded: s.expanded,
                    inspector_open: s.inspector_open,
                    icon_idx: s.icon_idx,
                    active_tab: s.active_tab,
                    tabs,
                }
            })
            .collect();

        Self {
            version: 2,
            spaces,
            active_space_idx: model.active_space_idx,
            sidebar_collapsed: model.sidebar_collapsed,
            sidebar_width: model.sidebar_width,
            agent_sort: model.agent_sort,
        }
    }
}

pub fn default_session_path() -> PathBuf {
    default_data_dir().join("session.json")
}

pub fn save_session(path: &Path, session: &SavedSession) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create session dir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(session)
        .map_err(|e| format!("Failed to serialize session: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Failed to write tmp session: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("Failed to commit session: {e}"))?;
    Ok(())
}

pub fn load_session(path: &Path) -> Option<SavedSession> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed: SavedSession = serde_json::from_str(&raw).ok()?;
    if parsed.spaces.is_empty() {
        return None;
    }
    Some(parsed)
}

impl WorkspaceModel {
    /// Restores a Space's full Tabs + Split PaneTree topology without spawning PTYs yet,
    /// enabling instant lazy Quick-Resume hydration from compressed disk snapshots.
    pub fn restore_space_topology(
        &mut self,
        saved: &SavedSpace,
        fallback_dir: PathBuf,
        default_program: ProgramInfo,
        default_mode: PaneMode,
    ) -> (u64, Vec<RestoredPaneSpec>) {
        let root_dir = if saved.root_dir.is_dir() {
            saved.root_dir.clone()
        } else {
            fallback_dir
        };

        if saved.tabs.is_empty() {
            let (sid, _, pid) = self.create_space(
                Some(saved.name.clone()),
                root_dir.clone(),
                default_program,
                default_mode,
            );
            if let Some(sp) = self.spaces.last_mut() {
                sp.color_idx = saved.color_idx;
                sp.icon_idx = saved.icon_idx;
                sp.expanded = saved.expanded;
                sp.inspector_open = saved.inspector_open;
            }
            let key = self
                .panes
                .get(&pid)
                .map(|m| m.snapshot_key.clone())
                .unwrap_or_default();
            return (
                sid,
                vec![RestoredPaneSpec {
                    pane_id: pid,
                    snapshot_key: key,
                    current_dir: root_dir,
                    mode: default_mode,
                    input_draft: String::new(),
                }],
            );
        }

        let space_id = self.alloc_id();
        let mut tabs = Vec::with_capacity(saved.tabs.len());
        let mut specs = Vec::new();

        for stab in &saved.tabs {
            let tab_id = self.alloc_id();
            let mut id_map: HashMap<u64, u64> = HashMap::new();
            let leaf_ids = stab.root.leaves();
            for old_id in &leaf_ids {
                let new_id = self.alloc_id();
                id_map.insert(*old_id, new_id);
                let spane = stab.panes.iter().find(|p| p.old_pane_id == *old_id);
                let dir = spane
                    .map(|p| p.current_dir.clone())
                    .filter(|d| d.is_dir())
                    .unwrap_or_else(|| root_dir.clone());
                let mode = spane.map(|p| p.mode).unwrap_or(default_mode);
                let mut meta = PaneMeta::new(
                    new_id,
                    space_id,
                    tab_id,
                    dir.clone(),
                    default_program.clone(),
                    mode,
                );
                if let Some(p) = spane {
                    if !p.snapshot_key.is_empty() {
                        meta.snapshot_key = p.snapshot_key.clone();
                    }
                    meta.custom_title = p.custom_title.clone();
                    meta.pinned = p.pinned;
                }
                let snap_key = meta.snapshot_key.clone();
                let draft = spane.map(|p| p.input_draft.clone()).unwrap_or_default();
                self.panes.insert(new_id, meta);
                specs.push(RestoredPaneSpec {
                    pane_id: new_id,
                    snapshot_key: snap_key,
                    current_dir: dir,
                    mode,
                    input_draft: draft,
                });
            }

            let root = stab.root.remap_leaves(&id_map);
            let focused = id_map
                .get(&stab.focused_pane)
                .copied()
                .or_else(|| root.leaves().into_iter().next())
                .unwrap_or(0);
            let zoomed = stab
                .zoomed_pane
                .and_then(|old| id_map.get(&old).copied())
                .filter(|_| root.leaf_count() > 1);
            tabs.push(TabState {
                id: tab_id,
                custom_name: stab.custom_name.clone(),
                root,
                focused_pane: focused,
                zoomed_pane: zoomed,
            });
        }

        let active_tab = saved.active_tab.min(tabs.len().saturating_sub(1));
        self.spaces.push(SpaceState {
            id: space_id,
            name: saved.name.clone(),
            root_dir,
            color_idx: saved.color_idx,
            tabs,
            active_tab,
            expanded: saved.expanded,
            inspector_open: saved.inspector_open,
            inspector_tab: InspectorTab::Files,
            git_info: None,
            icon_idx: saved.icon_idx,
        });
        (space_id, specs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane_tree::SplitAxis;
    use mt_core::PaneMode;
    use mt_pty::process::ProgramInfo;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn saves_and_restores_workspace_spaces_tabs_splits_and_worktree_order() {
        let mut model = WorkspaceModel::new();
        let (s1, _, p1) = model.create_space(
            Some("Material-Terminal".into()),
            PathBuf::from("/tmp/repo"),
            ProgramInfo::classify("zsh"),
            PaneMode::Blocks,
        );
        let p1_split = model
            .split_pane(
                p1,
                SplitAxis::Vertical,
                PathBuf::from("/tmp/repo/crates"),
                ProgramInfo::classify("zsh"),
                PaneMode::Stream,
            )
            .expect("split");
        let (s2, _, _) = model.create_space(
            Some("feat-gpu".into()),
            PathBuf::from("/tmp/repo-wt"),
            ProgramInfo::classify("agy"),
            PaneMode::Stream,
        );
        model.spaces[0].git_info = Some(mt_git::GitRepoInfo {
            repo_root: PathBuf::from("/tmp/repo"),
            common_dir: PathBuf::from("/tmp/repo/.git"),
            repo_name: "repo".into(),
            branch: "main".into(),
            ahead: 1,
            behind: 0,
            is_linked_worktree: false,
        });
        model.spaces[1].git_info = Some(mt_git::GitRepoInfo {
            repo_root: PathBuf::from("/tmp/repo-wt"),
            common_dir: PathBuf::from("/tmp/repo/.git"),
            repo_name: "repo".into(),
            branch: "feat-gpu".into(),
            ahead: 0,
            behind: 0,
            is_linked_worktree: true,
        });

        let ordered = model.ordered_spaces();
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].space_id, s1);
        assert!(!ordered[0].is_nested_worktree);
        assert_eq!(ordered[1].space_id, s2);
        assert!(ordered[1].is_nested_worktree);
        assert!(model.focus_pane(p1));

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("mt-session-{nanos}.json"));
        model.spaces[0].icon_idx = Some(3);
        model.spaces[0].color_idx = 7;
        let mut drafts = HashMap::new();
        drafts.insert(p1_split, "cargo check".to_string());
        let saved = SavedSession::from_model_with_drafts(&model, &drafts);
        save_session(&path, &saved).unwrap();
        let loaded = load_session(&path).unwrap();
        assert_eq!(loaded.spaces.len(), 2);
        assert_eq!(loaded.spaces[0].name, "Material-Terminal");
        assert_eq!(loaded.spaces[0].icon_idx, Some(3));
        assert_eq!(loaded.spaces[0].color_idx, 7);
        assert_eq!(loaded.spaces[0].tabs.len(), 1);
        assert_eq!(loaded.spaces[0].tabs[0].panes.len(), 2);
        assert_eq!(loaded.spaces[0].tabs[0].panes[1].input_draft, "cargo check");

        // Older V1 session files without `icon_idx` / `tabs` still load cleanly.
        let legacy = r#"{"spaces":[{"name":"a","root_dir":"/tmp","color_idx":1,"expanded":true,"inspector_open":false}],"active_space_idx":0,"sidebar_collapsed":false,"sidebar_width":256.0,"agent_sort":"priority"}"#;
        let parsed: SavedSession = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.spaces[0].icon_idx, None);
        assert!(parsed.spaces[0].tabs.is_empty());
        let _ = fs::remove_file(path);
    }
}
