//! UI-independent domain model, Automerge CRDT wrapper, deterministic tree projection,
//! semantic diffing, and storage/transport port traits for Weft.

pub mod attribution;
pub mod diff;
pub mod document;
pub mod error;
pub mod memory_store;
pub mod order_key;
pub mod projection;
pub mod traits;
pub mod types;

pub use document::WeftDocument;
pub use error::WeftError;
pub use memory_store::InMemoryStore;
pub use order_key::{fractional_between, is_valid_order_key};
pub use traits::{
    BoxFuture, DefaultRngJitter, JitterSource, LocalStore, SyncRoundHandler, SyncTransport,
};
pub use types::{
    CheckpointId, CheckpointRecord, ContributorInfo, DiffDigest, DiffEntry, DocumentId,
    DocumentSummary, LocalProfile, LocalUserId, NodeId, PeerAddress, ProjectedNode, ProjectedTree,
    ProjectionAnomaly, RationaleStatus, ReviewState, SemanticFacet, SharedDocSummary,
    SyncSessionOutcome, TombstoneRecord,
};
