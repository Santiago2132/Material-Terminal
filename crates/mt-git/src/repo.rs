//! Fast zero-spawn `.git/HEAD` & worktree metadata reader plus lock-free git status/diff helpers.

use similar::{ChangeTag, TextDiff};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const READ_ONLY_GIT_FLAGS: [&str; 5] = [
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "diff.autoRefreshIndex=false",
];

/// Summary of a Git checkout or linked worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitRepoInfo {
    pub repo_root: PathBuf,
    pub common_dir: PathBuf,
    pub repo_name: String,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub is_linked_worktree: bool,
}

/// A file reported by `git status --porcelain=v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub staged: char,
    pub unstaged: char,
}

impl ChangedFile {
    pub fn is_staged(&self) -> bool {
        self.staged != ' ' && self.staged != '?'
    }

    pub fn is_untracked(&self) -> bool {
        self.staged == '?' && self.unstaged == '?'
    }

    pub fn status_badge(&self) -> &'static str {
        if self.is_untracked() {
            "U"
        } else if self.staged == 'A' || self.unstaged == 'A' {
            "A"
        } else if self.staged == 'D' || self.unstaged == 'D' {
            "D"
        } else if self.staged == 'R' {
            "R"
        } else {
            "M"
        }
    }
}

/// Classification of one rendered unified diff line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    HunkHeader,
    Context,
    Added,
    Removed,
}

/// Pre-numbered diff line ready for virtualized GPU rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

/// Linked worktree record returned by `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    pub branch: String,
    pub is_main: bool,
}

/// Ultra-fast pure-Rust discovery of repo root, common dir, branch, and worktree linkage
/// (reads `.git/HEAD` directly; optionally computes upstream ahead/behind).
pub fn inspect_repo_fast(dir: &Path, include_ahead_behind: bool) -> Option<GitRepoInfo> {
    let mut cur = Some(dir);
    while let Some(candidate) = cur {
        let dot_git = candidate.join(".git");
        if dot_git.is_dir() {
            let branch = read_head_branch(&dot_git.join("HEAD")).unwrap_or_else(|| "HEAD".into());
            let repo_name = candidate
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("repo")
                .to_string();
            let (ahead, behind) = if include_ahead_behind {
                read_ahead_behind(candidate)
            } else {
                (0, 0)
            };
            return Some(GitRepoInfo {
                repo_root: candidate.to_path_buf(),
                common_dir: dot_git,
                repo_name,
                branch,
                ahead,
                behind,
                is_linked_worktree: false,
            });
        } else if dot_git.is_file()
            && let Ok(contents) = fs::read_to_string(&dot_git)
            && let Some(line) = contents.lines().find(|l| l.starts_with("gitdir:"))
        {
            let rel = line.trim_start_matches("gitdir:").trim();
            let gitdir = if Path::new(rel).is_absolute() {
                PathBuf::from(rel)
            } else {
                candidate.join(rel)
            };
            let common_dir = fs::read_to_string(gitdir.join("commondir"))
                .ok()
                .map(|c| {
                    let p = c.trim();
                    let joined = if Path::new(p).is_absolute() {
                        PathBuf::from(p)
                    } else {
                        gitdir.join(p)
                    };
                    fs::canonicalize(&joined).unwrap_or(joined)
                })
                .unwrap_or_else(|| gitdir.clone());
            let repo_name = common_dir
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("repo")
                .to_string();
            let branch = read_head_branch(&gitdir.join("HEAD")).unwrap_or_else(|| "HEAD".into());
            let (ahead, behind) = if include_ahead_behind {
                read_ahead_behind(candidate)
            } else {
                (0, 0)
            };
            return Some(GitRepoInfo {
                repo_root: candidate.to_path_buf(),
                common_dir,
                repo_name,
                branch,
                ahead,
                behind,
                is_linked_worktree: true,
            });
        }
        cur = candidate.parent();
    }
    None
}

fn read_head_branch(head_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(head_path).ok()?;
    let trimmed = raw.trim();
    if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
        Some(branch.to_string())
    } else if let Some(other) = trimmed.strip_prefix("ref: ") {
        Some(other.rsplit('/').next().unwrap_or(other).to_string())
    } else if trimmed.len() >= 7 {
        Some(format!("@{}", &trimmed[..7]))
    } else {
        None
    }
}

fn read_ahead_behind(repo_root: &Path) -> (u32, u32) {
    let Ok(out) = Command::new("git")
        .args(READ_ONLY_GIT_FLAGS)
        .args(["rev-list", "--left-right", "--count", "HEAD...@{upstream}"])
        .current_dir(repo_root)
        .output()
    else {
        return (0, 0);
    };
    if !out.status.success() {
        return (0, 0);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.split_whitespace();
    let ahead = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let behind = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (ahead, behind)
}

/// Lists changed/untracked files without touching `.git/index` locks.
pub fn repo_status_sync(repo_root: &Path) -> Result<Vec<ChangedFile>, String> {
    let out = Command::new("git")
        .args(READ_ONLY_GIT_FLAGS)
        .args([
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git status failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let mut files = Vec::new();
    for entry in out.stdout.split(|&b| b == 0) {
        if entry.len() < 4 {
            continue;
        }
        let staged = entry[0] as char;
        let unstaged = entry[1] as char;
        let path = String::from_utf8_lossy(&entry[3..]).into_owned();
        files.push(ChangedFile {
            path,
            staged,
            unstaged,
        });
    }
    Ok(files)
}

/// Computes pre-numbered unified diff lines for `rel_path` inside `repo_root`.
pub fn file_diff_sync(repo_root: &Path, rel_path: &str) -> Result<Vec<DiffLine>, String> {
    let head_spec = format!("HEAD:{rel_path}");
    let head_out = Command::new("git")
        .args(READ_ONLY_GIT_FLAGS)
        .args(["show", &head_spec])
        .current_dir(repo_root)
        .output()
        .ok();
    let old_text = match head_out {
        Some(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => String::new(),
    };
    let abs = repo_root.join(rel_path);
    let new_text = fs::read_to_string(&abs).unwrap_or_default();

    let diff = TextDiff::from_lines(&old_text, &new_text);
    let mut rows = Vec::new();
    for group in diff.grouped_ops(3) {
        if let (Some(first), Some(last)) = (group.first(), group.last()) {
            let o_start = first.old_range().start + 1;
            let o_len = last.old_range().end - first.old_range().start;
            let n_start = first.new_range().start + 1;
            let n_len = last.new_range().end - first.new_range().start;
            rows.push(DiffLine {
                kind: DiffLineKind::HunkHeader,
                old_line: None,
                new_line: None,
                text: format!("@@ -{o_start},{o_len} +{n_start},{n_len} @@"),
            });
        }
        for op in group {
            for change in diff.iter_changes(&op) {
                let kind = match change.tag() {
                    ChangeTag::Equal => DiffLineKind::Context,
                    ChangeTag::Insert => DiffLineKind::Added,
                    ChangeTag::Delete => DiffLineKind::Removed,
                };
                let text = change.to_string_lossy().trim_end_matches('\n').to_string();
                rows.push(DiffLine {
                    kind,
                    old_line: change.old_index().map(|i| i + 1),
                    new_line: change.new_index().map(|i| i + 1),
                    text,
                });
            }
        }
    }
    Ok(rows)
}

pub fn stage_file_sync(repo_root: &Path, rel_path: &str) -> Result<(), String> {
    let out = Command::new("git")
        .args(["add", "--", rel_path])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git add failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn unstage_file_sync(repo_root: &Path, rel_path: &str) -> Result<(), String> {
    let out = Command::new("git")
        .args(["restore", "--staged", "--", rel_path])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git restore --staged failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn commit_sync(repo_root: &Path, message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit message cannot be empty".into());
    }
    let out = Command::new("git")
        .args(["commit", "-m", msg])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git commit failed: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn list_worktrees_sync(repo_root: &Path) -> Result<Vec<WorktreeEntry>, String> {
    let out = Command::new("git")
        .args(READ_ONLY_GIT_FLAGS)
        .args(["worktree", "list", "--porcelain"])
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git worktree list failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();
    let mut cur_path: Option<PathBuf> = None;
    let mut cur_branch = String::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            if let Some(prev) = cur_path.take() {
                let is_main = entries.is_empty();
                entries.push(WorktreeEntry {
                    path: prev,
                    branch: std::mem::take(&mut cur_branch),
                    is_main,
                });
            }
            cur_path = Some(PathBuf::from(p.trim()));
        } else if let Some(b) = line.strip_prefix("branch ") {
            cur_branch = b
                .trim()
                .strip_prefix("refs/heads/")
                .unwrap_or(b.trim())
                .to_string();
        }
    }
    if let Some(prev) = cur_path {
        let is_main = entries.is_empty();
        entries.push(WorktreeEntry {
            path: prev,
            branch: cur_branch,
            is_main,
        });
    }
    Ok(entries)
}

pub fn create_worktree_sync(
    repo_root: &Path,
    branch: &str,
    dest_dir: &Path,
) -> Result<PathBuf, String> {
    let out = Command::new("git")
        .args(["worktree", "add", "-b", branch])
        .arg(dest_dir)
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("git worktree add failed: {e}"))?;
    if out.status.success() {
        Ok(dest_dir.to_path_buf())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}
