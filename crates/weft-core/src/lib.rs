//! UI-independent domain model, Automerge CRDT wrapper, deterministic tree projection,
//! semantic diffing, and storage/transport port traits for Weft.

pub mod archive;
pub mod attribution;
pub mod body_merge;
mod change_log;
mod clash;
pub mod diff;
pub mod document;
pub mod error;
pub mod fs_store;
pub mod memory_store;
pub mod order_key;
pub mod projection;
pub mod rich_text;
pub mod service;
pub mod sync_session;
pub mod traits;
pub mod types;
mod words;
mod workspace_lock;

pub use archive::{WeftArchiveV1, WEFT_ARCHIVE_FORMAT, WEFT_ARCHIVE_SCHEMA_VERSION};
pub use body_merge::merge_body_blocks;
pub use document::WeftDocument;
pub use error::WeftError;
pub use fs_store::{encode_peer_key_hex, FsLocalStore};
pub use memory_store::InMemoryStore;
pub use order_key::{fractional_between, is_valid_order_key};
pub use service::{LiveReceipt, WeftService};
pub use sync_session::ServiceSyncSession;
pub use traits::{
    BoxFuture, DefaultRngJitter, JitterSource, LocalStore, SyncRoundHandler, SyncTransport,
};
pub use types::{
    BlockFormat, BlockFormatChange, BlockType, BodyBlock, CellStart, ChangeKind, ChangedRange,
    CheckpointId, CheckpointRecord, ClashChoice, ClashKind, ClashVersion, ContributorInfo,
    DiffDigest, DiffEntry, DocumentId, DocumentRenameEntry, DocumentSummary, ExcerptCut,
    FormatChange, InlineMarks, InlineSpan, LocalProfile, LocalUserId, NodeId, ParentKind,
    PeerAddress, ProjectedNode, ProjectedTree, ProjectionAnomaly, RationaleStatus, ReviewState,
    SemanticFacet, SharedDocSummary, SyncSessionOutcome, TextClash, TombstoneRecord,
};
pub use workspace_lock::WorkspaceLock;
