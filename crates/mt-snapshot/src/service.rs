//! Non-blocking background worker (`mt-snapshot-worker`) for dirty-only incremental checkpoints
//! and bounded-timeout quit flush so app shutdown / OS reboot is never blocked.

use crate::store::{SaveOutcome, SnapshotStore};
use crossbeam_channel::{Receiver, Sender, unbounded};
use mt_vt::EngineSnapshotData;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

enum SnapshotJob {
    Save {
        pane_key: String,
        data: Box<EngineSnapshotData>,
        protected_keys: HashSet<String>,
    },
    Delete(String),
    PruneOrphans(HashSet<String>),
    ClearAll,
    Flush(Sender<()>),
}

/// Events surfaced back to the UI thread without blocking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotEvent {
    UsageUpdated(u64),
    QuotaExceeded { used_bytes: u64, cap_bytes: u64 },
    Cleared,
}

/// UI-safe handle to the background snapshot persistence worker.
pub struct SnapshotService {
    tx: Sender<SnapshotJob>,
    rx: Receiver<SnapshotEvent>,
    store: SnapshotStore,
    cached_usage: Arc<AtomicU64>,
}

impl SnapshotService {
    pub fn spawn(
        dir: PathBuf,
        cap_bytes: u64,
        wake_cb: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let store = SnapshotStore::new(dir, cap_bytes);
        let initial_usage = store.usage_bytes();
        let cached_usage = Arc::new(AtomicU64::new(initial_usage));

        let (tx, job_rx) = unbounded::<SnapshotJob>();
        let (ev_tx, rx) = unbounded::<SnapshotEvent>();
        let worker_store = store.clone();
        let worker_usage = Arc::clone(&cached_usage);

        let _ = thread::Builder::new()
            .name("mt-snapshot-worker".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    match job {
                        SnapshotJob::Save {
                            pane_key,
                            data,
                            protected_keys,
                        } => {
                            let outcome = worker_store.save_pane(&pane_key, &data, &protected_keys);
                            let usage = worker_store.usage_bytes();
                            worker_usage.store(usage, Ordering::Relaxed);
                            let _ = ev_tx.send(SnapshotEvent::UsageUpdated(usage));
                            if let SaveOutcome::QuotaExceeded {
                                used_bytes,
                                cap_bytes,
                            } = outcome
                            {
                                let _ = ev_tx.send(SnapshotEvent::QuotaExceeded {
                                    used_bytes,
                                    cap_bytes,
                                });
                            }
                            if let Some(cb) = &wake_cb {
                                cb();
                            }
                        }
                        SnapshotJob::Delete(key) => {
                            worker_store.delete_pane(&key);
                            let usage = worker_store.usage_bytes();
                            worker_usage.store(usage, Ordering::Relaxed);
                            let _ = ev_tx.send(SnapshotEvent::UsageUpdated(usage));
                        }
                        SnapshotJob::PruneOrphans(active) => {
                            worker_store.prune_orphans(&active);
                            let usage = worker_store.usage_bytes();
                            worker_usage.store(usage, Ordering::Relaxed);
                            let _ = ev_tx.send(SnapshotEvent::UsageUpdated(usage));
                        }
                        SnapshotJob::ClearAll => {
                            let _ = worker_store.clear_all();
                            worker_usage.store(0, Ordering::Relaxed);
                            let _ = ev_tx.send(SnapshotEvent::Cleared);
                            if let Some(cb) = &wake_cb {
                                cb();
                            }
                        }
                        SnapshotJob::Flush(done_tx) => {
                            let _ = done_tx.send(());
                        }
                    }
                }
            });

        Self {
            tx,
            rx,
            store,
            cached_usage,
        }
    }

    pub fn store(&self) -> &SnapshotStore {
        &self.store
    }

    pub fn cached_usage_bytes(&self) -> u64 {
        self.cached_usage.load(Ordering::Relaxed)
    }

    pub fn cap_bytes(&self) -> u64 {
        self.store.cap_bytes()
    }

    pub fn enqueue_save(
        &self,
        pane_key: String,
        data: EngineSnapshotData,
        protected_keys: HashSet<String>,
    ) {
        let _ = self.tx.send(SnapshotJob::Save {
            pane_key,
            data: Box::new(data),
            protected_keys,
        });
    }

    pub fn enqueue_delete(&self, pane_key: String) {
        let _ = self.tx.send(SnapshotJob::Delete(pane_key));
    }

    pub fn enqueue_prune_orphans(&self, active_keys: HashSet<String>) {
        let _ = self.tx.send(SnapshotJob::PruneOrphans(active_keys));
    }

    pub fn enqueue_clear_all(&self) {
        let _ = self.tx.send(SnapshotJob::ClearAll);
    }

    /// Waits for pending saves up to `timeout` so app shutdown / OS reboot is never blocked.
    pub fn flush_bounded(&self, timeout: Duration) -> bool {
        let (done_tx, done_rx) = crossbeam_channel::bounded::<()>(1);
        if self.tx.send(SnapshotJob::Flush(done_tx)).is_err() {
            return true;
        }
        let deadline = Instant::now() + timeout;
        done_rx.recv_deadline(deadline).is_ok()
    }

    pub fn poll_events(&self) -> Vec<SnapshotEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}
