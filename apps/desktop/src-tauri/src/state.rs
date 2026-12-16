use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use weft_core::{
    DiffDigest, DocumentId, FsLocalStore, LocalProfile, PeerAddress, ProjectedTree, WeftError,
    WeftService,
};
use weft_sync::{
    format_endpoint, LanSyncClient, LanSyncServer, LanSyncServerHandle, MdnsDiscovery,
};

use crate::error::IpcError;

const DEFAULT_DEBOUNCE_MS: u64 = 600;
const DEFAULT_CONNECT_TIMEOUT_MS: u64 = 3_000;

/// Controlled usability-study mode toggle (`FR-031`, `NFR-012`, `AC-031`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudyMode {
    /// Treatment condition: attributed semantic review digest panel enabled.
    Review,
    /// Conventional baseline: identical editor and on-demand LAN sync with review digest hidden.
    SilentMerge,
}

/// Complete workspace UI snapshot returned to React (`apps/desktop/src`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub local_profile: Option<LocalProfile>,
    pub active_doc_id: Option<DocumentId>,
    pub projected_tree: Option<ProjectedTree>,
    pub review_digest: Option<DiffDigest>,
    /// Optional default `start_heads` frontier tracked per document (`WeftService::checkpoint_baselines`), hex-encoded.
    pub checkpoint_baseline_heads: Option<Vec<String>>,
    pub study_mode: StudyMode,
    pub local_listen_addr: String,
    pub mdns_enabled: bool,
}

struct PendingDebounce {
    generation: u64,
    handle: JoinHandle<()>,
}

#[derive(Default)]
struct DebounceFlushState {
    next_gen: u64,
    pending: BTreeMap<DocumentId, PendingDebounce>,
}

/// Shared Tauri application state holding core service, LAN transport, mDNS, and debounce coordinator.
pub struct AppState {
    pub service: Arc<Mutex<WeftService<FsLocalStore>>>,
    pub sync_client: LanSyncClient,
    pub sync_server: Mutex<Option<LanSyncServerHandle>>,
    pub mdns: Mutex<MdnsDiscovery>,
    pub active_doc_id: Mutex<Option<DocumentId>>,
    pub study_mode: Mutex<StudyMode>,
    pub local_listen_addr: String,
    listen_port: u16,
    runtime: Handle,
    debounce: Arc<Mutex<DebounceFlushState>>,
    debounce_delay: Duration,
}

impl AppState {
    /// Bootstraps `FsLocalStore`, `WeftService`, and `LanSyncServer` on `bind_addr`.
    pub async fn bootstrap(
        workspace_dir: PathBuf,
        bind_addr: PeerAddress,
    ) -> Result<Self, WeftError> {
        let store = FsLocalStore::new(workspace_dir)?;
        let service = Arc::new(Mutex::new(WeftService::new(store)?));
        let server = LanSyncServer::bind(bind_addr, Arc::clone(&service)).await?;
        let bound_addr = server.local_addr().clone();
        let listen_port = bound_addr.port;
        let local_listen_addr = format_endpoint(&bound_addr);
        let server_handle = server.spawn();
        let runtime = Handle::current();

        Ok(Self {
            service,
            sync_client: LanSyncClient::new(DEFAULT_CONNECT_TIMEOUT_MS),
            sync_server: Mutex::new(Some(server_handle)),
            mdns: Mutex::new(MdnsDiscovery::new_disabled()),
            active_doc_id: Mutex::new(None),
            study_mode: Mutex::new(StudyMode::Review),
            local_listen_addr,
            listen_port,
            runtime,
            debounce: Arc::new(Mutex::new(DebounceFlushState::default())),
            debounce_delay: Duration::from_millis(DEFAULT_DEBOUNCE_MS),
        })
    }

    /// Returns the bound TCP listening port for LAN sync and mDNS advertisement.
    pub fn listen_port(&self) -> u16 {
        self.listen_port
    }

    /// Schedules or resets the per-document debounced auto-commit flush (`FR-011`).
    pub fn schedule_debounced_flush(&self, doc_id: DocumentId) {
        let Ok(mut guard) = self.debounce.lock() else {
            return;
        };
        guard.next_gen += 1;
        let gen = guard.next_gen;
        if let Some(prev) = guard.pending.remove(&doc_id) {
            prev.handle.abort();
        }

        let service = Arc::clone(&self.service);
        let debounce = Arc::clone(&self.debounce);
        let delay = self.debounce_delay;
        let handle = self.runtime.spawn(async move {
            tokio::time::sleep(delay).await;
            let is_current = {
                match debounce.lock() {
                    Ok(mut db) => {
                        if db.pending.get(&doc_id).is_some_and(|p| p.generation == gen) {
                            db.pending.remove(&doc_id);
                            true
                        } else {
                            false
                        }
                    }
                    Err(_) => false,
                }
            };
            if is_current {
                if let Ok(mut svc) = service.lock() {
                    let _ = svc.flush_document(doc_id);
                }
            }
        });

        guard.pending.insert(
            doc_id,
            PendingDebounce {
                generation: gen,
                handle,
            },
        );
    }

    /// Cancels any pending debounced flush timer for `doc_id`, returning `true` if one was armed.
    pub fn cancel_debounce(&self, doc_id: DocumentId) -> bool {
        let Ok(mut guard) = self.debounce.lock() else {
            return false;
        };
        if let Some(prev) = guard.pending.remove(&doc_id) {
            prev.handle.abort();
            true
        } else {
            false
        }
    }

    /// Cancels any pending debounce timer for `doc_id` and immediately flushes it if pending or active.
    pub fn flush_if_pending(&self, doc_id: DocumentId) -> Result<(), IpcError> {
        if self.cancel_debounce(doc_id) {
            let mut svc = self
                .service
                .lock()
                .map_err(|_| IpcError::internal_lock("flush_if_pending"))?;
            svc.flush_document(doc_id)?;
        }
        Ok(())
    }

    /// Cancels all pending debounced flushes and commits any open documents immediately.
    pub fn flush_all_pending(&self) {
        let mut docs_to_flush = BTreeSet::new();
        if let Ok(mut guard) = self.debounce.lock() {
            let keys: Vec<DocumentId> = guard.pending.keys().copied().collect();
            for doc_id in keys {
                if let Some(pending) = guard.pending.remove(&doc_id) {
                    pending.handle.abort();
                    docs_to_flush.insert(doc_id);
                }
            }
        }
        if let Ok(active_guard) = self.active_doc_id.lock() {
            if let Some(doc_id) = *active_guard {
                docs_to_flush.insert(doc_id);
            }
        }
        if docs_to_flush.is_empty() {
            return;
        }
        if let Ok(mut svc) = self.service.lock() {
            if svc.get_local_profile().ok().flatten().is_some() {
                for doc_id in docs_to_flush {
                    let _ = svc.flush_document(doc_id);
                }
            }
        }
    }

    /// Idempotently flushes pending edits, stops mDNS discovery, and stops the LAN sync listener.
    pub fn shutdown(&self) {
        self.flush_all_pending();
        if let Ok(mut mdns) = self.mdns.lock() {
            mdns.shutdown();
        }
        if let Ok(mut server) = self.sync_server.lock() {
            if let Some(mut handle) = server.take() {
                handle.shutdown();
            }
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.shutdown();
    }
}
