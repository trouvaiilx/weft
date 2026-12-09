//! Lock-free-over-I/O synchronization session implementing `SyncRoundHandler` (`Synchronization-Design.md`).

use std::sync::{Arc, Mutex, MutexGuard};

use crate::error::WeftError;
use crate::service::WeftService;
use crate::traits::{LocalStore, SyncRoundHandler};
use crate::types::DocumentId;

/// Acquires the `WeftService` mutex transiently, mapping mutex poisoning to `PersistenceError`.
pub(crate) fn lock_service<S: LocalStore>(
    service: &Arc<Mutex<WeftService<S>>>,
) -> Result<MutexGuard<'_, WeftService<S>>, WeftError> {
    service.lock().map_err(|_| WeftError::PersistenceError {
        operation: "service_lock".to_string(),
        detail: "WeftService mutex poisoned".to_string(),
    })
}

/// Lock-free-over-I/O sync session handle for outbound and inbound Automerge sync exchanges.
///
/// Locks `Arc<Mutex<WeftService<S>>>` strictly for short synchronous CRDT/store steps and
/// drops the `MutexGuard` before returning to async transport callers.
pub struct ServiceSyncSession<S: LocalStore> {
    service: Arc<Mutex<WeftService<S>>>,
    doc_id: DocumentId,
    peer_key: String,
    sync_state: automerge::sync::State,
    is_initial_pull: bool,
    received_any_payload: bool,
    local_quiescent: bool,
    finalized: bool,
    finalized_heads: Vec<String>,
}

impl<S: LocalStore> ServiceSyncSession<S> {
    pub(crate) fn new(
        service: Arc<Mutex<WeftService<S>>>,
        doc_id: DocumentId,
        peer_key: String,
        sync_state: automerge::sync::State,
        is_initial_pull: bool,
    ) -> Self {
        Self {
            service,
            doc_id,
            peer_key,
            sync_state,
            is_initial_pull,
            received_any_payload: false,
            local_quiescent: false,
            finalized: false,
            finalized_heads: Vec::new(),
        }
    }

    /// Returns the document identifier bound to this session.
    pub fn doc_id(&self) -> DocumentId {
        self.doc_id
    }

    /// Returns the peer key bound to this session.
    pub fn peer_key(&self) -> &str {
        &self.peer_key
    }

    /// Returns whether this session has already been finalized.
    pub fn is_finalized(&self) -> bool {
        self.finalized
    }
}

impl<S: LocalStore> SyncRoundHandler for ServiceSyncSession<S> {
    fn generate_next_message(&mut self) -> Result<Option<Vec<u8>>, WeftError> {
        let msg = {
            let mut guard = lock_service(&self.service)?;
            guard.step_sync_generate(self.doc_id, &mut self.sync_state)?
        };
        self.local_quiescent = msg.is_none();
        Ok(msg)
    }

    fn receive_message(&mut self, msg_bytes: &[u8]) -> Result<(), WeftError> {
        {
            let mut guard = lock_service(&self.service)?;
            guard.step_sync_receive(
                self.doc_id,
                &self.peer_key,
                &mut self.sync_state,
                msg_bytes,
            )?;
        }
        self.received_any_payload = true;
        self.local_quiescent = false;
        Ok(())
    }

    fn is_converged(&self) -> bool {
        self.local_quiescent
    }

    fn finalize(&mut self, converged: bool) -> Result<Vec<String>, WeftError> {
        if self.finalized {
            return Ok(self.finalized_heads.clone());
        }
        let heads = {
            let mut guard = lock_service(&self.service)?;
            guard.finish_sync_session(
                self.doc_id,
                &self.peer_key,
                &self.sync_state,
                self.is_initial_pull,
                self.received_any_payload,
                converged,
            )?
        };
        self.finalized = true;
        self.finalized_heads = heads.clone();
        Ok(heads)
    }
}

impl<S: LocalStore> Drop for ServiceSyncSession<S> {
    fn drop(&mut self) {
        if !self.finalized {
            if let Ok(mut guard) = self.service.lock() {
                let _ = guard.finish_sync_session(
                    self.doc_id,
                    &self.peer_key,
                    &self.sync_state,
                    self.is_initial_pull,
                    self.received_any_payload,
                    false,
                );
            }
            self.finalized = true;
        }
    }
}
