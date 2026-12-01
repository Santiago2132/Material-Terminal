//! Read-only projections over `WorkspaceModel`: worktree-nested Space ordering,
//! sorted Agents list, smart Git tail formatting, and folder display names.

use super::agents::{AgentEntry, AgentSortMode, ActivityStatus};
use super::model::{OrderedSpaceRow, SpaceState, WorkspaceModel};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

impl WorkspaceModel {
    /// Computes Spaces ordered for sidebar display, nesting linked git worktrees under their main checkout.
    pub fn ordered_spaces(&self) -> Vec<OrderedSpaceRow> {
        let main_common_dirs: HashSet<PathBuf> = self
            .spaces
            .iter()
            .filter_map(|s| {
                s.git_info
                    .as_ref()
                    .filter(|g| !g.is_linked_worktree)
                    .map(|g| g.common_dir.clone())
            })
            .collect();

        let is_nested = |s: &SpaceState| -> bool {
            s.git_info
                .as_ref()
                .is_some_and(|g| g.is_linked_worktree && main_common_dirs.contains(&g.common_dir))
        };

        let mut out = Vec::with_capacity(self.spaces.len());
        let mut placed_repos: HashSet<PathBuf> = HashSet::new();
        for s in &self.spaces {
            if is_nested(s) {
                continue;
            }
            out.push(OrderedSpaceRow {
                space_id: s.id,
                is_nested_worktree: false,
                is_last_worktree: false,
            });
            if let Some(g) = &s.git_info
                && !g.is_linked_worktree
                && placed_repos.insert(g.common_dir.clone())
            {
                let kids: Vec<u64> = self
                    .spaces
                    .iter()
                    .filter(|k| {
                        is_nested(k)
                            && k.git_info
                                .as_ref()
                                .is_some_and(|kg| kg.common_dir == g.common_dir)
                    })
                    .map(|k| k.id)
                    .collect();
                let last_idx = kids.len().saturating_sub(1);
                for (i, kid_id) in kids.into_iter().enumerate() {
                    out.push(OrderedSpaceRow {
                        space_id: kid_id,
                        is_nested_worktree: true,
                        is_last_worktree: i == last_idx,
                    });
                }
            }
        }
        out
    }

    /// Builds sorted entries for the sidebar Agents / Live Activity list.
    pub fn agent_entries(&self) -> Vec<AgentEntry> {
        let focused = self.active_pane_id();
        let space_names: HashMap<u64, String> = self
            .spaces
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect();

        let mut entries: Vec<AgentEntry> = self
            .panes
            .values()
            .filter(|p| p.program.is_agent() || p.pinned || p.status != ActivityStatus::Idle)
            .map(|p| AgentEntry {
                pane_id: p.id,
                tab_id: p.tab_id,
                space_id: p.space_id,
                space_name: space_names
                    .get(&p.space_id)
                    .cloned()
                    .unwrap_or_else(|| "Workspace".into()),
                program: p.program.clone(),
                title: p.display_title(),
                status: p.status,
                pinned: p.pinned,
                focused: focused == Some(p.id),
                status_since: p.status_since,
            })
            .collect();

        match self.agent_sort {
            AgentSortMode::Priority => {
                entries.sort_by(|a, b| {
                    b.pinned
                        .cmp(&a.pinned)
                        .then_with(|| b.status.rank().cmp(&a.status.rank()))
                        .then_with(|| b.status_since.cmp(&a.status_since))
                        .then_with(|| a.pane_id.cmp(&b.pane_id))
                });
            }
            AgentSortMode::GroupedBySpace => {
                entries.sort_by(|a, b| {
                    b.pinned
                        .cmp(&a.pinned)
                        .then_with(|| a.space_id.cmp(&b.space_id))
                        .then_with(|| b.status.rank().cmp(&a.status.rank()))
                        .then_with(|| a.pane_id.cmp(&b.pane_id))
                });
            }
        }
        entries
    }

    /// Computes a concise, non-redundant Git tail (`branch`, `ahead`, `behind`) hiding `main`/`master`.
    pub fn smart_git_tail(space: &SpaceState) -> Option<(String, u32, u32)> {
        let g = space.git_info.as_ref()?;
        let same_as_space = |s: &str| s.eq_ignore_ascii_case(&space.name);
        let branch = if same_as_space(&g.branch) || g.branch == "main" || g.branch == "master" {
            String::new()
        } else {
            g.branch.clone()
        };
        if branch.is_empty() && g.ahead == 0 && g.behind == 0 {
            return None;
        }
        Some((branch, g.ahead, g.behind))
    }
}

pub fn folder_display_name(path: &Path) -> String {
    if let Some(home) = dirs::home_dir()
        && path == home
    {
        return "~".to_string();
    }
    path.file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string())
}

pub fn compact_home_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir()
        && let Ok(stripped) = path.strip_prefix(&home)
    {
        if stripped.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", stripped.display());
    }
    path.display().to_string()
}
