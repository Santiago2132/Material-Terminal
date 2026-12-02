//! Native CLI agent & active-process monitor plus `$PATH` installed-agent discovery.

use mt_pty::process::{ProgramInfo, ProgramKind};
use serde::{Deserialize, Serialize};
use std::env;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Semantic attention state of a terminal pane or running CLI agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActivityStatus {
    Idle = 1,
    Working = 2,
    Done = 3,
    NeedsAttention = 4,
}

impl ActivityStatus {
    pub fn rank(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NeedsAttention => "Needs you",
            Self::Done => "Done",
            Self::Working => "Working",
            Self::Idle => "Idle",
        }
    }
}

/// Ordering mode for the sidebar Agents / Activity monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentSortMode {
    #[default]
    Priority,
    GroupedBySpace,
}

/// One row displayed in the sidebar Agents / Live Activity list.
#[derive(Debug, Clone)]
pub struct AgentEntry {
    pub pane_id: u64,
    pub tab_id: u64,
    pub space_id: u64,
    pub space_name: String,
    pub program: ProgramInfo,
    pub title: String,
    pub status: ActivityStatus,
    pub pinned: bool,
    pub focused: bool,
    pub status_since: Instant,
}

/// Known CLI AI agent launchable directly from the Quick Launcher (`+` menu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAgent {
    pub key: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    pub args: &'static [&'static str],
    pub installed: bool,
}

const KNOWN_AGENTS: &[(&str, &str, &str, &[&str])] = &[
    ("antigravity", "Antigravity", "agy", &[]),
    ("claude", "Claude Code", "claude", &[]),
    ("codex", "Codex", "codex", &[]),
    ("gemini", "Gemini CLI", "gemini", &[]),
    ("opencode", "OpenCode", "opencode", &[]),
    ("aider", "Aider", "aider", &[]),
    ("goose", "Goose", "goose", &[]),
    ("amp", "Amp", "amp", &[]),
    ("cursor", "Cursor Agent", "cursor-agent", &[]),
    ("kimi", "Kimi", "kimi", &[]),
    ("kiro", "Kiro", "kiro-cli", &[]),
];

/// Scans `$PATH` in pure Rust (zero subprocess spawns) to discover installed CLI agents.
pub fn discover_installed_agents() -> Vec<InstalledAgent> {
    let paths: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();

    let is_on_path = |bin: &str| -> bool {
        paths.iter().any(|dir| {
            let candidate = dir.join(bin);
            candidate.is_file()
        })
    };

    let mut out: Vec<InstalledAgent> = KNOWN_AGENTS
        .iter()
        .map(|&(key, name, binary, args)| InstalledAgent {
            key,
            name,
            binary,
            args,
            installed: is_on_path(binary),
        })
        .collect();
    // Put installed agents first while preserving curated ordering within each group.
    out.sort_by_key(|a| !a.installed);
    out
}

/// Infers semantic `ActivityStatus` natively from PTY output timing, running block, bell, and process kind.
#[allow(clippy::too_many_arguments)]
pub fn infer_pane_status(
    program: &ProgramInfo,
    has_running_block: bool,
    last_output_at: Instant,
    bell_triggered: bool,
    was_busy: bool,
    is_focused: bool,
    prev_status: ActivityStatus,
    live_title: Option<&str>,
) -> ActivityStatus {
    let quiet_for = last_output_at.elapsed();

    if let Some(t) = live_title {
        let lower = t.to_ascii_lowercase();
        if lower.contains("[ ! ]") || lower.contains("needs input") || lower.contains("waiting") {
            return ActivityStatus::NeedsAttention;
        }
    }

    if bell_triggered && !is_focused {
        return ActivityStatus::NeedsAttention;
    }

    let actively_emitting = quiet_for < Duration::from_secs(3);
    if has_running_block {
        if actively_emitting {
            return ActivityStatus::Working;
        }
        return if prev_status == ActivityStatus::NeedsAttention {
            ActivityStatus::NeedsAttention
        } else {
            ActivityStatus::Working
        };
    }

    if program.kind == ProgramKind::Agent {
        if actively_emitting {
            return ActivityStatus::Working;
        }
        if was_busy && !is_focused {
            return ActivityStatus::Done;
        }
        if prev_status == ActivityStatus::Done && !is_focused {
            return ActivityStatus::Done;
        }
        if prev_status == ActivityStatus::NeedsAttention && !is_focused {
            return ActivityStatus::NeedsAttention;
        }
        return ActivityStatus::Idle;
    }

    if was_busy && !is_focused {
        return ActivityStatus::Done;
    }
    if prev_status == ActivityStatus::Done && !is_focused {
        return ActivityStatus::Done;
    }
    ActivityStatus::Idle
}

/// Formats compact elapsed duration (`<1m`, `4m`, `2h`, `3d`) for sidebar rows.
pub fn format_elapsed(since: Instant) -> String {
    let mins = since.elapsed().as_secs() / 60;
    if mins < 1 {
        "<1m".to_string()
    } else if mins < 60 {
        format!("{mins}m")
    } else {
        let hrs = mins / 60;
        if hrs < 24 {
            format!("{hrs}h")
        } else {
            format!("{}d", hrs / 24)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_transitions_cover_working_done_and_attention() {
        let agy = ProgramInfo::classify("agy");
        let now = Instant::now();
        assert_eq!(
            infer_pane_status(
                &agy,
                false,
                now,
                false,
                false,
                true,
                ActivityStatus::Idle,
                None
            ),
            ActivityStatus::Working
        );
        let old = now - Duration::from_secs(10);
        assert_eq!(
            infer_pane_status(
                &agy,
                false,
                old,
                false,
                true,
                false,
                ActivityStatus::Working,
                None
            ),
            ActivityStatus::Done
        );
        assert_eq!(
            infer_pane_status(
                &agy,
                false,
                old,
                true,
                false,
                false,
                ActivityStatus::Idle,
                None
            ),
            ActivityStatus::NeedsAttention
        );
    }
}
