use std::future::Future;
use std::pin::Pin;

use automerge::ChangeHash;
use uuid::Uuid;

use crate::error::WeftError;
use crate::types::{
    DocumentId, LocalProfile, LocalUserId, PeerAddress, SharedDocSummary, SyncSessionOutcome,
};

/// Heap-allocated boxed future using only `std` so `SyncTransport` stays
/// object-safe without pulling Tokio or async runtime crates into `weft-core`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Source of 16-bit jitter values for fractional `order_key` generation (`ADR-0002`).
pub trait JitterSource {
    /// Returns the next 16-bit unsigned jitter value.
    fn next_u16(&mut self) -> u16;
}

/// Default jitter source backed by `Uuid::new_v4()` entropy so `weft-core`
/// requires no external `rand` dependency.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultRngJitter;

impl JitterSource for DefaultRngJitter {
    fn next_u16(&mut self) -> u16 {
        let bytes = Uuid::new_v4().into_bytes();
        u16::from_le_bytes([bytes[0], bytes[1]])
    }
}

/// External local persistence boundary (`ACT-3`) isolating Automerge documents,
/// per-peer `sync::State`, local user identity, and private `last_seen_heads` (`FR-012`, `FR-014`).
/// Implementations must flush/commit writes atomically so failed writes never tear prior state (`NFR-004`).
pub trait LocalStore: Send + Sync {
    /// Atomically persists raw Automerge document bytes for `doc_id`.
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError>;

    /// Adds encoded Automerge changes to a stored document without rewriting it (`ADR-0011` §9).
    /// They survive the app crashing once this returns, and a power loss once
    /// [`Self::flush_doc_changes`] has. The next [`Self::save_doc_bytes`] replaces them, so the
    /// document it writes must hold them.
    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError>;

    /// Waits until everything written for `doc_id` survives a power loss. Slow (a disk flush)
    /// when there is something new, so callers do not hold the service lock over it.
    fn flush_doc_changes(&self, doc_id: &DocumentId) -> Result<(), WeftError>;

    /// Loads raw Automerge document bytes for `doc_id`, followed by any changes appended since
    /// they were saved, returning `None` if absent.
    fn load_doc_bytes(&self, doc_id: &DocumentId) -> Result<Option<Vec<u8>>, WeftError>;

    /// Persists the Automerge actor id that signs this installation's edits to its copy of
    /// `doc_id` (`ADR-0009` §6). Written before the document itself, and deleted with it.
    fn save_doc_actor(&self, doc_id: &DocumentId, actor_id_hex: &str) -> Result<(), WeftError>;

    /// Loads that actor id, returning `None` for a copy from before each had its own.
    fn load_doc_actor(&self, doc_id: &DocumentId) -> Result<Option<String>, WeftError>;

    /// Atomically persists external review frontier `last_seen_heads` strictly outside the CRDT.
    fn save_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
        heads: &[ChangeHash],
    ) -> Result<(), WeftError>;

    /// Loads external `last_seen_heads` for `(doc_id, user_id)`, returning `None` if uninitialized.
    fn load_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
    ) -> Result<Option<Vec<ChangeHash>>, WeftError>;

    /// Atomically persists encoded `automerge::sync::State` bytes keyed by `(doc_id, peer_key)`.
    fn save_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
        encoded_state: &[u8],
    ) -> Result<(), WeftError>;

    /// Loads encoded `automerge::sync::State` bytes for `(doc_id, peer_key)`.
    fn load_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<Option<Vec<u8>>, WeftError>;

    /// Atomically persists the installation's local profile (`LocalUserId`, `ActorId`, `display_name`).
    fn save_local_profile(&self, profile: &LocalProfile) -> Result<(), WeftError>;

    /// Loads the installation's local profile if configured (`FR-015`).
    fn load_local_profile(&self) -> Result<Option<LocalProfile>, WeftError>;

    /// Lists all `DocumentId` values present in local storage (`FR-002`, `FR-004`).
    fn list_document_ids(&self) -> Result<Vec<DocumentId>, WeftError>;

    /// Removes everything stored for `doc_id` on this computer: document bytes, every local
    /// user's `last_seen_heads` and every per-peer `sync::State` (`FR-034`, `ADR-0009`).
    ///
    /// Removal must be all-or-nothing from a reader's view: after an interruption at any
    /// point, `load_doc_bytes` and `list_document_ids` see either the whole document or none
    /// of it. Removing a document that is not stored succeeds.
    fn delete_document(&self, doc_id: &DocumentId) -> Result<(), WeftError>;
}

/// Callback port passed into `SyncTransport::exchange_sync_messages` (and used by
/// `LanSyncServer` inbound sessions) so transport adapters drive Automerge `sync::State`
/// rounds without holding `Mutex<WeftService<S>>` locks across network `.await`s (`FR-013`, `FR-019`).
pub trait SyncRoundHandler: Send {
    /// Acquires the service lock transiently to produce the next encoded Automerge
    /// `sync::Message`, releasing the lock before returning `None` or frame bytes.
    fn generate_next_message(&mut self) -> Result<Option<Vec<u8>>, WeftError>;

    /// Acquires the service lock transiently to apply an incoming encoded Automerge
    /// `sync::Message` and persist incremental `doc_bytes` + `sync::State` atomically (`FR-020`).
    fn receive_message(&mut self, msg_bytes: &[u8]) -> Result<(), WeftError>;

    /// Returns true when the local session is locally quiescent (`generate_next_message`
    /// returned `None` with no intervening `receive_message`). Transport drivers combine this
    /// with peer `SyncTurnIdle` / `SyncEnd` framing to confirm mutual convergence.
    fn is_converged(&self) -> bool;

    /// Persists final `sync::State` (initializing `last_seen_heads` on converged initial pulls, or
    /// evicting staged pre-payload `empty_for_sync` entries on failed initial pulls) and returns
    /// the document's final hex-encoded `heads` (`Vec<String>`) so `LanSyncClient` can populate
    /// `SyncSessionOutcome::new_heads`.
    fn finalize(&mut self, converged: bool) -> Result<Vec<String>, WeftError>;
}

/// Transport-agnostic LAN synchronization port (`ACT-4`, `FR-018`..`FR-020`).
pub trait SyncTransport: Send + Sync {
    /// Queries a connected or target peer for documents explicitly marked shared in its session.
    fn list_shared_docs<'a>(
        &'a self,
        peer: &'a PeerAddress,
    ) -> BoxFuture<'a, Result<Vec<SharedDocSummary>, WeftError>>;

    /// Runs a bidirectional multi-round Automerge `sync::State` exchange for `doc_id` with `peer`,
    /// returning convergence status or `TransportInterrupted` if disconnected mid-transfer.
    /// Implementations must never require caller locks to be held across socket I/O.
    fn exchange_sync_messages<'a>(
        &'a self,
        peer: &'a PeerAddress,
        doc_id: &'a DocumentId,
        handler: &'a mut dyn SyncRoundHandler,
    ) -> BoxFuture<'a, Result<SyncSessionOutcome, WeftError>>;
}
