//! Saves documents to disk, and stands by the ones it could not save.
//!
//! An edit is in memory at once and on disk once typing pauses. Should the disk be full or the
//! file locked, the edit stays in memory, the webview is told ([`SAVE_STATE_EVENT`]) and the save
//! is tried again until it works, so that nobody finds out only after closing Weft.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use weft_core::{DocumentId, FsLocalStore, WeftService};

use crate::live::EventBridge;

/// Webview event listing the documents whose latest edits could not be saved. Sent after every
/// failed try, and with an empty list once all are saved.
pub const SAVE_STATE_EVENT: &str = "weft://save-state";

/// How long typing must pause before it is saved (`FR-011`).
const TYPING_PAUSE: Duration = Duration::from_millis(600);
const RETRY_AFTER: Duration = Duration::from_secs(3);

pub struct Saver {
    service: Arc<Mutex<WeftService<FsLocalStore>>>,
    bridge: Arc<EventBridge>,
    runtime: Handle,
    timers: Mutex<BTreeMap<DocumentId, JoinHandle<()>>>,
    failed: Mutex<BTreeSet<DocumentId>>,
}

impl Saver {
    pub fn new(
        service: Arc<Mutex<WeftService<FsLocalStore>>>,
        bridge: Arc<EventBridge>,
        runtime: Handle,
    ) -> Arc<Self> {
        Arc::new(Self {
            service,
            bridge,
            runtime,
            timers: Mutex::default(),
            failed: Mutex::default(),
        })
    }

    /// Saves `doc_id` once typing has paused, starting the wait again if it was running.
    pub fn save_after_typing(self: &Arc<Self>, doc_id: DocumentId) {
        self.save_after(doc_id, TYPING_PAUSE);
    }

    fn save_after(self: &Arc<Self>, doc_id: DocumentId, delay: Duration) {
        let saver = Arc::clone(self);
        let timer = self.runtime.spawn(async move {
            tokio::time::sleep(delay).await;
            saver.save(doc_id);
        });
        if let Some(earlier) = lock(&self.timers).insert(doc_id, timer) {
            earlier.abort();
        }
    }

    /// Saves the edits of `doc_id` that are not on disk, if there are any, and tries again later
    /// if that fails.
    pub fn save(self: &Arc<Self>, doc_id: DocumentId) {
        if !self.try_save(doc_id) {
            self.save_after(doc_id, RETRY_AFTER);
        }
    }

    /// Saves every document now. Returns those that could not be saved, with their titles.
    pub fn save_all(self: &Arc<Self>) -> Vec<String> {
        let unsaved = WeftService::lock_shared(&self.service).unsaved_documents();
        let failed: Vec<DocumentId> = unsaved
            .into_iter()
            .filter(|&doc_id| !self.try_save(doc_id))
            .collect();
        for &doc_id in &failed {
            self.save_after(doc_id, RETRY_AFTER);
        }
        let service = WeftService::lock_shared(&self.service);
        failed
            .into_iter()
            .map(|doc_id| {
                service
                    .document_title(doc_id)
                    .unwrap_or_else(|_| doc_id.to_string())
            })
            .collect()
    }

    /// Stops watching a document that has been deleted here.
    pub fn forget(&self, doc_id: DocumentId) {
        if let Some(timer) = lock(&self.timers).remove(&doc_id) {
            timer.abort();
        }
        self.note(doc_id, true);
    }

    /// Saves what can be saved and stops the timers, which would otherwise keep the workspace
    /// open.
    pub fn shutdown(self: &Arc<Self>) {
        self.save_all();
        for (_, timer) in std::mem::take(&mut *lock(&self.timers)) {
            timer.abort();
        }
    }

    fn try_save(&self, doc_id: DocumentId) -> bool {
        let saved = {
            let mut service = WeftService::lock_shared(&self.service);
            !service.has_unsaved_edits(doc_id)
                || match service.flush_document(doc_id) {
                    Ok(_) => true,
                    Err(err) => {
                        let code = weft_sync::weft_error_code(&err);
                        eprintln!("[weft-desktop] could not save doc_id={doc_id}: {code}");
                        false
                    }
                }
        };
        self.note(doc_id, saved);
        saved
    }

    fn note(&self, doc_id: DocumentId, saved: bool) {
        let mut failed = lock(&self.failed);
        let changed = if saved {
            failed.remove(&doc_id)
        } else {
            failed.insert(doc_id);
            true
        };
        if changed {
            self.bridge.send_unsaved(&failed);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
