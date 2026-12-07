//! Atomic JSON session serialization and restore for Spaces, Sidebar state, and Agent sort order.

use super::agents::AgentSortMode;
use super::model::WorkspaceModel;
use mt_core::default_data_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSpace {
    pub name: String,
    pub root_dir: PathBuf,
    pub color_idx: usize,
    pub expanded: bool,
    pub inspector_open: bool,
    #[serde(default)]
    pub icon_idx: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub spaces: Vec<SavedSpace>,
    pub active_space_idx: usize,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub agent_sort: AgentSortMode,
}

impl SavedSession {
    pub fn from_model(model: &WorkspaceModel) -> Self {
        Self {
            spaces: model
                .spaces
                .iter()
                .map(|s| SavedSpace {
                    name: s.name.clone(),
                    root_dir: s.root_dir.clone(),
                    color_idx: s.color_idx,
                    expanded: s.expanded,
                    inspector_open: s.inspector_open,
                    icon_idx: s.icon_idx,
                })
                .collect(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::PaneMode;
    use mt_pty::process::ProgramInfo;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn saves_and_restores_workspace_spaces_and_worktree_order() {
        let mut model = WorkspaceModel::new();
        let (s1, _, p1) = model.create_space(
            Some("Material-Terminal".into()),
            PathBuf::from("/tmp/repo"),
            ProgramInfo::classify("zsh"),
            PaneMode::Blocks,
        );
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
        let saved = SavedSession::from_model(&model);
        save_session(&path, &saved).unwrap();
        let loaded = load_session(&path).unwrap();
        assert_eq!(loaded.spaces.len(), 2);
        assert_eq!(loaded.spaces[0].name, "Material-Terminal");
        assert_eq!(loaded.spaces[0].icon_idx, Some(3));
        assert_eq!(loaded.spaces[0].color_idx, 7);
        assert_eq!(loaded.spaces[1].icon_idx, None);
        // Older session files without `icon_idx` still load.
        let legacy = r#"{"spaces":[{"name":"a","root_dir":"/tmp","color_idx":1,"expanded":true,"inspector_open":false}],"active_space_idx":0,"sidebar_collapsed":false,"sidebar_width":256.0,"agent_sort":"priority"}"#;
        let parsed: SavedSession = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.spaces[0].icon_idx, None);
        let _ = fs::remove_file(path);
    }
}
