use std::collections::BTreeMap;
use std::sync::Mutex;

use automerge::ChangeHash;

use crate::error::WeftError;
use crate::traits::LocalStore;
use crate::types::{DocumentId, LocalProfile, LocalUserId};

#[derive(Debug, Default)]
struct InMemoryInner {
    docs: BTreeMap<DocumentId, Vec<u8>>,
    actors: BTreeMap<DocumentId, String>,
    last_seen: BTreeMap<(DocumentId, LocalUserId), Vec<ChangeHash>>,
    sync_states: BTreeMap<(DocumentId, String), Vec<u8>>,
    local_profile: Option<LocalProfile>,
}

/// Thread-safe in-memory [`LocalStore`] implementation for headless unit and property tests.
#[derive(Debug, Default)]
pub struct InMemoryStore {
    inner: Mutex<InMemoryInner>,
}

impl InMemoryStore {
    /// Creates an empty `InMemoryStore`.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(
        &self,
        operation: &str,
    ) -> Result<std::sync::MutexGuard<'_, InMemoryInner>, WeftError> {
        self.inner.lock().map_err(|_| WeftError::PersistenceError {
            operation: operation.to_string(),
            detail: "in-memory store mutex poisoned".to_string(),
        })
    }
}

impl LocalStore for InMemoryStore {
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("save_doc_bytes")?;
        guard.docs.insert(*doc_id, bytes.to_vec());
        Ok(())
    }

    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("append_doc_changes")?;
        guard
            .docs
            .get_mut(doc_id)
            .ok_or(WeftError::DocumentNotFound(*doc_id))?
            .extend_from_slice(changes);
        Ok(())
    }

    fn flush_doc_changes(&self, _doc_id: &DocumentId) -> Result<(), WeftError> {
        Ok(())
    }

    fn load_doc_bytes(&self, doc_id: &DocumentId) -> Result<Option<Vec<u8>>, WeftError> {
        let guard = self.lock_inner("load_doc_bytes")?;
        Ok(guard.docs.get(doc_id).cloned())
    }

    fn save_doc_actor(&self, doc_id: &DocumentId, actor_id_hex: &str) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("save_doc_actor")?;
        guard.actors.insert(*doc_id, actor_id_hex.to_string());
        Ok(())
    }

    fn load_doc_actor(&self, doc_id: &DocumentId) -> Result<Option<String>, WeftError> {
        let guard = self.lock_inner("load_doc_actor")?;
        Ok(guard.actors.get(doc_id).cloned())
    }

    fn save_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
        heads: &[ChangeHash],
    ) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("save_last_seen")?;
        guard.last_seen.insert((*doc_id, *user_id), heads.to_vec());
        Ok(())
    }

    fn load_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
    ) -> Result<Option<Vec<ChangeHash>>, WeftError> {
        let guard = self.lock_inner("load_last_seen")?;
        Ok(guard.last_seen.get(&(*doc_id, *user_id)).cloned())
    }

    fn save_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
        encoded_state: &[u8],
    ) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("save_sync_state")?;
        guard
            .sync_states
            .insert((*doc_id, peer_key.to_string()), encoded_state.to_vec());
        Ok(())
    }

    fn load_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        let guard = self.lock_inner("load_sync_state")?;
        Ok(guard
            .sync_states
            .get(&(*doc_id, peer_key.to_string()))
            .cloned())
    }

    fn save_local_profile(&self, profile: &LocalProfile) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("save_local_profile")?;
        guard.local_profile = Some(profile.clone());
        Ok(())
    }

    fn load_local_profile(&self) -> Result<Option<LocalProfile>, WeftError> {
        let guard = self.lock_inner("load_local_profile")?;
        Ok(guard.local_profile.clone())
    }

    fn list_document_ids(&self) -> Result<Vec<DocumentId>, WeftError> {
        let guard = self.lock_inner("list_document_ids")?;
        Ok(guard.docs.keys().copied().collect())
    }

    fn delete_document(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        let mut guard = self.lock_inner("delete_document")?;
        guard.docs.remove(doc_id);
        guard.actors.remove(doc_id);
        guard.last_seen.retain(|(id, _), _| id != doc_id);
        guard.sync_states.retain(|(id, _), _| id != doc_id);
        Ok(())
    }
}
