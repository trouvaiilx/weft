//! UI-independent domain model, Automerge CRDT wrapper, deterministic tree projection,
//! semantic diffing, and storage/transport port traits for Weft.

pub mod error;
pub mod memory_store;
pub mod traits;
pub mod types;

pub use error::WeftError;
pub use memory_store::InMemoryStore;
pub use traits::{
    BoxFuture, DefaultRngJitter, JitterSource, LocalStore, SyncRoundHandler, SyncTransport,
};
pub use types::{
    CheckpointId, CheckpointRecord, ContributorInfo, DiffDigest, DiffEntry, DocumentId,
    DocumentSummary, LocalProfile, LocalUserId, NodeId, PeerAddress, ProjectedNode, ProjectedTree,
    ProjectionAnomaly, RationaleStatus, ReviewState, SemanticFacet, SharedDocSummary,
    SyncSessionOutcome, TombstoneRecord,
};
