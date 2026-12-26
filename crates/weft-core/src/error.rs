use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::types::{DocumentId, NodeId};

/// Typed error model across `weft-core`, `LocalStore`, and `SyncTransport` (`FR-013`, `FR-014`, `NFR-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum WeftError {
    /// Requested document could not be found in memory or local storage.
    #[error("document not found: {0}")]
    DocumentNotFound(DocumentId),

    /// Import or creation targeted a `DocumentId` that already exists locally.
    #[error("document already exists: {0}")]
    DocumentAlreadyExists(DocumentId),

    /// Target node does not exist in the document.
    #[error("node not found: {0}")]
    NodeNotFound(NodeId),

    /// Mutation targeted a node that has already been tombstoned.
    #[error("node is tombstoned: {0}")]
    NodeTombstoned(NodeId),

    /// Referenced parent node does not exist or is invalid for this operation.
    #[error("invalid parent node: {0}")]
    InvalidParent(NodeId),

    /// Local move rejected because target parent is the node itself or a descendant (`FR-009`).
    #[error("invalid move: moving {node_id} under {target_parent} would create a cycle")]
    InvalidMoveCycle {
        /// Node being moved.
        node_id: NodeId,
        /// Disallowed target parent (self or descendant).
        target_parent: NodeId,
    },

    /// Precondition or input validation failure on a document operation.
    #[error("invalid operation: {0}")]
    InvalidOperation(String),

    /// Provided `ChangeHash` frontier is malformed or absent from the document DAG.
    #[error("invalid heads: {detail}")]
    InvalidHeads {
        /// Diagnostic reason why the heads frontier is invalid.
        detail: String,
    },

    /// Rationale checkpoint note was empty or whitespace-only.
    #[error("rationale note cannot be empty")]
    EmptyRationaleNote,

    /// Operation required an initialized local identity profile (`FR-015`).
    #[error("local profile is not configured")]
    MissingLocalProfile,

    /// Automerge CRDT encode, decode, or operation failure.
    #[error("CRDT error: {0}")]
    CrdtError(String),

    /// Atomic local persistence read or write failure (`FR-014`, `NFR-004`).
    #[error("persistence error during {operation}: {detail}")]
    PersistenceError {
        /// Name of the persistence operation that failed.
        operation: String,
        /// Safe diagnostic detail.
        detail: String,
    },

    /// Another running Weft has this workspace open.
    #[error("the workspace is open in another Weft")]
    WorkspaceInUse,

    /// A newer Weft changed how the workspace is kept, and this one would damage it.
    #[error("a newer Weft keeps these documents in a way this one does not know")]
    WorkspaceTooNew,

    /// Portable `.weft` archive JSON or payload validation error (`FR-031`).
    #[error("archive decode error: {0}")]
    ArchiveDecodeError(String),

    /// Portable `.weft` archive schema version is not supported (`FR-031`).
    #[error("unsupported archive version {found} (supported: {supported})")]
    UnsupportedArchiveVersion {
        /// Schema version found in the archive.
        found: u32,
        /// Supported schema version.
        supported: u32,
    },

    /// LAN peer could not be reached or timed out during connect (`FR-013`).
    #[error("peer unreachable at {endpoint}: {detail}")]
    PeerUnreachable {
        /// Peer endpoint address string.
        endpoint: String,
        /// Connection failure detail.
        detail: String,
    },

    /// LAN sync transport disconnected mid-transfer (`FR-020`).
    #[error(
        "transport interrupted with {endpoint} (partial_state_saved={partial_state_saved}): {detail}"
    )]
    TransportInterrupted {
        /// Peer endpoint address string.
        endpoint: String,
        /// Whether partial received sync state was persisted before failure.
        partial_state_saved: bool,
        /// Failure detail.
        detail: String,
    },

    /// Wire framing or protocol state machine error during LAN sync.
    #[error("protocol error: {0}")]
    ProtocolError(String),
}
