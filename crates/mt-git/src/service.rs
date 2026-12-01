//! Asynchronous background worker service for Git metadata, status, diffs, and file previews.

use super::files::{FileEntry, FilePreview, list_directory_sync, read_preview_sync};
use super::repo::{
    ChangedFile, DiffLine, GitRepoInfo, commit_sync, file_diff_sync, inspect_repo_fast,
    repo_status_sync, stage_file_sync, unstage_file_sync,
};
use crossbeam_channel::{Receiver, Sender, unbounded};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

enum GitJob {
    InspectRepo {
        request_key: u64,
        dir: PathBuf,
        include_ahead_behind: bool,
    },
    RepoStatus {
        repo_root: PathBuf,
    },
    FileDiff {
        repo_root: PathBuf,
        rel_path: String,
    },
    StageFile {
        repo_root: PathBuf,
        rel_path: String,
    },
    UnstageFile {
        repo_root: PathBuf,
        rel_path: String,
    },
    Commit {
        repo_root: PathBuf,
        message: String,
    },
    ListDir {
        root: PathBuf,
        dir: PathBuf,
    },
    ReadPreview {
        path: PathBuf,
    },
}

/// Non-blocking results delivered from `GitService` workers back to the UI thread.
#[derive(Debug, Clone)]
pub enum GitUpdate {
    RepoInspected {
        request_key: u64,
        dir: PathBuf,
        info: Option<GitRepoInfo>,
    },
    StatusLoaded {
        repo_root: PathBuf,
        files: Result<Vec<ChangedFile>, String>,
    },
    DiffLoaded {
        repo_root: PathBuf,
        rel_path: String,
        lines: Result<Vec<DiffLine>, String>,
    },
    CommitFinished {
        repo_root: PathBuf,
        result: Result<String, String>,
    },
    DirListed {
        dir: PathBuf,
        entries: Result<Vec<FileEntry>, String>,
    },
    PreviewLoaded {
        path: PathBuf,
        preview: Result<FilePreview, String>,
    },
}

/// Background service keeping all Git & filesystem I/O strictly off the UI thread.
pub struct GitService {
    tx: Sender<GitJob>,
    rx: Receiver<GitUpdate>,
    repo_cache: Arc<RwLock<HashMap<PathBuf, Option<GitRepoInfo>>>>,
}

impl GitService {
    pub fn spawn(wake_cb: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        let (tx, job_rx) = unbounded::<GitJob>();
        let (res_tx, rx) = unbounded::<GitUpdate>();
        let repo_cache = Arc::new(RwLock::new(HashMap::new()));

        for idx in 0..2 {
            let rx_clone = job_rx.clone();
            let tx_clone = res_tx.clone();
            let cache_clone = Arc::clone(&repo_cache);
            let wake_clone = wake_cb.clone();
            let _ = thread::Builder::new()
                .name(format!("mt-git-worker-{idx}"))
                .spawn(move || {
                    while let Ok(job) = rx_clone.recv() {
                        let update = execute_job(job, &cache_clone);
                        if tx_clone.send(update).is_err() {
                            break;
                        }
                        if let Some(cb) = &wake_clone {
                            cb();
                        }
                    }
                });
        }

        Self {
            tx,
            rx,
            repo_cache,
        }
    }

    pub fn cached_repo(&self, dir: &PathBuf) -> Option<Option<GitRepoInfo>> {
        self.repo_cache.read().get(dir).cloned()
    }

    pub fn request_repo(&self, request_key: u64, dir: PathBuf, include_ahead_behind: bool) {
        let _ = self.tx.send(GitJob::InspectRepo {
            request_key,
            dir,
            include_ahead_behind,
        });
    }

    pub fn request_status(&self, repo_root: PathBuf) {
        let _ = self.tx.send(GitJob::RepoStatus { repo_root });
    }

    pub fn request_diff(&self, repo_root: PathBuf, rel_path: String) {
        let _ = self.tx.send(GitJob::FileDiff {
            repo_root,
            rel_path,
        });
    }

    pub fn request_stage(&self, repo_root: PathBuf, rel_path: String) {
        let _ = self.tx.send(GitJob::StageFile {
            repo_root,
            rel_path,
        });
    }

    pub fn request_unstage(&self, repo_root: PathBuf, rel_path: String) {
        let _ = self.tx.send(GitJob::UnstageFile {
            repo_root,
            rel_path,
        });
    }

    pub fn request_commit(&self, repo_root: PathBuf, message: String) {
        let _ = self.tx.send(GitJob::Commit { repo_root, message });
    }

    pub fn request_list_dir(&self, root: PathBuf, dir: PathBuf) {
        let _ = self.tx.send(GitJob::ListDir { root, dir });
    }

    pub fn request_preview(&self, path: PathBuf) {
        let _ = self.tx.send(GitJob::ReadPreview { path });
    }

    pub fn poll_updates(&self) -> Vec<GitUpdate> {
        let mut out = Vec::new();
        while let Ok(u) = self.rx.try_recv() {
            out.push(u);
        }
        out
    }
}

fn execute_job(
    job: GitJob,
    cache: &Arc<RwLock<HashMap<PathBuf, Option<GitRepoInfo>>>>,
) -> GitUpdate {
    match job {
        GitJob::InspectRepo {
            request_key,
            dir,
            include_ahead_behind,
        } => {
            let info = inspect_repo_fast(&dir, include_ahead_behind);
            cache.write().insert(dir.clone(), info.clone());
            GitUpdate::RepoInspected {
                request_key,
                dir,
                info,
            }
        }
        GitJob::RepoStatus { repo_root } => {
            let files = repo_status_sync(&repo_root);
            GitUpdate::StatusLoaded { repo_root, files }
        }
        GitJob::FileDiff {
            repo_root,
            rel_path,
        } => {
            let lines = file_diff_sync(&repo_root, &rel_path);
            GitUpdate::DiffLoaded {
                repo_root,
                rel_path,
                lines,
            }
        }
        GitJob::StageFile {
            repo_root,
            rel_path,
        } => {
            let _ = stage_file_sync(&repo_root, &rel_path);
            let files = repo_status_sync(&repo_root);
            GitUpdate::StatusLoaded { repo_root, files }
        }
        GitJob::UnstageFile {
            repo_root,
            rel_path,
        } => {
            let _ = unstage_file_sync(&repo_root, &rel_path);
            let files = repo_status_sync(&repo_root);
            GitUpdate::StatusLoaded { repo_root, files }
        }
        GitJob::Commit { repo_root, message } => {
            let result = commit_sync(&repo_root, &message);
            GitUpdate::CommitFinished { repo_root, result }
        }
        GitJob::ListDir { root, dir } => {
            let entries = list_directory_sync(&dir, &root);
            GitUpdate::DirListed { dir, entries }
        }
        GitJob::ReadPreview { path } => {
            let preview = read_preview_sync(&path);
            GitUpdate::PreviewLoaded { path, preview }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn inspects_current_git_repo_and_lists_files_off_ui_thread() {
        let cwd = std::env::current_dir().unwrap();
        let info = inspect_repo_fast(&cwd, false).expect("current repo detected");
        assert!(!info.branch.is_empty());

        let svc = GitService::spawn(None);
        svc.request_list_dir(info.repo_root.clone(), info.repo_root.clone());
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut saw_cargo = false;
        while Instant::now() < deadline {
            for up in svc.poll_updates() {
                if let GitUpdate::DirListed {
                    entries: Ok(list), ..
                } = up
                {
                    saw_cargo = list.iter().any(|e| e.name == "Cargo.toml");
                }
            }
            if saw_cargo {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(saw_cargo, "expected Cargo.toml in repo listing");
    }
}
