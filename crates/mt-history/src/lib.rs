//! Non-blocking asynchronous history & ghost-text autocomplete worker.
//! All SQLite writes and filesystem path scans run off the UI thread while an
//! in-memory recent-command cache serves instant `<20µs` history completions.

pub mod store;

use crossbeam_channel::{Receiver, Sender, unbounded};
use parking_lot::RwLock;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
pub use store::{HistoryEntry, HistoryStore, suggest_path_suffix};

const RAM_HISTORY_LIMIT: usize = 2000;

enum HistoryJob {
    Record {
        command: String,
        cwd: PathBuf,
        block_id: u64,
        pane_id: u64,
    },
    UpdateExitCode {
        row_id: i64,
        exit_code: i32,
    },
    SuggestPath {
        pane_id: u64,
        input: String,
        cwd: PathBuf,
    },
}

/// Asynchronous results delivered back from the history worker without blocking UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryResult {
    Recorded {
        pane_id: u64,
        block_id: u64,
        row_id: i64,
    },
    PathSuggestion {
        pane_id: u64,
        input: String,
        suffix: Option<String>,
    },
}

/// UI-safe non-blocking handle to the background SQLite + path-autocomplete engine.
pub struct AsyncHistory {
    tx: Sender<HistoryJob>,
    rx: Receiver<HistoryResult>,
    recent_cache: Arc<RwLock<Vec<HistoryEntry>>>,
}

impl AsyncHistory {
    pub fn spawn_default(wake_cb: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        Self::spawn_with_path(None, wake_cb)
    }

    pub fn spawn_at(db_path: PathBuf, wake_cb: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        Self::spawn_with_path(Some(db_path), wake_cb)
    }

    fn spawn_with_path(
        db_path: Option<PathBuf>,
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let (tx, job_rx) = unbounded::<HistoryJob>();
        let (res_tx, rx) = unbounded::<HistoryResult>();
        let recent_cache = Arc::new(RwLock::new(Vec::new()));
        let worker_cache = Arc::clone(&recent_cache);

        let _ = thread::Builder::new()
            .name("mt-history-worker".to_string())
            .spawn(move || {
                let store = match &db_path {
                    Some(p) => HistoryStore::open_at(p).ok(),
                    None => HistoryStore::open_default().ok(),
                };
                if let Some(s) = &store {
                    let initial = s.recent_unique(RAM_HISTORY_LIMIT);
                    *worker_cache.write() = initial;
                    if let Some(cb) = &wake_cb {
                        cb();
                    }
                }

                while let Ok(job) = job_rx.recv() {
                    match job {
                        HistoryJob::Record {
                            command,
                            cwd,
                            block_id,
                            pane_id,
                        } => {
                            if let Some(s) = &store
                                && let Ok(Some(row_id)) = s.record_command(&command, &cwd, None)
                            {
                                let _ = res_tx.send(HistoryResult::Recorded {
                                    pane_id,
                                    block_id,
                                    row_id,
                                });
                            }
                        }
                        HistoryJob::UpdateExitCode { row_id, exit_code } => {
                            if let Some(s) = &store {
                                let _ = s.update_exit_code(row_id, exit_code);
                            }
                            let mut cache = worker_cache.write();
                            if let Some(entry) = cache.iter_mut().find(|e| e.id == row_id) {
                                entry.exit_code = Some(exit_code);
                            }
                        }
                        HistoryJob::SuggestPath {
                            pane_id,
                            input,
                            cwd,
                        } => {
                            let suffix = suggest_path_suffix(&input, &cwd);
                            let _ = res_tx.send(HistoryResult::PathSuggestion {
                                pane_id,
                                input,
                                suffix,
                            });
                            if let Some(cb) = &wake_cb {
                                cb();
                            }
                        }
                    }
                }
            });

        Self {
            tx,
            rx,
            recent_cache,
        }
    }

    /// Records a command asynchronously and updates the RAM cache immediately.
    pub fn record_command(&self, pane_id: u64, block_id: u64, command: &str, cwd: &Path) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return;
        }
        {
            let mut cache = self.recent_cache.write();
            cache.retain(|e| e.command != trimmed);
            cache.insert(
                0,
                HistoryEntry {
                    id: 0,
                    command: trimmed.to_string(),
                    working_dir: cwd.to_string_lossy().into_owned(),
                    exit_code: None,
                    timestamp_ms: HistoryStore::now_ms(),
                },
            );
            if cache.len() > RAM_HISTORY_LIMIT {
                cache.truncate(RAM_HISTORY_LIMIT);
            }
        }
        let _ = self.tx.send(HistoryJob::Record {
            command: trimmed.to_string(),
            cwd: cwd.to_path_buf(),
            block_id,
            pane_id,
        });
    }

    pub fn update_exit_code(&self, row_id: i64, exit_code: i32) {
        let _ = self
            .tx
            .send(HistoryJob::UpdateExitCode { row_id, exit_code });
    }

    /// Instantaneous `<20µs` in-memory prefix autocomplete from recent history (never hits disk).
    pub fn suggest_history_suffix(&self, input: &str) -> Option<String> {
        if input.is_empty() || input.contains('\n') {
            return None;
        }
        let cache = self.recent_cache.read();
        for entry in cache.iter() {
            if entry.command.len() > input.len()
                && let Some(suffix) = entry.command.strip_prefix(input)
            {
                return Some(suffix.to_string());
            }
        }
        None
    }

    /// Dispatches an asynchronous filesystem path scan for `input` in `cwd`.
    pub fn request_path_suggestion(&self, pane_id: u64, input: String, cwd: PathBuf) {
        let _ = self.tx.send(HistoryJob::SuggestPath {
            pane_id,
            input,
            cwd,
        });
    }

    /// Returns a snapshot of recent deduplicated commands from RAM (never hits disk).
    pub fn recent_snapshot(&self, limit: usize) -> Vec<HistoryEntry> {
        self.recent_cache
            .read()
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn poll_results(&self) -> Vec<HistoryResult> {
        let mut out = Vec::new();
        while let Ok(r) = self.rx.try_recv() {
            out.push(r);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    #[test]
    fn async_history_serves_instant_ram_suffix_and_background_path_scan() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mt-hist-async-{nanos}"));
        fs::create_dir_all(dir.join("alpha_module")).unwrap();

        let history = AsyncHistory::spawn_at(dir.join("history.sqlite"), None);
        history.record_command(1, 1, "cargo test --workspace", &dir);
        assert_eq!(
            history.suggest_history_suffix("cargo te").as_deref(),
            Some("st --workspace")
        );

        history.request_path_suggestion(1, "cd alp".into(), dir.clone());
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut got_path = None;
        while Instant::now() < deadline {
            for res in history.poll_results() {
                if let HistoryResult::PathSuggestion { suffix, .. } = res {
                    got_path = suffix;
                    break;
                }
            }
            if got_path.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got_path.as_deref(), Some("ha_module/"));
        let _ = fs::remove_dir_all(dir);
    }
}
