//! Stateful `WeftService<S>` orchestrating documents, persistence, checkpoints, and peer sync (`Component-Design.md` §2.5).

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};

use automerge::{ActorId, ChangeHash};

use crate::document::{contain_panic, WeftDocument};
use crate::error::WeftError;
use crate::fs_store::encode_peer_key_hex;
use crate::projection::current_epoch_ms;
use crate::sync_session::ServiceSyncSession;
use crate::traits::{LocalStore, SyncRoundHandler, SyncTransport};
use crate::types::{
    BodyBlock, CheckpointId, ClashChoice, DiffDigest, DocumentId, DocumentSummary, LocalProfile,
    LocalUserId, NodeId, PeerAddress, ProjectedTree, ReviewState, SharedDocSummary,
    SyncSessionOutcome,
};

/// Stateful application service orchestrating `WeftDocument` operations, `LocalStore`
/// atomic persistence, `last_seen_heads` checkpoints, and sync session coordination.
pub struct WeftService<S: LocalStore> {
    /// Shared so that a disk flush can run without the service lock (see [`Self::store`]).
    store: Arc<S>,
    active_docs: BTreeMap<DocumentId, WeftDocument>,
    session_shared: BTreeMap<DocumentId, bool>,
    checkpoint_baselines: BTreeMap<DocumentId, Vec<ChangeHash>>,
    synced_docs: BTreeSet<DocumentId>,
    /// Documents changed by live sync since they were last written to disk (Stage 6f).
    live_dirty: BTreeSet<DocumentId>,
    /// Documents on disk that the last [`Self::list_documents`] could not read.
    unreadable: BTreeSet<DocumentId>,
    /// What [`Self::list_documents`] last worked out about each document.
    listed: BTreeMap<DocumentId, Listed>,
}

/// What the document list shows of a document, and everything that depends on. The list is read
/// after every change, and comparing two versions of a large document takes long.
///
/// A document that is not open cannot change, so what is kept about it holds until it is opened:
/// see [`WeftService::close`].
#[derive(Debug, Clone)]
struct Listed {
    heads: Vec<ChangeHash>,
    stored_seen: Option<Vec<ChangeHash>>,
    own_actors: Option<[ActorId; 2]>,
    title: String,
    /// The part of `stored_seen` that is in the document (see [`known_heads`]).
    seen: Option<Vec<ChangeHash>>,
    /// How many changes the review shows between `seen` and `heads`.
    review_items: usize,
}

/// What applying one live sync message did (Stage 6f, `ADR-0011` §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveReceipt {
    /// True when the message brought changes this replica did not have.
    pub heads_changed: bool,
    /// True when this replica now holds exactly the heads the peer last announced.
    pub in_sync: bool,
}

impl<S: LocalStore> WeftService<S> {
    /// Initializes `WeftService` around a concrete `LocalStore` implementation.
    pub fn new(store: S) -> Result<Self, WeftError> {
        Ok(Self {
            store: Arc::new(store),
            active_docs: BTreeMap::new(),
            session_shared: BTreeMap::new(),
            checkpoint_baselines: BTreeMap::new(),
            synced_docs: BTreeSet::new(),
            live_dirty: BTreeSet::new(),
            unreadable: BTreeSet::new(),
            listed: BTreeMap::new(),
        })
    }

    /// The store, for [`LocalStore::flush_doc_changes`]: whoever sends a message produced by
    /// [`Self::live_generate`] flushes the document first, after releasing the service lock.
    pub fn store(&self) -> Arc<S> {
        Arc::clone(&self.store)
    }

    /// Locks a service shared between threads, recovering it if a panic was holding the lock.
    ///
    /// Rust marks such a lock as poisoned, and treating that as an error meant one panic made
    /// every later save fail until a restart. Instead each open document is read back from its
    /// own saved form (see `WeftDocument::rebuilt`), which keeps its edits; one that does not
    /// survive that is dropped and read again from disk when next used. Disk holds every edit
    /// that was sent to anyone (`log_unsaved_edits`), so the copy still syncs with theirs.
    pub fn lock_shared(service: &Mutex<Self>) -> MutexGuard<'_, Self> {
        match service.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                guard.recover_after_panic();
                service.clear_poison();
                guard
            }
        }
    }

    fn recover_after_panic(&mut self) {
        let doc_ids: Vec<DocumentId> = self.active_docs.keys().copied().collect();
        for doc_id in doc_ids {
            self.recover_doc_after_panic(doc_id);
        }
    }

    fn recover_doc_after_panic(&mut self, doc_id: DocumentId) {
        let Some(doc) = self.close(doc_id) else {
            return;
        };
        match doc.rebuilt() {
            Some(doc) => {
                // Its last edits may not be on disk yet.
                self.live_dirty.insert(doc_id);
                self.active_docs.insert(doc_id, doc);
            }
            None => {
                eprintln!("[weft-core] reloading doc_id={doc_id} from disk after a panic");
                self.drop_from_memory(doc_id);
            }
        }
    }

    /// Applies a peer's sync message to a document in memory.
    ///
    /// Some malformed messages make Automerge panic. That ends the exchange with an error like
    /// any other message that makes no sense: the document is put right, and `sync_state` stays
    /// as it was.
    fn receive_sync_message(
        &mut self,
        doc_id: DocumentId,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<(), WeftError> {
        let doc = self
            .active_docs
            .get_mut(&doc_id)
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        let mut next_state = sync_state.clone();
        let received = catch_unwind(AssertUnwindSafe(|| {
            doc.receive_sync_message(&mut next_state, msg_bytes)
        }));
        let Ok(received) = received else {
            self.recover_doc_after_panic(doc_id);
            return Err(WeftError::ProtocolError("unreadable sync message".into()));
        };
        received?;
        *sync_state = next_state;
        Ok(())
    }

    /// Forgets what is in memory of a document, so that its next use reads it from disk.
    fn drop_from_memory(&mut self, doc_id: DocumentId) {
        self.close(doc_id);
        self.live_dirty.remove(&doc_id);
    }

    /// Takes a document out of the open ones. Nothing else may: what [`Self::listed`] has of it
    /// can be from before it was opened and changed.
    fn close(&mut self, doc_id: DocumentId) -> Option<WeftDocument> {
        self.listed.remove(&doc_id);
        self.active_docs.remove(&doc_id)
    }

    /// Configures or updates the installation's local identity (`display_name` + `ActorId`) (`FR-015`).
    pub fn set_local_profile(&mut self, display_name: String) -> Result<LocalProfile, WeftError> {
        let trimmed = display_name.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "display_name cannot be blank".into(),
            ));
        }

        let now = current_epoch_ms();
        match self.store.load_local_profile()? {
            None => {
                let profile = LocalProfile {
                    local_user_id: LocalUserId::new(),
                    actor_id_hex: ActorId::random().to_hex_string(),
                    display_name: trimmed.to_string(),
                    updated_at_ms: now,
                };
                self.store.save_local_profile(&profile)?;
                Ok(profile)
            }
            Some(existing) => {
                let actor = parse_actor_id(&existing.actor_id_hex)?;
                let updated = LocalProfile {
                    local_user_id: existing.local_user_id,
                    actor_id_hex: existing.actor_id_hex,
                    display_name: trimmed.to_string(),
                    updated_at_ms: now,
                };
                self.store.save_local_profile(&updated)?;

                let doc_ids: Vec<DocumentId> = self.active_docs.keys().copied().collect();
                for doc_id in doc_ids {
                    let own = self.copy_actor(doc_id, actor.clone())?;
                    let Some(doc) = self
                        .active_docs
                        .get_mut(&doc_id)
                        .filter(|d| !d.last_committed_heads().is_empty())
                    else {
                        continue;
                    };
                    doc.set_actor(own.clone());
                    if doc.participates_actor(&own)? {
                        doc.upsert_actor(trimmed, now)?;
                        doc.flush_commit()?;
                        save_doc(&*self.store, doc)?;
                    }
                }

                Ok(updated)
            }
        }
    }

    /// Returns the persisted local identity profile if configured (`FR-015`).
    pub fn get_local_profile(&self) -> Result<Option<LocalProfile>, WeftError> {
        self.store.load_local_profile()
    }

    /// Lists all isolated documents in local storage along with `ReviewState` (`FR-002`, `FR-004`).
    ///
    /// One that cannot be read is left out, and its files as they are, so that damage to it does
    /// not keep anyone from the others. [`Self::unreadable_documents`] has those.
    pub fn list_documents(&mut self) -> Result<Vec<DocumentSummary>, WeftError> {
        let doc_ids = self.store.list_document_ids()?;
        let profile_actor = self.optional_local_actor()?;
        let mut summaries = Vec::with_capacity(doc_ids.len());
        let mut unreadable = BTreeSet::new();

        for doc_id in doc_ids {
            match self.summarize(doc_id, profile_actor.as_ref()) {
                Ok(summary) => summaries.push(summary),
                Err(err) => {
                    if !self.unreadable.contains(&doc_id) {
                        eprintln!("[weft-core] cannot read doc_id={doc_id}: {err}");
                    }
                    unreadable.insert(doc_id);
                }
            }
        }

        self.unreadable = unreadable;
        Ok(summaries)
    }

    /// The documents stored here that the last [`Self::list_documents`] could not read.
    pub fn unreadable_documents(&self) -> &BTreeSet<DocumentId> {
        &self.unreadable
    }

    fn summarize(
        &mut self,
        doc_id: DocumentId,
        profile_actor: Option<&(LocalProfile, ActorId)>,
    ) -> Result<DocumentSummary, WeftError> {
        let listed = self.look_at(doc_id, profile_actor)?;
        let review_state = if listed.review_items > 0 {
            self.synced_docs.remove(&doc_id);
            ReviewState::Unreviewed {
                unreviewed_change_count: listed.review_items,
            }
        } else if listed.seen.is_none() || self.synced_docs.contains(&doc_id) {
            ReviewState::Synced
        } else {
            ReviewState::Reviewed
        };
        let hex = |heads: Vec<ChangeHash>| heads.iter().map(ToString::to_string).collect();
        Ok(DocumentSummary {
            doc_id,
            title: listed.title,
            current_heads: hex(listed.heads),
            last_seen_heads: listed.seen.map(hex),
            review_state,
            shared_for_session: self.is_doc_shared(doc_id),
        })
    }

    /// What the list shows of a document, worked out again only if something it depends on
    /// has changed.
    fn look_at(
        &mut self,
        doc_id: DocumentId,
        profile_actor: Option<&(LocalProfile, ActorId)>,
    ) -> Result<Listed, WeftError> {
        let (stored_seen, own_actors) = match profile_actor {
            Some((profile, actor)) => (
                self.store.load_last_seen(&doc_id, &profile.local_user_id)?,
                Some(self.own_actors(doc_id, actor)?),
            ),
            None => (None, None),
        };
        let open = self
            .active_docs
            .get(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty());
        if let Some(listed) = self.listed.get(&doc_id) {
            if listed.stored_seen == stored_seen
                && listed.own_actors == own_actors
                && open.is_none_or(|d| d.last_committed_heads() == listed.heads)
            {
                return Ok(listed.clone());
            }
        }

        let mut doc = match open {
            Some(open) => open.clone(),
            None => {
                let bytes = self
                    .store
                    .load_doc_bytes(&doc_id)?
                    .ok_or(WeftError::DocumentNotFound(doc_id))?;
                let actor = profile_actor.map_or_else(placeholder_actor, |(_, a)| a.clone());
                WeftDocument::open_document(doc_id, &bytes, actor)?
            }
        };
        let listed = contain_panic(|| {
            let heads = doc.last_committed_heads().to_vec();
            let seen = known_heads(&doc, stored_seen.clone());
            let review_items = match (&seen, &own_actors) {
                (Some(seen), Some(own)) if !same_head_set(seen, &heads) => {
                    doc.compute_digest(seen, &heads, own)?.review_item_count()
                }
                _ => 0,
            };
            Ok(Listed {
                title: doc.title()?,
                heads,
                stored_seen,
                own_actors,
                seen,
                review_items,
            })
        })?;
        self.listed.insert(doc_id, listed.clone());
        Ok(listed)
    }

    /// Marks or unmarks `doc_id` as visible in the current LAN session's shared catalog (`FR-018`).
    pub fn set_doc_shared(&mut self, doc_id: DocumentId, shared: bool) -> Result<(), WeftError> {
        if !self.doc_exists_locally(&doc_id)? {
            return Err(WeftError::DocumentNotFound(doc_id));
        }
        if shared {
            self.session_shared.insert(doc_id, true);
        } else {
            self.session_shared.remove(&doc_id);
        }
        Ok(())
    }

    /// Returns `true` if `doc_id` exists locally and is marked shared for this LAN session (`FR-018`).
    pub fn is_doc_shared(&self, doc_id: DocumentId) -> bool {
        self.session_shared.get(&doc_id).copied().unwrap_or(false)
            && self.doc_exists_locally(&doc_id).unwrap_or(false)
    }

    /// Returns summaries of documents currently marked shared for LAN catalog requests (`FR-018`).
    pub fn shared_doc_summaries(&mut self) -> Result<Vec<SharedDocSummary>, WeftError> {
        let shared_ids: Vec<DocumentId> = self
            .session_shared
            .iter()
            .filter_map(|(&id, &shared)| if shared { Some(id) } else { None })
            .collect();

        let fallback_actor = self
            .optional_local_actor()?
            .map(|(_, a)| a)
            .unwrap_or_else(placeholder_actor);

        let mut summaries = Vec::new();
        for doc_id in shared_ids {
            if let Some(doc) = self
                .active_docs
                .get(&doc_id)
                .filter(|d| !d.last_committed_heads().is_empty())
            {
                summaries.push(SharedDocSummary {
                    doc_id,
                    title: doc.title()?,
                    head_count: doc.last_committed_heads().len(),
                });
            } else if let Some(bytes) = self.store.load_doc_bytes(&doc_id)? {
                let doc = WeftDocument::open_document(doc_id, &bytes, fallback_actor.clone())?;
                summaries.push(SharedDocSummary {
                    doc_id,
                    title: doc.title()?,
                    head_count: doc.last_committed_heads().len(),
                });
            }
        }
        Ok(summaries)
    }

    /// Creates a new document, registers the local actor in `actors`, initializes
    /// `last_seen_heads`, and persists atomically (`FR-001`, `FR-012`).
    pub fn create_document(&mut self, title: &str) -> Result<DocumentId, WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        let doc_id = DocumentId::new();
        let mut doc = WeftDocument::create_document(doc_id, actor, title)?;
        doc.upsert_actor(&profile.display_name, current_epoch_ms())?;
        doc.flush_commit()?;

        save_doc(&*self.store, &mut doc)?;
        let heads = doc.last_committed_heads().to_vec();
        self.store
            .save_last_seen(&doc_id, &profile.local_user_id, &heads)?;

        self.checkpoint_baselines.insert(doc_id, heads);
        self.active_docs.insert(doc_id, doc);
        self.synced_docs.insert(doc_id);
        Ok(doc_id)
    }

    /// Renames `doc_id` with an attributed `root.title` write and persists it atomically
    /// (`FR-033`, `ADR-0009` §1). Returns the stored (trimmed) title.
    ///
    /// The title is validated before the document is touched. Pending debounced edits are
    /// committed first so the rename is its own change; renaming to the current title commits
    /// nothing. Concurrent renames resolve by Automerge last-writer-wins on `root.title`.
    pub fn rename_document(
        &mut self,
        doc_id: DocumentId,
        new_title: &str,
    ) -> Result<String, WeftError> {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return Err(WeftError::InvalidOperation(
                "document title cannot be blank".into(),
            ));
        }
        let (profile, actor) = self.require_local_profile()?;

        let store = self.store();
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        let had_pending = doc.pending_ops() > 0;
        doc.flush_commit()?;
        let renamed = doc.set_title(trimmed)?;
        if renamed {
            doc.ensure_actor_upserted(&profile.display_name, current_epoch_ms())?;
            doc.flush_commit()?;
        }
        if had_pending || renamed {
            save_doc(&*store, doc)?;
        }
        Ok(trimmed.to_string())
    }

    /// Removes `doc_id` from this computer only (`FR-034`, `ADR-0009` §3). Peers keep their copies
    /// and the sync protocol is unchanged.
    ///
    /// Order: stop sharing it for this LAN session, commit and persist pending edits (so a failed
    /// delete loses nothing), remove every stored file through [`LocalStore::delete_document`],
    /// then drop the in-memory document. An in-flight sync session for it fails with
    /// `DocumentNotFound` on its next step and writes nothing. If the store delete fails, the
    /// document stays in place and its previous share flag is restored.
    pub fn delete_document(&mut self, doc_id: DocumentId) -> Result<(), WeftError> {
        if !self.doc_exists_locally(&doc_id)? {
            return Err(WeftError::DocumentNotFound(doc_id));
        }

        let previous_share = self.session_shared.remove(&doc_id);

        let result = self.flush_pending_and_delete_stored(doc_id);
        if let Err(err) = result {
            if let Some(shared) = previous_share {
                self.session_shared.insert(doc_id, shared);
            }
            return Err(err);
        }

        self.close(doc_id);
        self.checkpoint_baselines.remove(&doc_id);
        self.synced_docs.remove(&doc_id);
        self.live_dirty.remove(&doc_id);
        Ok(())
    }

    fn flush_pending_and_delete_stored(&mut self, doc_id: DocumentId) -> Result<(), WeftError> {
        if let Some(doc) = self
            .active_docs
            .get_mut(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty() && d.pending_ops() > 0)
        {
            doc.flush_commit()?;
            save_doc(&*self.store, doc)?;
        }
        self.store.delete_document(&doc_id)
    }

    /// Opens a persisted document by `DocumentId` and materializes its live `ProjectedTree` (`FR-002`).
    pub fn open_document(&mut self, doc_id: DocumentId) -> Result<ProjectedTree, WeftError> {
        let actor = self.actor_to_open(doc_id)?;

        if let Some(doc) = self
            .active_docs
            .get_mut(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty())
        {
            if doc.pending_ops() == 0 {
                doc.set_actor(actor);
            }
            self.checkpoint_baselines
                .entry(doc_id)
                .or_insert_with(|| doc.last_committed_heads().to_vec());
            return doc.project_tree(None);
        }

        let bytes = self
            .store
            .load_doc_bytes(&doc_id)?
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
        let tree = doc.project_tree(None)?;
        self.checkpoint_baselines
            .entry(doc_id)
            .or_insert_with(|| doc.last_committed_heads().to_vec());
        self.active_docs.insert(doc_id, doc);
        Ok(tree)
    }

    /// Adds a node to an open document (`FR-005`).
    pub fn add_node(
        &mut self,
        doc_id: DocumentId,
        parent_id: Option<NodeId>,
        title: String,
        initial_body: String,
        after_sibling: Option<NodeId>,
    ) -> Result<NodeId, WeftError> {
        self.mutate_doc(doc_id, |doc| {
            doc.add_node(parent_id, title, initial_body, after_sibling)
        })
    }

    /// Updates a node's plain-text `body` (`FR-006`).
    pub fn edit_node_body(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        new_body: &str,
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| doc.edit_node_body(node_id, new_body))
    }

    /// Writes a node's body as blocks with formatting (`FR-035`, `ADR-0010`), through the same
    /// debounce and commit path as [`Self::edit_node_body`].
    pub fn edit_node_body_blocks(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        blocks: &[BodyBlock],
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| doc.edit_node_body_blocks(node_id, blocks))
    }

    /// Writes the editor's body, merging any change it has not seen yet instead of undoing it
    /// (Stage 6f, `FR-044`). Returns the merged body when it differs from `blocks`.
    pub fn edit_node_body_blocks_from(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        base: &[BodyBlock],
        blocks: &[BodyBlock],
    ) -> Result<Option<Vec<BodyBlock>>, WeftError> {
        self.mutate_doc(doc_id, |doc| {
            doc.edit_node_body_blocks_from(node_id, base, blocks)
        })
    }

    /// Makes the words of a clash in the review what the user chose (`FR-054`).
    pub fn settle_clash(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        clash_id: &str,
        choice: ClashChoice,
    ) -> Result<(), WeftError> {
        let (profile, _) = self.require_local_profile()?;
        let last_seen = self
            .store
            .load_last_seen(&doc_id, &profile.local_user_id)?
            .unwrap_or_default();
        self.mutate_doc(doc_id, |doc| {
            let last_seen = known_heads(doc, Some(last_seen)).unwrap_or_default();
            doc.settle_clash(&last_seen, node_id, clash_id, choice)
        })
    }

    /// Renames a live node's `title` (`FR-007`).
    pub fn rename_node(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        new_title: String,
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| doc.rename_node(node_id, new_title))
    }

    /// Tombstones a live node and hides its subtree (`FR-008`).
    pub fn delete_node_subtree(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| doc.delete_node_subtree(node_id))
    }

    /// Moves a live node beneath a different parent or root (`FR-009`).
    pub fn move_node(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| {
            doc.move_node(node_id, new_parent, after_sibling)
        })
    }

    /// Reorders a live sibling node via fractional `order_key` (`FR-010`).
    pub fn reorder_node(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        prev_sibling: Option<NodeId>,
        next_sibling: Option<NodeId>,
    ) -> Result<(), WeftError> {
        self.mutate_doc(doc_id, |doc| {
            doc.reorder_node(node_id, prev_sibling, next_sibling)
        })
    }

    /// Projects the canonical tree for an open `doc_id` at `at_heads` (or latest live view) strictly via `&self`,
    /// never prematurely closing open debounced `AutoCommit` transactions (`FR-003`, `FR-011`).
    pub fn project_tree(
        &self,
        doc_id: DocumentId,
        at_heads: Option<&[ChangeHash]>,
    ) -> Result<ProjectedTree, WeftError> {
        if let Some(doc) = self
            .active_docs
            .get(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty())
        {
            return doc.project_tree(at_heads);
        }
        if let Some(bytes) = self.store.load_doc_bytes(&doc_id)? {
            let actor = self
                .optional_local_actor()?
                .map(|(_, a)| a)
                .unwrap_or_else(placeholder_actor);
            let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
            return doc.project_tree(at_heads);
        }
        Err(WeftError::DocumentNotFound(doc_id))
    }

    /// The title of a document stored here, open or not.
    pub fn document_title(&self, doc_id: DocumentId) -> Result<String, WeftError> {
        if let Some(doc) = self
            .active_docs
            .get(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty())
        {
            return doc.title();
        }
        let bytes = self
            .store
            .load_doc_bytes(&doc_id)?
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        WeftDocument::open_document(doc_id, &bytes, placeholder_actor())?.title()
    }

    /// Flushes uncommitted Automerge operations for `doc_id` and persists `doc.automerge` atomically (`FR-011`).
    pub fn flush_document(&mut self, doc_id: DocumentId) -> Result<Vec<ChangeHash>, WeftError> {
        let (_, actor) = self.require_local_profile()?;
        let store = self.store();
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        let heads = doc.flush_commit()?;
        save_doc(&*store, doc)?;
        Ok(heads)
    }

    /// True when an edit made here is not on disk: typing that is not committed yet, or a save
    /// that failed.
    pub fn has_unsaved_edits(&mut self, doc_id: DocumentId) -> bool {
        self.active_docs
            .get_mut(&doc_id)
            .is_some_and(WeftDocument::has_unsaved_local_changes)
    }

    /// The documents for which [`Self::has_unsaved_edits`] holds.
    pub fn unsaved_documents(&mut self) -> Vec<DocumentId> {
        self.active_docs
            .iter_mut()
            .filter_map(|(&id, doc)| doc.has_unsaved_local_changes().then_some(id))
            .collect()
    }

    /// Flushes pending edits and attaches an optional rationale checkpoint covering `[start_heads..end_heads]` (`FR-011`, `FR-026`).
    pub fn add_rationale_checkpoint(
        &mut self,
        doc_id: DocumentId,
        start_heads: Option<&[ChangeHash]>,
        end_heads: Option<&[ChangeHash]>,
        note: String,
    ) -> Result<CheckpointId, WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        if note.trim().is_empty() {
            return Err(WeftError::EmptyRationaleNote);
        }

        let start_override = start_heads.map(|h| h.to_vec());
        let end_override = end_heads.map(|h| h.to_vec());

        let (cp_id, final_end_heads) = {
            let now = current_epoch_ms();
            let _ = self.ensure_active_doc_mut(doc_id, actor.clone())?;
            let baseline = self.checkpoint_baselines.get(&doc_id).cloned();
            let doc = self
                .active_docs
                .get_mut(&doc_id)
                .ok_or(WeftError::DocumentNotFound(doc_id))?;
            doc.ensure_actor_upserted(&profile.display_name, now)?;
            let flushed_heads = doc.flush_commit()?;

            let start = start_override
                .unwrap_or_else(|| baseline.unwrap_or_else(|| doc.last_committed_heads().to_vec()));
            let end = end_override.unwrap_or(flushed_heads);
            let cp_id = doc.add_rationale_checkpoint(&start, &end, note, now)?;
            save_doc(&*self.store, doc)?;
            (cp_id, end)
        };

        self.checkpoint_baselines.insert(doc_id, final_end_heads);
        Ok(cp_id)
    }

    /// Returns the hex-encoded checkpoint baseline frontier tracked for `doc_id`, if loaded (`ADR-0004`, `Component-Design.md` §5.1).
    pub fn checkpoint_baseline_heads(&self, doc_id: DocumentId) -> Option<Vec<String>> {
        self.checkpoint_baselines
            .get(&doc_id)
            .map(|heads| heads.iter().map(ToString::to_string).collect())
    }

    /// Computes a snapshot-locked `DiffDigest` from stored `last_seen_heads` up to `target_heads`
    /// (or current document heads when `None`) (`FR-027`..`FR-030`).
    pub fn compute_digest(
        &mut self,
        doc_id: DocumentId,
        target_heads: Option<&[ChangeHash]>,
    ) -> Result<DiffDigest, WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        let target_override = target_heads.map(|h| h.to_vec());
        let last_seen = self.store.load_last_seen(&doc_id, &profile.local_user_id)?;
        let own_actors = self.own_actors(doc_id, &actor)?;

        let store = self.store();
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        let target = match target_override {
            Some(heads) => heads,
            None => {
                let had_pending = doc.pending_ops() > 0;
                let heads = doc.heads();
                if had_pending {
                    save_doc(&*store, doc)?;
                }
                heads
            }
        };

        let doc = self
            .active_docs
            .get_mut(&doc_id)
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        let seen = known_heads(doc, last_seen.clone());
        let from = seen.clone().unwrap_or_else(|| target.clone());
        let digest = doc.compute_digest(&from, &target, &own_actors)?;

        // The list is read next, and needs this count.
        let heads = doc.last_committed_heads().to_vec();
        if same_head_set(&target, &heads) {
            let listed = Listed {
                title: doc.title()?,
                heads,
                stored_seen: last_seen,
                own_actors: Some(own_actors),
                seen,
                review_items: digest.review_item_count(),
            };
            self.listed.insert(doc_id, listed);
        }
        Ok(digest)
    }

    /// Advances local external `last_seen_heads` solely to the reviewed `target_heads` snapshot (`FR-030`).
    pub fn mark_reviewed(
        &mut self,
        doc_id: DocumentId,
        target_heads: &[ChangeHash],
    ) -> Result<(), WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        if target_heads.is_empty() {
            return Err(WeftError::InvalidHeads {
                detail: "target_heads cannot be empty".into(),
            });
        }

        let store = self.store();
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        doc.validate_heads(target_heads)?;
        // Stage 1 -> Stage 3 ordering: ensure doc.automerge is durable before advancing last_seen.json.
        if doc.pending_ops() == 0 {
            save_doc(&*store, doc)?;
        }
        self.store
            .save_last_seen(&doc_id, &profile.local_user_id, target_heads)?;
        self.synced_docs.remove(&doc_id);
        Ok(())
    }

    /// Exports `doc_id` to `.weft` archive bytes; strips local `last_seen_heads` unless backup flag is set (`FR-031`).
    ///
    /// Works while the workspace cannot be written: with a full disk, exporting to another drive
    /// may be how someone gets their work out. The edits then stay unsaved here.
    pub fn export_weft(
        &mut self,
        doc_id: DocumentId,
        include_local_last_seen: bool,
    ) -> Result<Vec<u8>, WeftError> {
        let local_profile = if include_local_last_seen {
            Some(self.require_local_profile()?.0)
        } else {
            self.optional_local_actor()?.map(|(p, _)| p)
        };

        let last_seen = match &local_profile {
            Some(profile) if include_local_last_seen => {
                self.store.load_last_seen(&doc_id, &profile.local_user_id)?
            }
            _ => None,
        };

        if let Some(doc) = self
            .active_docs
            .get_mut(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty())
        {
            doc.flush_commit()?;
            let _ = save_doc(&*self.store, doc);
            return doc.export_weft(last_seen.as_deref());
        }

        let bytes = self
            .store
            .load_doc_bytes(&doc_id)?
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        let mut doc = WeftDocument::open_document(doc_id, &bytes, placeholder_actor())?;
        doc.export_weft(last_seen.as_deref())
    }

    /// Imports `.weft` archive bytes, persists the document, and initializes `last_seen_heads` (`FR-024`, `FR-031`).
    pub fn import_weft(&mut self, archive_bytes: &[u8]) -> Result<DocumentId, WeftError> {
        let (profile, _) = self.require_local_profile()?;
        // See `copy_actor` for the new id.
        let (mut doc, embedded_last_seen) =
            WeftDocument::import_weft(archive_bytes, ActorId::random())?;
        let doc_id = doc.doc_id();

        if self.doc_exists_locally(&doc_id)? {
            return Err(WeftError::DocumentAlreadyExists(doc_id));
        }

        // Strict Stage 1 -> Stage 3 persistence order.
        save_doc(&*self.store, &mut doc)?;
        let current_heads = doc.last_committed_heads().to_vec();
        let initial_last_seen = embedded_last_seen.unwrap_or_else(|| current_heads.clone());
        self.store
            .save_last_seen(&doc_id, &profile.local_user_id, &initial_last_seen)?;

        if same_head_set(&initial_last_seen, &current_heads) {
            self.synced_docs.insert(doc_id);
        } else {
            self.synced_docs.remove(&doc_id);
        }
        self.checkpoint_baselines.insert(doc_id, current_heads);
        self.active_docs.insert(doc_id, doc);
        Ok(doc_id)
    }

    /// Prepares an outbound `ServiceSyncSession` by acquiring the service lock briefly to load
    /// or stage the target `WeftDocument` and persisted `sync::State`, then dropping the lock (`FR-019`).
    pub fn open_outbound_sync_session(
        service: Arc<Mutex<Self>>,
        peer_key: String,
        doc_id: DocumentId,
    ) -> Result<ServiceSyncSession<S>, WeftError> {
        let (sync_state, is_initial_pull) = {
            let mut guard = Self::lock_shared(&service);
            let store = guard.store();
            let (profile, actor) = guard.require_local_profile()?;
            let actor = guard.copy_actor(doc_id, actor)?;

            if let Some(doc) = guard
                .active_docs
                .get_mut(&doc_id)
                .filter(|d| !d.last_committed_heads().is_empty())
            {
                doc.set_actor(actor);
                doc.flush_commit()?;
                save_doc(&*store, doc)?;
            } else if !guard.active_docs.contains_key(&doc_id) {
                match guard.store.load_doc_bytes(&doc_id)? {
                    Some(bytes) => {
                        let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
                        guard
                            .checkpoint_baselines
                            .entry(doc_id)
                            .or_insert_with(|| doc.last_committed_heads().to_vec());
                        guard.active_docs.insert(doc_id, doc);
                    }
                    None => {
                        let doc = WeftDocument::empty_for_sync(doc_id, ActorId::random());
                        guard.active_docs.insert(doc_id, doc);
                    }
                }
            }

            let is_initial_pull = guard
                .store
                .load_last_seen(&doc_id, &profile.local_user_id)?
                .is_none();
            let sync_state = guard.load_or_recover_sync_state(&doc_id, &peer_key)?;
            (sync_state, is_initial_pull)
        };

        Ok(ServiceSyncSession::new(
            service,
            doc_id,
            peer_key,
            sync_state,
            is_initial_pull,
        ))
    }

    /// Validates `is_doc_shared(doc_id)` strictly before opening an inbound `ServiceSyncSession` (`FR-018`, `FR-019`).
    pub fn open_inbound_sync_session(
        service: Arc<Mutex<Self>>,
        peer_key: String,
        doc_id: DocumentId,
    ) -> Result<ServiceSyncSession<S>, WeftError> {
        let sync_state = {
            let mut guard = Self::lock_shared(&service);
            let store = guard.store();
            if !guard.is_doc_shared(doc_id) {
                return Err(WeftError::ProtocolError("document not shared".into()));
            }

            let actor = guard.actor_to_open(doc_id)?;

            if let Some(doc) = guard
                .active_docs
                .get_mut(&doc_id)
                .filter(|d| !d.last_committed_heads().is_empty())
            {
                doc.flush_commit()?;
                save_doc(&*store, doc)?;
            } else {
                let bytes = guard
                    .store
                    .load_doc_bytes(&doc_id)?
                    .ok_or(WeftError::DocumentNotFound(doc_id))?;
                let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
                guard
                    .checkpoint_baselines
                    .entry(doc_id)
                    .or_insert_with(|| doc.last_committed_heads().to_vec());
                guard.active_docs.insert(doc_id, doc);
            }

            guard.load_or_recover_sync_state(&doc_id, &peer_key)?
        };

        Ok(ServiceSyncSession::new(
            service, doc_id, peer_key, sync_state, false,
        ))
    }

    /// Synchronous single-step outbound Automerge sync message generator called transiently inside
    /// `ServiceSyncSession::generate_next_message`, which flushes the document before sending.
    pub fn step_sync_generate(
        &mut self,
        doc_id: DocumentId,
        sync_state: &mut automerge::sync::State,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        self.log_unsaved_edits(doc_id)?;
        let doc = self
            .active_docs
            .get_mut(&doc_id)
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        Ok(doc.generate_sync_message(sync_state))
    }

    /// Synchronous single-step inbound Automerge sync message applier called transiently inside
    /// `ServiceSyncSession::receive_message`; atomically persists `doc_bytes` then `sync::State` (`FR-020`)
    /// once committed changes exist (skipping 0-change handshake frames on `empty_for_sync`).
    pub fn step_sync_receive(
        &mut self,
        doc_id: DocumentId,
        peer_key: &str,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<(), WeftError> {
        self.receive_sync_message(doc_id, sync_state, msg_bytes)?;
        let doc = self
            .active_docs
            .get_mut(&doc_id)
            .ok_or(WeftError::DocumentNotFound(doc_id))?;

        // Strict Stage 1 -> Stage 2 flush ordering (`doc.automerge -> sync_state`).
        if !doc.last_committed_heads().is_empty() {
            save_doc(&*self.store, doc)?;
            self.store
                .save_sync_state(&doc_id, peer_key, &sync_state.encode())?;
        }
        Ok(())
    }

    /// Synchronous session finalizer: evicts staged pre-payload `empty_for_sync` entries without
    /// writing to disk, or flushes `doc.automerge -> sync_state -> last_seen.json` (`FR-020`, `FR-024`).
    pub fn finish_sync_session(
        &mut self,
        doc_id: DocumentId,
        peer_key: &str,
        sync_state: &automerge::sync::State,
        is_initial_pull: bool,
        received_any_payload: bool,
        converged: bool,
    ) -> Result<Vec<String>, WeftError> {
        let _ = received_any_payload;
        let Some(doc) = self.active_docs.get_mut(&doc_id) else {
            return Ok(Vec::new());
        };
        let current_heads = doc.last_committed_heads().to_vec();
        if current_heads.is_empty() {
            // Evict any staged pre-payload `empty_for_sync` document without disk writes
            // (including initial pulls that received only 0-change handshake frames).
            self.close(doc_id);
            return Ok(Vec::new());
        }

        // Stage 1: doc.automerge
        save_doc(&*self.store, doc)?;
        // Stage 2: sync_states/<peer_key_hex>.bin
        self.store
            .save_sync_state(&doc_id, peer_key, &sync_state.encode())?;

        // Stage 3: last_seen.json strictly on converged initial pull.
        if is_initial_pull && converged {
            let (profile, _) = self.require_local_profile()?;
            self.store
                .save_last_seen(&doc_id, &profile.local_user_id, &current_heads)?;
            self.checkpoint_baselines
                .insert(doc_id, current_heads.clone());
            self.synced_docs.insert(doc_id);
        }

        Ok(current_heads.iter().map(ToString::to_string).collect())
    }

    /// Drives an on-demand sync session with `peer` over `transport` WITHOUT holding the
    /// `Mutex<WeftService<S>>` guard across network `.await`s (`FR-013`, `FR-019`, `FR-020`).
    pub async fn sync_with_peer<T: SyncTransport>(
        service: &Arc<Mutex<Self>>,
        transport: &T,
        peer: &PeerAddress,
        peer_key: &str,
        doc_id: DocumentId,
    ) -> Result<SyncSessionOutcome, WeftError> {
        let mut session =
            Self::open_outbound_sync_session(Arc::clone(service), peer_key.to_string(), doc_id)?;

        // MutexGuard is never held across this `.await`.
        let result = transport
            .exchange_sync_messages(peer, &doc_id, &mut session)
            .await;

        match result {
            Ok(mut outcome) => {
                if !session.is_finalized() {
                    let heads = session.finalize(outcome.converged)?;
                    if outcome.new_heads.is_empty() {
                        outcome.new_heads = heads;
                    }
                }
                Ok(outcome)
            }
            Err(err) => {
                if !session.is_finalized() {
                    let _ = session.finalize(false);
                }
                Err(err)
            }
        }
    }

    // ---- Stage 6f live sessions (`ADR-0011` §3) -------------------------------------------
    //
    // A live link exchanges Automerge sync messages for as long as it stays open, so these
    // steps do not rewrite the document on every message: one they change is marked dirty and
    // written by `persist_live`, which the live engine calls on a short timer and on close.
    // Local edits do not wait for that. They go to the change log before they are sent
    // (`log_unsaved_edits`), so a crash cannot take back what a collaborator already has.

    /// Readies `doc_id` for a live link. A document not stored here yet (a join from an invite)
    /// is staged empty, as for a first pull. Returns true when it has no review frontier yet,
    /// so the frontier must be set once the first exchange has caught up.
    pub fn prepare_live_doc(&mut self, doc_id: DocumentId) -> Result<bool, WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        if self
            .active_docs
            .get(&doc_id)
            .is_some_and(|d| !d.last_committed_heads().is_empty())
        {
            self.ensure_active_doc_mut(doc_id, actor)?;
        } else if !self.active_docs.contains_key(&doc_id) {
            match self.store.load_doc_bytes(&doc_id)? {
                Some(bytes) => {
                    let actor = self.copy_actor(doc_id, actor)?;
                    let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
                    self.checkpoint_baselines
                        .entry(doc_id)
                        .or_insert_with(|| doc.last_committed_heads().to_vec());
                    self.active_docs.insert(doc_id, doc);
                }
                None => {
                    let doc = WeftDocument::empty_for_sync(doc_id, ActorId::random());
                    self.active_docs.insert(doc_id, doc);
                }
            }
        }
        Ok(self
            .store
            .load_last_seen(&doc_id, &profile.local_user_id)?
            .is_none())
    }

    /// The persisted `sync::State` for a live peer, or a fresh one.
    pub fn live_sync_state(
        &self,
        doc_id: DocumentId,
        peer_key: &str,
    ) -> Result<automerge::sync::State, WeftError> {
        self.load_or_recover_sync_state(&doc_id, peer_key)
    }

    /// The next sync message for a live peer, if it lacks anything. Generating closes any open
    /// local transaction, so typing that has not been committed yet goes out with it. The
    /// caller flushes the document (see [`Self::store`]) before sending the message.
    pub fn live_generate(
        &mut self,
        doc_id: DocumentId,
        sync_state: &mut automerge::sync::State,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        self.log_unsaved_edits(doc_id)?;
        let doc = self
            .active_docs
            .get_mut(&doc_id)
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        Ok(doc.generate_sync_message(sync_state))
    }

    /// Puts local edits that are not on disk yet, and whatever they were made on, in the change
    /// log. Every message to a collaborator is generated after this.
    ///
    /// Automerge numbers each change per actor. Were an edit sent and then lost in a crash, the
    /// next one made here would take its number, and the two copies could not sync again. If
    /// the log cannot be written nothing is sent, and the next message tries again.
    fn log_unsaved_edits(&mut self, doc_id: DocumentId) -> Result<(), WeftError> {
        let Some(doc) = self.active_docs.get_mut(&doc_id) else {
            return Ok(());
        };
        if !doc.has_unsaved_local_changes() {
            return Ok(());
        }
        doc.flush_commit()?;
        if !doc.is_stored() {
            return save_doc(&*self.store, doc);
        }
        self.live_dirty.insert(doc_id);
        self.store
            .append_doc_changes(&doc_id, &doc.unsaved_changes())?;
        doc.mark_saved();
        Ok(())
    }

    /// Applies a live peer's sync message in memory and marks the document dirty if it changed.
    pub fn live_receive(
        &mut self,
        doc_id: DocumentId,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<LiveReceipt, WeftError> {
        let heads = |svc: &Self| {
            svc.active_docs
                .get(&doc_id)
                .map(|doc| doc.last_committed_heads().to_vec())
                .ok_or(WeftError::DocumentNotFound(doc_id))
        };
        let before = heads(self)?;
        self.receive_sync_message(doc_id, sync_state, msg_bytes)?;
        let after = heads(self)?;
        let heads_changed = !same_head_set(&before, &after);
        if heads_changed {
            self.live_dirty.insert(doc_id);
        }
        let in_sync = !after.is_empty()
            && sync_state
                .their_heads
                .as_deref()
                .is_some_and(|theirs| same_head_set(theirs, &after));
        Ok(LiveReceipt {
            heads_changed,
            in_sync,
        })
    }

    /// Finishes a join: once a staged document has content, writes it and sets the review
    /// frontier to what was received, as a converged first pull does (`FR-024`). Returns true
    /// when it did so; false when the document already had a frontier or is still empty.
    pub fn complete_live_join(&mut self, doc_id: DocumentId) -> Result<bool, WeftError> {
        let (profile, _) = self.require_local_profile()?;
        if self
            .store
            .load_last_seen(&doc_id, &profile.local_user_id)?
            .is_some()
        {
            return Ok(false);
        }
        let Some(doc) = self.active_docs.get_mut(&doc_id) else {
            return Ok(false);
        };
        let heads = doc.last_committed_heads().to_vec();
        if heads.is_empty() {
            return Ok(false);
        }
        save_doc(&*self.store, doc)?;
        self.store
            .save_last_seen(&doc_id, &profile.local_user_id, &heads)?;
        self.checkpoint_baselines.insert(doc_id, heads);
        self.synced_docs.insert(doc_id);
        self.live_dirty.remove(&doc_id);
        Ok(true)
    }

    /// Drops a staged join that never received anything, writing nothing.
    pub fn abandon_live_doc(&mut self, doc_id: DocumentId) {
        if self
            .active_docs
            .get(&doc_id)
            .is_some_and(|d| d.last_committed_heads().is_empty())
        {
            self.close(doc_id);
        }
    }

    /// Writes a live document and its peers' sync states if live sync changed it since the
    /// last write: `doc.automerge` first, then each `sync_state` (`ADR-0005` order). A document
    /// that is still an empty staged join is skipped.
    pub fn persist_live(
        &mut self,
        doc_id: DocumentId,
        peer_states: &[(String, Vec<u8>)],
    ) -> Result<bool, WeftError> {
        if !self.live_dirty.contains(&doc_id) {
            return Ok(false);
        }
        let Some(doc) = self
            .active_docs
            .get_mut(&doc_id)
            .filter(|d| !d.last_committed_heads().is_empty())
        else {
            return Ok(false);
        };
        save_doc(&*self.store, doc)?;
        for (peer_key, state) in peer_states {
            self.store.save_sync_state(&doc_id, peer_key, state)?;
        }
        self.live_dirty.remove(&doc_id);
        Ok(true)
    }

    /// Commits pending edits of a live document to memory and the change log: live sync sends
    /// them at once and `persist_live` writes the document on its timer, so typing does not
    /// rewrite all of it every tenth of a second. Returns true when something was committed.
    pub fn commit_live(&mut self, doc_id: DocumentId) -> Result<bool, WeftError> {
        let (_, actor) = self.require_local_profile()?;
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        if doc.pending_ops() == 0 {
            return Ok(false);
        }
        self.log_unsaved_edits(doc_id)?;
        Ok(true)
    }

    /// True when every hash in `heads` is already in the loaded document.
    pub fn live_has_heads(&self, doc_id: DocumentId, heads: &[ChangeHash]) -> bool {
        self.active_docs
            .get(&doc_id)
            .is_some_and(|d| d.has_heads(heads))
    }

    /// How many of this installation's changes are not ancestors of `since`, the heads last
    /// known to be shared with a peer (the "edits waiting to send" count).
    pub fn live_local_changes_since(&mut self, doc_id: DocumentId, since: &[ChangeHash]) -> usize {
        let Ok(Some((_, actor))) = self.optional_local_actor() else {
            return 0;
        };
        let Ok(actor) = self.copy_actor(doc_id, actor) else {
            return 0;
        };
        match self.active_docs.get_mut(&doc_id) {
            Some(doc) if doc.has_heads(since) => doc.count_changes_by_since(&actor, since),
            _ => 0,
        }
    }

    /// The committed heads of a loaded document, hex-encoded.
    pub fn live_heads(&self, doc_id: DocumentId) -> Option<Vec<String>> {
        self.active_docs.get(&doc_id).map(|d| {
            d.last_committed_heads()
                .iter()
                .map(ToString::to_string)
                .collect()
        })
    }

    /// See [`WeftDocument::body_cursor`].
    pub fn body_cursor(
        &self,
        doc_id: DocumentId,
        node_id: NodeId,
        plain_utf16: usize,
    ) -> Option<String> {
        self.active_docs
            .get(&doc_id)?
            .body_cursor(node_id, plain_utf16)
    }

    /// See [`WeftDocument::resolve_body_cursor`].
    pub fn resolve_body_cursor(
        &self,
        doc_id: DocumentId,
        node_id: NodeId,
        cursor: &str,
    ) -> Option<usize> {
        self.active_docs
            .get(&doc_id)?
            .resolve_body_cursor(node_id, cursor)
    }

    fn require_local_profile(&self) -> Result<(LocalProfile, ActorId), WeftError> {
        let profile = self
            .store
            .load_local_profile()?
            .ok_or(WeftError::MissingLocalProfile)?;
        let actor = parse_actor_id(&profile.actor_id_hex)?;
        Ok((profile, actor))
    }

    fn optional_local_actor(&self) -> Result<Option<(LocalProfile, ActorId)>, WeftError> {
        let Some(profile) = self.store.load_local_profile()? else {
            return Ok(None);
        };
        let actor = parse_actor_id(&profile.actor_id_hex)?;
        Ok(Some((profile, actor)))
    }

    /// The actor that signs edits made here to this copy of a document.
    ///
    /// Automerge numbers each change per actor, so an actor must never edit a copy that lacks
    /// something it has already sent. A copy that arrives by import, join or sync may be older
    /// than one this installation had and deleted, and nothing in it need show that. So every
    /// arriving copy gets a new actor (`ADR-0009` §6). A document created here uses the
    /// profile's, and so does any copy from before there was a choice.
    fn copy_actor(&self, doc_id: DocumentId, profile_actor: ActorId) -> Result<ActorId, WeftError> {
        if let Some(doc) = self.active_docs.get(&doc_id) {
            // The placeholder is on documents opened before there was a profile.
            if *doc.actor() != placeholder_actor() {
                return Ok(doc.actor().clone());
            }
        }
        let Some(hex) = self.store.load_doc_actor(&doc_id)? else {
            return Ok(profile_actor);
        };
        match ActorId::from_str(&hex) {
            Ok(actor) if actor.to_bytes().len() == placeholder_actor().to_bytes().len() => {
                Ok(actor)
            }
            // Damaged. A new one is always safe.
            _ => {
                let actor = ActorId::random();
                self.store.save_doc_actor(&doc_id, &actor.to_hex_string())?;
                Ok(actor)
            }
        }
    }

    /// [`Self::copy_actor`], or the placeholder while there is no profile and so no editing.
    fn actor_to_open(&self, doc_id: DocumentId) -> Result<ActorId, WeftError> {
        match self.optional_local_actor()? {
            Some((_, profile_actor)) => self.copy_actor(doc_id, profile_actor),
            None => Ok(placeholder_actor()),
        }
    }

    /// The actors whose edits in this copy are this user's own: the copy's, and the profile's,
    /// which signed any edits made before the document was deleted here and came back.
    fn own_actors(
        &self,
        doc_id: DocumentId,
        profile_actor: &ActorId,
    ) -> Result<[ActorId; 2], WeftError> {
        let own = self.copy_actor(doc_id, profile_actor.clone())?;
        Ok([profile_actor.clone(), own])
    }

    fn doc_exists_locally(&self, doc_id: &DocumentId) -> Result<bool, WeftError> {
        if self
            .active_docs
            .get(doc_id)
            .is_some_and(|d| !d.last_committed_heads().is_empty())
        {
            return Ok(true);
        }
        Ok(self.store.load_doc_bytes(doc_id)?.is_some())
    }

    fn ensure_active_doc_mut(
        &mut self,
        doc_id: DocumentId,
        profile_actor: ActorId,
    ) -> Result<&mut WeftDocument, WeftError> {
        let actor = self.copy_actor(doc_id, profile_actor)?;
        if self
            .active_docs
            .get(&doc_id)
            .is_some_and(|d| !d.last_committed_heads().is_empty())
        {
            let doc = self
                .active_docs
                .get_mut(&doc_id)
                .expect("checked non-empty active doc");
            if doc.pending_ops() == 0 {
                doc.set_actor(actor);
            }
            self.checkpoint_baselines
                .entry(doc_id)
                .or_insert_with(|| doc.last_committed_heads().to_vec());
            return Ok(doc);
        }

        let bytes = self
            .store
            .load_doc_bytes(&doc_id)?
            .ok_or(WeftError::DocumentNotFound(doc_id))?;
        let doc = WeftDocument::open_document(doc_id, &bytes, actor)?;
        self.checkpoint_baselines
            .entry(doc_id)
            .or_insert_with(|| doc.last_committed_heads().to_vec());
        self.active_docs.insert(doc_id, doc);
        Ok(self
            .active_docs
            .get_mut(&doc_id)
            .expect("inserted active doc"))
    }

    fn mutate_doc<R>(
        &mut self,
        doc_id: DocumentId,
        op: impl FnOnce(&mut WeftDocument) -> Result<R, WeftError>,
    ) -> Result<R, WeftError> {
        let (profile, actor) = self.require_local_profile()?;
        let doc = self.ensure_active_doc_mut(doc_id, actor)?;
        let out = op(doc)?;
        doc.ensure_actor_upserted(&profile.display_name, current_epoch_ms())?;
        Ok(out)
    }

    fn load_or_recover_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<automerge::sync::State, WeftError> {
        match self.store.load_sync_state(doc_id, peer_key)? {
            Some(bytes) => match automerge::sync::State::decode(&bytes) {
                Ok(state) => Ok(state),
                Err(err) => {
                    let prefix: String = encode_peer_key_hex(peer_key).chars().take(12).collect();
                    eprintln!(
                        "[weft-core] discarding corrupt sync_state doc_id={doc_id} peer_key_prefix={prefix}: {err}"
                    );
                    Ok(automerge::sync::State::new())
                }
            },
            None => Ok(automerge::sync::State::new()),
        }
    }
}

/// Writes a document to disk, and notes that it is there. The first time, its actor goes before
/// it: a copy without one would be edited as the profile's actor.
fn save_doc<S: LocalStore>(store: &S, doc: &mut WeftDocument) -> Result<(), WeftError> {
    if !doc.is_stored() {
        store.save_doc_actor(&doc.doc_id(), &doc.actor_id_hex())?;
    }
    let bytes = doc.save();
    store.save_doc_bytes(&doc.doc_id(), &bytes)?;
    doc.mark_saved();
    Ok(())
}

/// The part of a stored review frontier that is in the document. After a power loss the frontier
/// can be ahead of the document, and a document that cannot be compared with it would not open.
/// With less of it, more counts as not reviewed yet, never less.
fn known_heads(doc: &WeftDocument, stored: Option<Vec<ChangeHash>>) -> Option<Vec<ChangeHash>> {
    let mut heads = stored?;
    heads.retain(|head| doc.has_heads(std::slice::from_ref(head)));
    (!heads.is_empty()).then_some(heads)
}

fn parse_actor_id(hex: &str) -> Result<ActorId, WeftError> {
    ActorId::from_str(hex).map_err(|e| WeftError::PersistenceError {
        operation: "load_local_profile".to_string(),
        detail: format!("invalid actor_id_hex: {e}"),
    })
}

fn placeholder_actor() -> ActorId {
    ActorId::from([0u8; 16])
}

fn same_head_set(a: &[ChangeHash], b: &[ChangeHash]) -> bool {
    let sa: BTreeSet<ChangeHash> = a.iter().copied().collect();
    let sb: BTreeSet<ChangeHash> = b.iter().copied().collect();
    sa == sb
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_store::InMemoryStore;

    fn service(name: &str) -> WeftService<InMemoryStore> {
        let mut svc = WeftService::new(InMemoryStore::new()).expect("service");
        svc.set_local_profile(name.into()).expect("profile");
        svc
    }

    fn sync(
        a: &mut WeftService<InMemoryStore>,
        b: &mut WeftService<InMemoryStore>,
        doc_id: DocumentId,
    ) -> Result<(), WeftError> {
        let mut a_state = automerge::sync::State::new();
        let mut b_state = automerge::sync::State::new();
        for _ in 0..16 {
            if let Some(msg) = a.live_generate(doc_id, &mut a_state)? {
                b.live_receive(doc_id, &mut b_state, &msg)?;
            }
            if let Some(msg) = b.live_generate(doc_id, &mut b_state)? {
                a.live_receive(doc_id, &mut a_state, &msg)?;
            }
        }
        Ok(())
    }

    /// The list is read after every change, so a document that did not change must cost next to
    /// nothing.
    #[test]
    fn listing_again_does_not_read_the_documents_again() {
        let mut avery = service("Avery");
        let doc_id = avery.create_document("Plan").expect("create");
        avery
            .add_node(doc_id, None, "Venue".into(), String::new(), None)
            .expect("node");
        avery.flush_document(doc_id).expect("save");
        avery.close(doc_id);

        let first = avery.list_documents().expect("list");
        assert_eq!(first[0].title, "Plan");
        // It can no longer be read, so the same answer can only be a remembered one.
        avery
            .store
            .save_doc_bytes(&doc_id, b"damaged")
            .expect("damage");
        assert_eq!(avery.list_documents().expect("list"), first);
    }

    /// Whatever happens to the documents, the list shows what it would if it remembered nothing.
    #[test]
    fn the_list_is_never_out_of_date() {
        let mut avery = service("Avery");
        let mut noor = service("Noor");
        let mut docs = Vec::new();
        for title in ["Plan", "Budget"] {
            let doc_id = avery.create_document(title).expect("create");
            noor.prepare_live_doc(doc_id).expect("prepare");
            sync(&mut avery, &mut noor, doc_id).expect("join");
            noor.complete_live_join(doc_id).expect("join");
            docs.push(doc_id);
        }

        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut pick = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut unreviewed = 0;
        for step in 0..120 {
            let doc_id = docs[pick(2) as usize];
            let who = if pick(3) == 0 { &mut noor } else { &mut avery };
            match pick(10) {
                0 | 1 => {
                    let tree = who.open_document(doc_id).expect("open");
                    let nodes: Vec<NodeId> = tree.nodes.keys().copied().collect();
                    if nodes.len() < 6 {
                        who.add_node(doc_id, None, format!("Node {step}"), String::new(), None)
                            .expect("node");
                    } else {
                        let node = nodes[pick(nodes.len() as u64) as usize];
                        who.edit_node_body(doc_id, node, &format!("Body {step}"))
                            .expect("edit");
                    }
                }
                2 => {
                    who.rename_document(doc_id, &format!("Title {step}"))
                        .expect("rename");
                }
                3 | 4 => {
                    who.commit_live(doc_id).expect("commit");
                }
                5 => {
                    who.flush_document(doc_id).expect("save");
                }
                6 => {
                    let digest = who.compute_digest(doc_id, None).expect("digest");
                    if pick(2) == 0 {
                        let heads: Vec<ChangeHash> = digest
                            .target_heads
                            .iter()
                            .map(|head| head.parse().expect("hash"))
                            .collect();
                        who.mark_reviewed(doc_id, &heads).expect("reviewed");
                    }
                }
                7 => {
                    who.flush_document(doc_id).expect("save");
                    who.drop_from_memory(doc_id);
                }
                _ => {
                    for svc in [&mut avery, &mut noor] {
                        svc.open_document(doc_id).expect("open");
                        svc.commit_live(doc_id).expect("commit");
                    }
                    sync(&mut avery, &mut noor, doc_id).expect("sync");
                }
            }
            for svc in [&mut avery, &mut noor] {
                let remembered = svc.list_documents().expect("list");
                let kept = std::mem::take(&mut svc.listed);
                assert_eq!(remembered, svc.list_documents().expect("list"), "{step}");
                svc.listed = kept;
                unreviewed += remembered
                    .iter()
                    .filter(|d| matches!(d.review_state, ReviewState::Unreviewed { .. }))
                    .count();
            }
        }
        assert!(unreviewed > 20, "{unreviewed}");
    }

    /// After a panic, a document that cannot be rebuilt from memory is read from disk again. What
    /// was sent before that must still be there, or the next edit would reuse its number.
    #[test]
    fn a_document_reloaded_after_a_panic_still_syncs() {
        let (mut avery, mut noor) = (service("Avery"), service("Noor"));
        let doc_id = avery.create_document("Plan").expect("create");
        noor.prepare_live_doc(doc_id).expect("prepare");
        sync(&mut avery, &mut noor, doc_id).expect("join");
        noor.complete_live_join(doc_id).expect("join");

        let first = avery
            .add_node(doc_id, None, "Catering".into(), String::new(), None)
            .expect("node");
        avery.commit_live(doc_id).expect("commit");
        sync(&mut avery, &mut noor, doc_id).expect("sent");

        // What `recover_after_panic` does when a document does not survive the check.
        avery.drop_from_memory(doc_id);
        let second = avery
            .add_node(doc_id, None, "Venue".into(), String::new(), None)
            .expect("node");
        avery.commit_live(doc_id).expect("commit");
        sync(&mut avery, &mut noor, doc_id).expect("the two copies still sync");
        for svc in [&avery, &noor] {
            let tree = svc.project_tree(doc_id, None).expect("tree");
            assert!(tree.nodes.contains_key(&first) && tree.nodes.contains_key(&second));
        }

        // Noor's copy arrived by a join, so it has an actor of its own, and keeps it.
        let actor = |svc: &WeftService<InMemoryStore>| svc.active_docs[&doc_id].actor().clone();
        let noors = actor(&noor);
        noor.drop_from_memory(doc_id);
        noor.open_document(doc_id).expect("open");
        assert_eq!(actor(&noor), noors);
        assert_ne!(noors, noor.require_local_profile().expect("profile").1);
    }
}
