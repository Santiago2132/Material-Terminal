//! Non-blocking Git inspection, worktree detection, workspace file browser, and unified diff service.

pub mod files;
pub mod repo;
pub mod service;

pub use files::{FileEntry, FilePreview, list_directory_sync, read_preview_sync};
pub use repo::{
    ChangedFile, DiffLine, DiffLineKind, GitRepoInfo, WorktreeEntry, commit_sync,
    create_worktree_sync, file_diff_sync, inspect_repo_fast, list_worktrees_sync, repo_status_sync,
    stage_file_sync, unstage_file_sync,
};
pub use service::{GitService, GitUpdate};
