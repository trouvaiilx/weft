---
title: Component Design
status: Proposed
created: 2026-12-09
updated: 2026-12-27
tags:
  - weft
  - stage-3
  - architecture
  - component-design
  - rust
related:
  - "[[00-Home]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Source-Register]]"
  - "[[Literature-Review]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Architecture-Overview]]"
  - "[[System-Context]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
---

# Component Design

> **Status:** `Proposed` (Defines canonical Cargo workspace crate boundaries, core domain types, traits, typed `WeftError` enum, and Tauri IPC command signatures grounded in verified `automerge 0.12.0`, `tauri 2.13.0`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, `proptest 1.12.0`, and `criterion 0.8.2` capabilities in [[Source-Register]] `SRC-17`–`SRC-23`.)

This specification fixes the public Rust interfaces shared across Weft's crates and desktop shell. Exact internal algorithms and storage/protocol formats are resolved in Stage 3b Architecture Decision Records (`ADR-0002`–`ADR-0008`) and detailed in Stage 3d subsystem specifications ([[Data-Model]], [[Synchronization-Design]], [[Review-and-Semantic-Diff-Design]], [[Identity-and-Attribution]], [[Persistence-and-Transport]]).

---

## 1. Workspace Structure & Crate Dependency Boundaries

Weft organizes its Rust codebase as a Cargo workspace alongside a Vite/TypeScript desktop frontend ([[2026-12-09-weft-design]] §5.8):

```text
weft/
├── Cargo.toml                     # Workspace root (crates/weft-core, crates/weft-sync, crates/weft-eval, apps/desktop/src-tauri)
├── crates/
│   ├── weft-core/                 # UI-independent domain model, Automerge 0.12.0 wrapper, projection, semantic diff, traits
│   ├── weft-sync/                 # Direct LAN WebSocket/TCP SyncTransport + optional mDNS peer discovery; live rooms over iroh (Stage 6f)
│   └── weft-eval/                 # Headless proptest, criterion, and diff-accuracy runners (zero Tauri)
└── apps/
    └── desktop/
        ├── package.json           # React + TypeScript + Vite frontend dependencies
        ├── src/                   # React UI components, state hooks, StudyMode (Review | SilentMerge) toggle
        └── src-tauri/             # Thin Tauri v2 backend shell, FsLocalStore adapter, IPC command handlers
```

```mermaid
flowchart LR
  FE["apps/desktop/src (React + TypeScript + Vite)"] -->|"Tauri IPC invoke"| TAURI["apps/desktop/src-tauri (Thin Tauri Shell)"]
  TAURI --> CORE["crates/weft-core (Domain, CRDT, Projection, Diff, Traits)"]
  TAURI --> SYNC["crates/weft-sync (LAN SyncTransport + Optional mDNS + LiveNode over iroh)"]
  SYNC -->|"Implements SyncTransport"| CORE
  EVAL["crates/weft-eval (proptest, criterion, Diff F1)"] -->|"Headless test and bench"| CORE
  EVAL -.->|"Optional transport fault tests"| SYNC
  CORE --> AM["automerge 0.12.0"]
```

*Figure 1: Crate dependency graph enforcing `NFR-008`—arrows point strictly inward toward `weft-core` and `automerge 0.12.0`, with zero desktop, webview, WebSocket, or mDNS crate dependencies permitted inside `crates/weft-core`.*

---

## 2. Crate `weft-core` — UI-Independent Domain & CRDT Core

**Boundary Guarantee (`NFR-008`, `AC-040`):** `crates/weft-core/Cargo.toml` depends exclusively on `automerge` (`0.12.0`), `serde`, `uuid`, `thiserror` (or manual `Display`/`Error`), and `std`. Zero Tauri runtime types, zero webview/DOM types, zero Tokio runtime requirements, and zero WebSocket or mDNS transport crate types appear anywhere in `weft-core` module signatures. Async trait boundaries use standard library `Pin<Box<dyn std::future::Future<...> + Send + 'a>>`.

### 2.1 Core Identifiers, Profile & Review Types

```rust
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use automerge::{ActorId, ChangeHash};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Heap-allocated boxed future using only `std` so `SyncTransport` stays
/// object-safe without pulling Tokio or async runtime crates into `weft-core`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Stable unique identifier for a collaborative hierarchical document (`FR-004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DocumentId(pub Uuid);

/// Stable immutable identifier for a hierarchical node across renames, edits, moves,
/// and tombstoning (`FR-005`..`FR-010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub Uuid);

/// Persistent installation-scoped local user identifier (`ADR-0006`, `FR-024`),
/// scoping private `last_seen_heads` checkpoints outside shared CRDT state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LocalUserId(pub Uuid);

/// Unique identifier for an optional author rationale checkpoint (`FR-026`, `ADR-0004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CheckpointId(pub Uuid);

/// Persisted author rationale checkpoint metadata stored under root `checkpoints` (`FR-026`, `ADR-0004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointRecord {
    pub id: CheckpointId,
    pub author_actor: String,
    pub start_heads: Vec<ChangeHash>,
    pub end_heads: Vec<ChangeHash>,
    pub note: String,
    pub created_at_ms: i64,
}

/// Local installation identity pairing `LocalUserId` with a self-asserted `display_name`
/// and Automerge `ActorId` hex encoding (`FR-015`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalProfile {
    pub local_user_id: LocalUserId,
    pub actor_id_hex: String,
    pub display_name: String,
    pub updated_at_ms: i64,
}

/// Lifecycle state of a document's personal catch-up review pointer (`FR-024`, `FR-030`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewState {
    /// Local CRDT matches the last reviewed snapshot (`last_seen_heads == current_heads`)
    /// or all intervening commits are strictly solo local edits (`FR-025`).
    Reviewed,
    /// Remote-authored changes or multi-author collisions exist between
    /// `last_seen_heads` and `current_heads` (`FR-024`, `FR-025`).
    Unreviewed { unreviewed_change_count: usize },
    /// Initial document state or newly joined snapshot before edits arrive (`FR-024`).
    Synced,
}

/// Summary metadata for workspace document listing (`FR-002`, `FR-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentSummary {
    pub doc_id: DocumentId,
    pub title: String,
    pub current_heads: Vec<String>,
    pub last_seen_heads: Option<Vec<String>>,
    pub review_state: ReviewState,
    pub shared_for_session: bool,
}
```

### 2.2 Deterministic Tree Projection & Semantic Diff Types

```rust
/// A single live node inside a deterministic tree projection (`FR-003`, `NFR-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedNode {
    pub id: NodeId,
    /// Projected parent in the cycle-free, child-rescued tree (`None` means root).
    pub parent_id: Option<NodeId>,
    /// Raw CRDT `parent_id` prior to cycle breaking or deleted-parent rescue.
    pub raw_parent_id: Option<NodeId>,
    pub order_key: String,
    pub title: String,
    /// Plain text; for a rich body, its block texts joined with `\n` (Stage 6e).
    pub body: String,
    /// The body's blocks when it is rich; `None` for a plain body (Stage 6e, `FR-035`).
    #[serde(default)]
    pub body_blocks: Option<Vec<BodyBlock>>,
    /// Deterministically sorted child `NodeId`s (`(order_key, NodeId)`).
    pub children: Vec<NodeId>,
    /// True if projected upward because a CRDT ancestor was tombstoned (`FR-023`).
    pub rescued: bool,
    /// True if a concurrent move cycle forced deterministic edge breaking (`FR-022`).
    pub cycle_broken: bool,
}

/// One block of a rich section body (Stage 6e, `ADR-0010` §2). Serialized as
/// `{ "type": "heading", "level": 2, "parents": [...], "spans": [{ "text", "marks" }] }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyBlock {
    #[serde(rename = "type")]
    pub block_type: BlockType, // paragraph | heading | unordered-list-item | ordered-list-item
    pub level: Option<u8>,     // 1..=3 for a heading, None otherwise
    pub parents: Vec<ParentKind>, // unordered-list-item | ordered-list-item | blockquote | table-cell | table-header, outermost first, <= 6
    pub starts: Option<CellStart>, // table | row | cell, on the first block of a table cell
    pub spans: Vec<InlineSpan>,   // { text, marks: InlineMarks { bold, italic, strike, code, link } }
}

/// Preserved metadata for a tombstoned (`deleted = true`) node (`FR-008`, `FR-029`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TombstoneRecord {
    pub id: NodeId,
    pub last_parent_id: Option<NodeId>,
    pub title: String,
    pub body: String,
}

/// Explicit structural anomaly surfaced when concurrent moves or deletes collide (`FR-022`, `FR-023`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionAnomaly {
    CycleBroken {
        node_id: NodeId,
        broken_parent_id: NodeId,
        reassigned_parent_id: Option<NodeId>,
    },
    ChildRescued {
        child_id: NodeId,
        deleted_parent_id: NodeId,
        rescued_parent_id: Option<NodeId>,
    },
}

/// Canonical, cycle-free tree materialized from an Automerge snapshot (`FR-003`, `NFR-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedTree {
    /// Hex-encoded Automerge heads (`last_committed_heads` when `at_heads == None`, or requested `at_heads`).
    pub heads: Vec<String>,
    /// True when projecting live state (`at_heads == None`) with uncommitted debounced operations (`pending_ops() > 0`).
    pub has_uncommitted_ops: bool,
    pub roots: Vec<NodeId>,
    pub nodes: BTreeMap<NodeId, ProjectedNode>,
    pub tombstones: BTreeMap<NodeId, TombstoneRecord>,
    pub anomalies: Vec<ProjectionAnomaly>,
}

/// Semantic operation facet detected between `last_seen_heads` and `target_heads` (`FR-027`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SemanticFacet {
    Add,
    Delete,
    Rename { old_title: String, new_title: String },
    /// `formatting_changed`: text present before and after is formatted differently (Stage 6e, `FR-036`; `#[serde(default)]`).
    /// The fields after it were added on 2026-12-22 (`FR-036`, `FR-048`), all `#[serde(default)]`.
    Edit {
        before_excerpt: String,
        after_excerpt: String,
        formatting_changed: bool,
        /// Which ends of each excerpt leave text out; a `...` alone could be the author's.
        before_cut: ExcerptCut,
        after_cut: ExcerptCut,
        /// Each formatting change, in the order of the text.
        format_changes: Vec<FormatChange>,
        /// Where the body differs, in UTF-16 units of the plain body at `target_heads`.
        changed_ranges: Vec<ChangedRange>,
        /// Length of that body, so ranges are not shown in one that has moved on.
        body_length: u32,
    },
    Move {
        old_path: Vec<String>,
        new_path: Vec<String>,
        old_parent: Option<NodeId>,
        new_parent: Option<NodeId>,
    },
    Rescued {
        deleted_parent_id: NodeId,
        rescued_parent_id: Option<NodeId>,
    },
    CycleResolved {
        broken_parent_id: NodeId,
        reassigned_parent_id: Option<NodeId>,
    },
}

/// Which ends of an excerpt leave text out.
pub struct ExcerptCut { pub start: bool, pub end: bool }

/// One formatting change to text present before and after the window (`FR-036`).
pub struct FormatChange {
    pub text: String,
    pub cut: bool,
    pub added: InlineMarks,
    pub removed: InlineMarks,
    pub block: Option<BlockFormatChange>, // { from: BlockFormat, to: BlockFormat }
}

/// Part of a body that changed (`FR-048`): new text, reformatted text, or an empty range where text was removed.
pub struct ChangedRange { pub start: u32, pub end: u32, pub kind: ChangeKind }
pub enum ChangeKind { Text, Format, Removed }

/// Honest contributor attribution derived from Automerge history and `actors` (`FR-028`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributorInfo {
    pub actor_id_hex: String,
    pub short_id: String,
    /// Resolved `display_name` (disambiguated on collision) or `"Unknown actor (<short-id>)"`.
    pub display_label: String,
    pub is_unknown_actor: bool,
    pub latest_timestamp_ms: Option<i64>,
}

/// Explicit rationale note state—never fabricated when absent (`FR-026`, `FR-028`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RationaleStatus {
    Provided {
        checkpoint_id: CheckpointId,
        note: String,
        author: ContributorInfo,
        created_at_ms: i64,
    },
    /// Rendered to users explicitly as `"No rationale note provided"`.
    NotProvided,
}

/// Attributed semantic diff entry for a single affected node (`FR-027`..`FR-029`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub node_id: NodeId,
    pub display_title: String,
    pub is_tombstoned: bool,
    pub current_path: Vec<String>,
    pub facets: Vec<SemanticFacet>,
    pub contributors: Vec<ContributorInfo>,
    /// True when multiple operations or multiple authors touch this node (`FR-028`).
    pub is_compound_or_conflict: bool,
    pub rationales: Vec<RationaleStatus>,
    /// Words several people changed at once that nobody has settled (`FR-053`); see
    /// [[Review-and-Semantic-Diff-Design]] §2.7 for `TextClash`.
    pub clashes: Vec<TextClash>,
}

/// Which version of a clash to keep (`FR-054`).
pub enum ClashChoice { Version(usize), Both }

/// Snapshot-locked attributed review digest between `last_seen_heads` and `target_heads` (`FR-027`..`FR-030`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffDigest {
    pub doc_id: DocumentId,
    pub from_heads: Vec<String>,
    /// Exact snapshot frozen for this digest; passed back into `mark_reviewed` (`FR-030`).
    pub target_heads: Vec<String>,
    pub solo_local_nodes_excluded: usize,
    pub entries: Vec<DiffEntry>,
    /// Document title change requiring review (Stage 6d, `FR-033`); `#[serde(default)]`.
    pub document_rename: Option<DocumentRenameEntry>,
}

impl DiffDigest {
    /// `entries.len()` plus one for a document rename; drives `ReviewState::Unreviewed` counts.
    pub fn review_item_count(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}

/// Document-level rename reported beside section entries (`FR-033`, `ADR-0009` §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentRenameEntry {
    pub old_title: String,
    pub new_title: String,
    pub contributors: Vec<ContributorInfo>,
    pub is_conflict: bool,
    pub rationales: Vec<RationaleStatus>,
}
```

### 2.3 Sync Metadata, Archive & `WeftError` Definitions

```rust
/// Lightweight document entry advertised during LAN session catalog exchange (`FR-018`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedDocSummary {
    pub doc_id: DocumentId,
    pub title: String,
    pub head_count: usize,
}

/// Explicit LAN peer network address (`IP:port` baseline or resolved mDNS target, `FR-016`, `FR-017`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeerAddress {
    pub host: String,
    pub port: u16,
}

/// Outcome metrics returned after an on-demand Automerge `sync::State` session (`FR-019`, `FR-020`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSessionOutcome {
    pub doc_id: DocumentId,
    pub rounds_completed: usize,
    pub bytes_sent: usize,
    pub bytes_received: usize,
    pub converged: bool,
    /// Hex-encoded `heads` returned by `SyncRoundHandler::finalize`.
    pub new_heads: Vec<String>,
}

/// Typed error model across `weft-core`, `LocalStore`, and `SyncTransport` (`FR-013`, `FR-014`, `NFR-004`).
/// Implements `std::fmt::Display` and `std::error::Error` (via `thiserror::Error` in Stage 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeftError {
    DocumentNotFound(DocumentId),
    DocumentAlreadyExists(DocumentId),
    NodeNotFound(NodeId),
    NodeTombstoned(NodeId),
    InvalidParent(NodeId),
    /// Local move rejected because target parent is the node itself or a descendant (`FR-009`).
    InvalidMoveCycle { node_id: NodeId, target_parent: NodeId },
    InvalidOperation(String),
    InvalidHeads { detail: String },
    EmptyRationaleNote,
    MissingLocalProfile,
    CrdtError(String),
    PersistenceError { operation: String, detail: String },
    ArchiveDecodeError(String),
    UnsupportedArchiveVersion { found: u32, supported: u32 },
    PeerUnreachable { endpoint: String, detail: String },
    TransportInterrupted {
        endpoint: String,
        partial_state_saved: bool,
        detail: String,
    },
    ProtocolError(String),
}
```

### 2.4 Core Port Traits (`LocalStore` & `SyncTransport`)

```rust
/// External local persistence boundary (`ACT-3`) isolating Automerge documents,
/// per-peer `sync::State`, local user identity, and private `last_seen_heads` (`FR-012`, `FR-014`).
/// Implementations must flush/commit writes atomically so failed writes never tear prior state (`NFR-004`).
pub trait LocalStore: Send + Sync {
    /// Atomically persists raw Automerge document bytes for `doc_id`.
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError>;

    /// Adds encoded Automerge changes to a stored document without rewriting it; the next
    /// `save_doc_bytes` replaces them (Stage 6f, `ADR-0011` §9).
    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError>;

    /// Waits until everything written for `doc_id` survives a power loss. Called without the
    /// service lock.
    fn flush_doc_changes(&self, doc_id: &DocumentId) -> Result<(), WeftError>;

    /// Loads raw Automerge document bytes for `doc_id`, followed by any appended changes,
    /// returning `None` if absent.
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

    /// Removes everything stored for `doc_id` on this computer: document bytes, actor, every local
    /// user's `last_seen_heads` and every per-peer `sync::State` (`FR-034`, `ADR-0009`).
    /// All-or-nothing from a reader's view; removing an absent document succeeds.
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
```

### 2.5 `WeftDocument` & `WeftService<S: LocalStore>` Public Operations

`WeftDocument` wraps `automerge::AutoCommit` (`[SRC-17]`) and exposes deterministic in-memory structural operations, projection, and semantic diff computation. `WeftService<S: LocalStore>` composes `WeftDocument` instances with `LocalStore` durability, `last_seen_heads` checkpoint state, `.weft` portability, and peer synchronization. Notice that `mark_reviewed` intentionally resides on `WeftService<S>` rather than `WeftDocument` so personal `last_seen_heads` pointers remain strictly outside shared CRDT documents (`FR-012`, `FR-030`).

```rust
/// In-memory Automerge-backed hierarchical document wrapper (`crates/weft-core`).
/// Direct unit tests and `weft-eval` benchmarks can invoke `WeftDocument` directly or via `WeftService`.
pub struct WeftDocument {
    doc_id: DocumentId,
    doc: automerge::AutoCommit,
    /// Cached committed frontier updated on `create_document`, `open_document`, `empty_for_sync`,
    /// `flush_commit`, `add_rationale_checkpoint`, `heads`, and `receive_sync_message`, allowing
    /// `project_tree(&self, None)` to avoid calling `AutoCommit::get_heads(&mut self)`.
    last_committed_heads: Vec<ChangeHash>,
}

impl WeftDocument {
    /// Creates an empty `WeftDocument` initialized with root `title`, `nodes`, `actors`, and `checkpoints` (`FR-001`).
    pub fn create_document(doc_id: DocumentId, actor_id: ActorId, title: &str) -> Result<Self, WeftError>;

    /// Creates an uninitialized empty replica ready to bootstrap root containers via `sync::State` (`Data-Model` §2).
    pub fn empty_for_sync(doc_id: DocumentId, local_actor: ActorId) -> Self;

    /// Loads a `WeftDocument` from persisted Automerge binary bytes (`FR-002`).
    pub fn open_document(doc_id: DocumentId, bytes: &[u8], local_actor: ActorId) -> Result<Self, WeftError>;

    /// Reads the document-level scalar `title` via `&self` `ReadDoc::get` (`FR-001`, `FR-018`).
    pub fn title(&self) -> Result<String, WeftError>;

    /// Writes a trimmed, non-blank `root.title`; returns `false` without writing when unchanged (`FR-033`, `ADR-0009`).
    pub fn set_title(&mut self, new_title: &str) -> Result<bool, WeftError>;

    /// Inserts or updates `actors[local_actor_hex]` with a trimmed `display_name` while preserving `first_seen_ms` (`FR-015`, `ADR-0006`).
    pub fn upsert_actor(&mut self, display_name: &str, now_ms: i64) -> Result<(), WeftError>;

    /// Adds a new live node at document root (`parent_id = None`) or beneath a live parent (`FR-005`).
    pub fn add_node(
        &mut self,
        parent_id: Option<NodeId>,
        title: String,
        initial_body: String,
        after_sibling: Option<NodeId>,
    ) -> Result<NodeId, WeftError>;

    /// Replaces or splices plain-text characters in a live node's Automerge `Text` body (`FR-006`).
    /// Since Stage 6e a rich body is refused with `InvalidOperation`.
    pub fn edit_node_body(&mut self, node_id: NodeId, new_body: &str) -> Result<(), WeftError>;

    /// Writes a live node's body as validated blocks; plain until first formatted (Stage 6e, `FR-035`).
    pub fn edit_node_body_blocks(&mut self, node_id: NodeId, blocks: &[BodyBlock]) -> Result<(), WeftError>;

    /// Updates a live node's `title` while preserving its immutable `NodeId`, `body`, and subtree (`FR-007`).
    pub fn rename_node(&mut self, node_id: NodeId, new_title: String) -> Result<(), WeftError>;

    /// Marks `deleted = true` on `node_id`, hiding its subtree while preserving metadata (`FR-008`).
    pub fn delete_node_subtree(&mut self, node_id: NodeId) -> Result<(), WeftError>;

    /// Reparents a live node under `new_parent` (or root), rejecting local self-descendant cycles (`FR-009`).
    pub fn move_node(
        &mut self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
    ) -> Result<(), WeftError>;

    /// Reorders a live sibling under its current parent using fractional `order_key` indexing (`FR-010`).
    pub fn reorder_node(
        &mut self,
        node_id: NodeId,
        prev_sibling: Option<NodeId>,
        next_sibling: Option<NodeId>,
    ) -> Result<(), WeftError>;

    /// Materializes a cycle-free, child-rescued `ProjectedTree` at `at_heads` (or latest live view if `None`) (`FR-003`, `FR-022`, `FR-023`).
    /// Strictly `&self`: reads via `ReadDoc` (`keys`/`get`/`text` when `None`, `*_at` when `Some`) and `Transactable::pending_ops(&self)`
    /// plus cached `last_committed_heads` WITHOUT calling `AutoCommit::get_heads(&mut self)`, so UI tree reads never flush debounced edits (`FR-011`).
    pub fn project_tree(&self, at_heads: Option<&[ChangeHash]>) -> Result<ProjectedTree, WeftError>;

    /// Flushes uncommitted Automerge operations via `AutoCommit::commit()` and updates `last_committed_heads` (`FR-011`).
    pub fn flush_commit(&mut self) -> Result<Vec<ChangeHash>, WeftError>;

    /// Attaches an optional explicit rationale note covering `[start_heads..end_heads]` and updates `last_committed_heads` (`FR-026`, `ADR-0004`).
    pub fn add_rationale_checkpoint(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
        note: String,
        created_at_ms: i64,
    ) -> Result<CheckpointId, WeftError>;

    /// Reads persisted `CheckpointRecord` entries at `at_heads` (or latest if `None`) via `&self` `ReadDoc` (`FR-026`, `ADR-0004`).
    pub fn get_checkpoints(&self, at_heads: Option<&[ChangeHash]>) -> Result<Vec<CheckpointRecord>, WeftError>;

    /// Returns exact causal `automerge::Change` entries in `Ancestors(end_heads) \ Ancestors(start_heads)` (`ADR-0004`, `ADR-0007`).
    /// Takes `&mut self` because `AutoCommit::fork_at` and `get_changes` require `&mut AutoCommit`.
    pub fn changes_between(
        &mut self,
        start_heads: &[ChangeHash],
        end_heads: &[ChangeHash],
    ) -> Result<Vec<automerge::Change>, WeftError>;

    /// Computes a snapshot-locked hybrid semantic `DiffDigest` between `last_seen_heads` and `target_heads` (`FR-025`, `FR-027`, `FR-028`).
    /// Takes `&mut self` because `AutoCommit::get_changes` and `fork_at` require `&mut AutoCommit`.
    pub fn compute_digest(
        &mut self,
        last_seen_heads: &[ChangeHash],
        target_heads: &[ChangeHash],
        local_actor_ids: &[ActorId],
    ) -> Result<DiffDigest, WeftError>;

    /// Serializes the document and metadata into a portable `.weft` archive payload (`FR-031`).
    /// Takes `&mut self` because `AutoCommit::save` requires `&mut AutoCommit`.
    pub fn export_weft(&mut self, last_seen_heads: Option<&[ChangeHash]>) -> Result<Vec<u8>, WeftError>;

    /// Imports a `.weft` archive payload into a validated `WeftDocument` plus optional local checkpoint (`FR-031`).
    pub fn import_weft(
        archive_bytes: &[u8],
        local_actor: ActorId,
    ) -> Result<(Self, Option<Vec<ChangeHash>>), WeftError>;

    /// Returns cached committed frontier heads without closing open transactions (`&self`).
    pub fn last_committed_heads(&self) -> &[ChangeHash];

    /// Closes any open transaction via `AutoCommit::get_heads(&mut self)` and refreshes `last_committed_heads`.
    pub fn heads(&mut self) -> Vec<ChangeHash>;

    /// Generates the next Automerge `sync::Message` bytes for a peer `sync::State` (`FR-019`).
    pub fn generate_sync_message(&mut self, sync_state: &mut automerge::sync::State) -> Option<Vec<u8>>;

    /// Decodes and applies an incoming Automerge `sync::Message` into this document and updates `last_committed_heads` (`FR-019`).
    pub fn receive_sync_message(
        &mut self,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<(), WeftError>;
}

/// Lock-free-over-I/O sync session handle implementing `SyncRoundHandler` for both outbound
/// (`SyncTransport`) and inbound (`LanSyncServer`) Automerge sync exchanges (`FR-013`, `FR-019`, `FR-020`).
/// Locks `Arc<Mutex<WeftService<S>>>` strictly for short synchronous CRDT/store steps and
/// always drops the `MutexGuard` before returning to async network callers.
/// Also implements `Drop` to clean up staged pre-payload `empty_for_sync` entries if dropped before `finalize`.
pub struct ServiceSyncSession<S: LocalStore> {
    service: Arc<Mutex<WeftService<S>>>,
    doc_id: DocumentId,
    peer_key: String,
    sync_state: automerge::sync::State,
    is_initial_pull: bool,
    /// Becomes `true` once at least one inbound sync payload is applied via `receive_message`.
    received_any_payload: bool,
    local_quiescent: bool,
    finalized: bool,
}

impl<S: LocalStore> SyncRoundHandler for ServiceSyncSession<S> {
    fn generate_next_message(&mut self) -> Result<Option<Vec<u8>>, WeftError>;
    fn receive_message(&mut self, msg_bytes: &[u8]) -> Result<(), WeftError>;
    fn is_converged(&self) -> bool;
    fn finalize(&mut self, converged: bool) -> Result<Vec<String>, WeftError>;
}

/// Stateful application service orchestrating `WeftDocument` operations, `LocalStore`
/// atomic persistence, `last_seen_heads` checkpoints, and sync session coordination (`OBJ-2`).
/// All `&self` / `&mut self` methods are synchronous; network sync never holds `&MutexGuard` across `.await`.
pub struct WeftService<S: LocalStore> {
    store: S,
    active_docs: BTreeMap<DocumentId, WeftDocument>,
    session_shared: BTreeMap<DocumentId, bool>,
    /// Per-document baseline frontier used as default `start_heads` in `add_rationale_checkpoint` (`ADR-0004`);
    /// initialized on `create_document`, `open_document`, `import_weft`, and converged initial sync pull,
    /// and updated to `end_heads` whenever a rationale checkpoint is recorded.
    checkpoint_baselines: BTreeMap<DocumentId, Vec<ChangeHash>>,
}

impl<S: LocalStore> WeftService<S> {
    /// Initializes `WeftService` around a concrete `LocalStore` implementation.
    pub fn new(store: S) -> Result<Self, WeftError>;

    /// Configures or updates the installation's local identity (`display_name` + `ActorId`) (`FR-015`).
    pub fn set_local_profile(&mut self, display_name: String) -> Result<LocalProfile, WeftError>;

    /// Returns the persisted local identity profile if configured (`FR-015`).
    pub fn get_local_profile(&self) -> Result<Option<LocalProfile>, WeftError>;

    /// Lists all isolated documents in local storage along with `ReviewState` (`FR-002`, `FR-004`).
    pub fn list_documents(&mut self) -> Result<Vec<DocumentSummary>, WeftError>;

    /// Marks or unmarks `doc_id` as visible in the current LAN session's shared catalog (`FR-018`).
    pub fn set_doc_shared(&mut self, doc_id: DocumentId, shared: bool) -> Result<(), WeftError>;

    /// Returns `true` if `doc_id` exists locally and is marked shared for this LAN session (`FR-018`).
    pub fn is_doc_shared(&self, doc_id: DocumentId) -> bool;

    /// Returns summaries of documents currently marked shared for LAN catalog requests (`FR-018`).
    pub fn shared_doc_summaries(&mut self) -> Result<Vec<SharedDocSummary>, WeftError>;

    /// Creates a new document, registers the local actor in `actors`, initializes
    /// `last_seen_heads`, and persists atomically (`FR-001`, `FR-012`).
    pub fn create_document(&mut self, title: &str) -> Result<DocumentId, WeftError>;

    /// Renames `doc_id` as an attributed `root.title` commit (pending edits flushed first, same
    /// title commits nothing) and persists atomically; returns the stored title (`FR-033`, `ADR-0009`).
    pub fn rename_document(&mut self, doc_id: DocumentId, new_title: &str) -> Result<String, WeftError>;

    /// Removes `doc_id` from this computer only: unshares it, commits pending edits, calls
    /// `LocalStore::delete_document`, then drops in-memory state. Peers keep their copies (`FR-034`, `ADR-0009`).
    pub fn delete_document(&mut self, doc_id: DocumentId) -> Result<(), WeftError>;

    /// Opens a persisted document by `DocumentId` and restores its `last_seen_heads` (`FR-002`).
    pub fn open_document(&mut self, doc_id: DocumentId) -> Result<ProjectedTree, WeftError>;

    /// Adds a node to an open document and schedules/commits persistence (`FR-005`).
    pub fn add_node(
        &mut self,
        doc_id: DocumentId,
        parent_id: Option<NodeId>,
        title: String,
        initial_body: String,
        after_sibling: Option<NodeId>,
    ) -> Result<NodeId, WeftError>;

    /// Updates a node's plain-text `body` (`FR-006`).
    pub fn edit_node_body(&mut self, doc_id: DocumentId, node_id: NodeId, new_body: &str) -> Result<(), WeftError>;

    /// Writes a node's body as blocks with formatting, through the same debounce and commit path (Stage 6e, `FR-035`).
    pub fn edit_node_body_blocks(&mut self, doc_id: DocumentId, node_id: NodeId, blocks: &[BodyBlock]) -> Result<(), WeftError>;

    /// Makes the words of a clash what the user chose, and commits (`FR-054`, `ADR-0013` §5).
    pub fn settle_clash(&mut self, doc_id: DocumentId, node_id: NodeId, clash_id: &str, choice: ClashChoice) -> Result<(), WeftError>;

    /// Renames a live node's `title` (`FR-007`).
    pub fn rename_node(&mut self, doc_id: DocumentId, node_id: NodeId, new_title: String) -> Result<(), WeftError>;

    /// Tombstones a live node and hides its subtree (`FR-008`).
    pub fn delete_node_subtree(&mut self, doc_id: DocumentId, node_id: NodeId) -> Result<(), WeftError>;

    /// Moves a live node beneath a different parent or root (`FR-009`).
    pub fn move_node(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        new_parent: Option<NodeId>,
        after_sibling: Option<NodeId>,
    ) -> Result<(), WeftError>;

    /// Reorders a live sibling node via fractional `order_key` (`FR-010`).
    pub fn reorder_node(
        &mut self,
        doc_id: DocumentId,
        node_id: NodeId,
        prev_sibling: Option<NodeId>,
        next_sibling: Option<NodeId>,
    ) -> Result<(), WeftError>;

    /// Projects the canonical tree for an open `doc_id` at `at_heads` (or latest live view) strictly via `&self`,
    /// never prematurely closing open debounced `AutoCommit` transactions (`FR-003`, `FR-011`).
    pub fn project_tree(&self, doc_id: DocumentId, at_heads: Option<&[ChangeHash]>) -> Result<ProjectedTree, WeftError>;

    /// Flushes pending edits and attaches an optional rationale checkpoint covering `[start_heads..end_heads]` (`FR-011`, `FR-026`).
    /// Defaults `start_heads` to `checkpoint_baselines[doc_id]` and `end_heads` to post-`flush_commit()` `heads()` when `None`,
    /// updates `checkpoint_baselines[doc_id]` to `end_heads`, and persists `doc.automerge` atomically.
    pub fn add_rationale_checkpoint(
        &mut self,
        doc_id: DocumentId,
        start_heads: Option<&[ChangeHash]>,
        end_heads: Option<&[ChangeHash]>,
        note: String,
    ) -> Result<CheckpointId, WeftError>;

    /// Computes a snapshot-locked `DiffDigest` from stored `last_seen_heads` up to `target_heads`
    /// (or current document heads when `None`) (`FR-027`..`FR-030`).
    pub fn compute_digest(
        &mut self,
        doc_id: DocumentId,
        target_heads: Option<&[ChangeHash]>,
    ) -> Result<DiffDigest, WeftError>;

    /// Advances local external `last_seen_heads` solely to the reviewed `target_heads` snapshot (`FR-030`).
    pub fn mark_reviewed(&mut self, doc_id: DocumentId, target_heads: &[ChangeHash]) -> Result<(), WeftError>;

    /// Exports `doc_id` to `.weft` archive bytes; strips local `last_seen_heads` unless backup flag is set (`FR-031`).
    pub fn export_weft(&mut self, doc_id: DocumentId, include_local_last_seen: bool) -> Result<Vec<u8>, WeftError>;

    /// Imports `.weft` archive bytes, persists the document, and initializes `last_seen_heads` (`FR-024`, `FR-031`).
    /// The copy is edited under a new actor from then on (`ADR-0009` §6).
    pub fn import_weft(&mut self, archive_bytes: &[u8]) -> Result<DocumentId, WeftError>;

    /// Prepares an outbound `ServiceSyncSession` by acquiring the service lock briefly to load
    /// or stage the target `WeftDocument` and persisted `sync::State`, then dropping the lock (`FR-019`).
    pub fn open_outbound_sync_session(
        service: Arc<Mutex<Self>>,
        peer_key: String,
        doc_id: DocumentId,
    ) -> Result<ServiceSyncSession<S>, WeftError>;

    /// Validates `is_doc_shared(doc_id)` and prepares a server-side inbound `ServiceSyncSession`
    /// for `LanSyncServer`, rejecting unshared or missing documents (`FR-018`, `FR-019`).
    pub fn open_inbound_sync_session(
        service: Arc<Mutex<Self>>,
        peer_key: String,
        doc_id: DocumentId,
    ) -> Result<ServiceSyncSession<S>, WeftError>;

    /// Synchronous single-step outbound Automerge sync message generator called transiently inside
    /// `ServiceSyncSession::generate_next_message` while the short service lock is held.
    pub fn step_sync_generate(
        &mut self,
        doc_id: DocumentId,
        sync_state: &mut automerge::sync::State,
    ) -> Result<Option<Vec<u8>>, WeftError>;

    /// Synchronous single-step inbound Automerge sync message applier called transiently inside
    /// `ServiceSyncSession::receive_message`; atomically persists `doc_bytes` and `sync::State` (`FR-020`).
    pub fn step_sync_receive(
        &mut self,
        doc_id: DocumentId,
        peer_key: &str,
        sync_state: &mut automerge::sync::State,
        msg_bytes: &[u8],
    ) -> Result<(), WeftError>;

    /// Synchronous session finalizer: when `is_initial_pull && !received_any_payload`, removes the
    /// staged `empty_for_sync` document from `active_docs` without writing to disk and returns `Ok(Vec::new())`;
    /// otherwise saves terminal `sync::State`, sets `last_seen_heads = current_heads` and initializes
    /// `checkpoint_baselines` on a converged initial pull (`FR-020`, `FR-024`), and returns hex-encoded `heads`.
    pub fn finish_sync_session(
        &mut self,
        doc_id: DocumentId,
        peer_key: &str,
        sync_state: &automerge::sync::State,
        is_initial_pull: bool,
        received_any_payload: bool,
        converged: bool,
    ) -> Result<Vec<String>, WeftError>;

    /// Drives an on-demand sync session with `peer` over `transport` WITHOUT holding the
    /// `Mutex<WeftService<S>>` guard across network `.await`s—preserving responsive local authoring
    /// when peers are unreachable or slow and avoiding mutual-sync deadlocks (`FR-013`, `FR-019`, `FR-020`).
    /// If `exchange_sync_messages` fails before calling `finalize`, ensures `finish_sync_session(..., converged = false)`
    /// (and `ServiceSyncSession::Drop`) evicts any pre-payload `empty_for_sync` entry from `active_docs`.
    pub async fn sync_with_peer<T: SyncTransport>(
        service: &Arc<Mutex<Self>>,
        transport: &T,
        peer: &PeerAddress,
        peer_key: &str,
        doc_id: DocumentId,
    ) -> Result<SyncSessionOutcome, WeftError>;
}
```


**Live steps (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]]).** `WeftService` adds synchronous steps for the live engine, each one Automerge operation under the caller's short lock: `prepare_live_doc` (open, or stage an empty document for a join), `live_sync_state`, `live_generate` and `live_receive` (one sync message out or in on a link), `complete_live_join` / `abandon_live_doc`, `commit_live` (commit pending edits and append them to the change log), `persist_live` (write the whole document and links' states when changed), `store` (to flush the change log without the service lock), `live_heads`, `live_has_heads`, `live_local_changes_since` (queued edits), `body_cursor` / `resolve_body_cursor` (Automerge cursors for carets), `project_tree` (the tree alone) and `edit_node_body_blocks_from` (base-aware write, `merge_body_blocks` in `body_merge.rs`). No networking enters `weft-core`.

---

## 3. Crate `weft-sync` — LAN Peer-to-Peer Sync & Discovery

`crates/weft-sync` adapts `weft-core` transport traits onto direct LAN TCP/WebSocket connections (`tokio-tungstenite 0.30.0`, `[SRC-22]`) and optional mDNS subnet discovery (`mdns-sd 0.22.1`, `[SRC-23]`).

| Type | Responsibility | Key Dependencies | Requirements |
|---|---|---|---|
| `LanSyncServer` | Binds local TCP listener (`0.0.0.0:<port>` or chosen interface), acquires short synchronous locks only for `WeftService::shared_doc_summaries` and `WeftService::open_inbound_sync_session` / `SyncRoundHandler` steps (never across `.await`), and accepts peer WebSocket upgrades via `tokio_tungstenite::accept_async`. | `tokio`, `tokio-tungstenite 0.30.0` | `FR-013`, `FR-016`, `FR-018`..`FR-020` |
| `LanSyncClient` | Implements `weft_core::SyncTransport` (`list_shared_docs`, `exchange_sync_messages`) using `tokio_tungstenite::connect_async` with explicit connection timeouts so unreachable peers fail promptly (`WeftError::PeerUnreachable`). | `tokio`, `tokio-tungstenite 0.30.0` | `FR-013`, `FR-016`, `FR-018`..`FR-020` |
| `MdnsDiscovery` | Optional adapter wrapping `mdns_sd::ServiceDaemon` to advertise `_weft._tcp.local.` and return discovered `(display_name, PeerAddress)` pairs; silently disabled when user opts out or multicast fails (`ASM-05`). | `mdns-sd 0.22.1` | `FR-017` |

```rust
use std::sync::{Arc, Mutex};
use weft_core::{
    BoxFuture, DocumentId, LocalStore, PeerAddress, SharedDocSummary, SyncRoundHandler,
    SyncSessionOutcome, SyncTransport, WeftError, WeftService,
};

/// Discovered LAN peer record surfaced by optional mDNS (`FR-017`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredPeer {
    pub instance_name: String,
    pub address: PeerAddress,
}

/// WebSocket-over-TCP client implementing `SyncTransport` (`ADR-0008`).
pub struct LanSyncClient {
    connect_timeout_ms: u64,
}

impl LanSyncClient {
    pub fn new(connect_timeout_ms: u64) -> Self;
}

impl SyncTransport for LanSyncClient {
    fn list_shared_docs<'a>(
        &'a self,
        peer: &'a PeerAddress,
    ) -> BoxFuture<'a, Result<Vec<SharedDocSummary>, WeftError>> {
        // Connects via `tokio_tungstenite::connect_async` with timeout and exchanges catalog frame.
        Box::pin(async move {
            let _ = peer;
            Err(WeftError::ProtocolError(String::from("Stage 6 implementation")))
        })
    }

    fn exchange_sync_messages<'a>(
        &'a self,
        peer: &'a PeerAddress,
        doc_id: &'a DocumentId,
        handler: &'a mut dyn SyncRoundHandler,
    ) -> BoxFuture<'a, Result<SyncSessionOutcome, WeftError>> {
        // Drives `tokio_tungstenite::WebSocketStream` binary frames with `handler`.
        Box::pin(async move {
            let _ = (peer, doc_id, handler);
            Err(WeftError::ProtocolError(String::from("Stage 6 implementation")))
        })
    }
}

/// Incoming LAN WebSocket listener paired with shared `WeftService` access (`FR-016`, `FR-018`, `FR-019`).
/// Uses `std::sync::Mutex` strictly inside short synchronous steps (`shared_doc_summaries`,
/// `open_inbound_sync_session`, and `SyncRoundHandler` callbacks)—never held across `.await` (`FR-013`).
pub struct LanSyncServer<S: LocalStore + 'static> {
    service: Arc<Mutex<WeftService<S>>>,
    bound_addr: PeerAddress,
}

/// Lifecycle handle for a spawned `LanSyncServer` background listener task inside `AppState`.
pub struct LanSyncServerHandle {
    bound_addr: PeerAddress,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
    join_handle: Option<tokio::task::JoinHandle<()>>,
}

impl LanSyncServerHandle {
    pub fn local_addr(&self) -> &PeerAddress;
    /// Signals listener shutdown cleanly and detaches or awaits completion without moving out of `Mutex<Option<_>>`.
    pub fn shutdown(&mut self);
}

impl<S: LocalStore + 'static> LanSyncServer<S> {
    pub async fn bind(addr: PeerAddress, service: Arc<Mutex<WeftService<S>>>) -> Result<Self, WeftError>;
    /// As `bind`, for callers that are not async. Call it inside a Tokio runtime.
    pub fn listen(addr: PeerAddress, service: Arc<Mutex<WeftService<S>>>) -> Result<Self, WeftError>;
    pub fn local_addr(&self) -> &PeerAddress;
    /// Accepts incoming WebSocket connections, dispatches catalog queries via `shared_doc_summaries()`,
    /// and drives `WeftService::open_inbound_sync_session` round-trips over `tokio_tungstenite::WebSocketStream`.
    pub async fn run_accept_loop(&self) -> Result<(), WeftError>;
    /// Spawns `run_accept_loop` onto the Tokio runtime and returns a controllable `LanSyncServerHandle`.
    pub fn spawn(self) -> LanSyncServerHandle;
}

/// Optional subnet mDNS discovery adapter; never required for manual `IP:port` sync (`FR-017`, `ASM-05`).
pub struct MdnsDiscovery {
    daemon: Option<mdns_sd::ServiceDaemon>,
}

impl MdnsDiscovery {
    pub fn new_enabled(instance_name: &str, listen_port: u16) -> Result<Self, WeftError>;
    pub fn new_disabled() -> Self;
    pub fn snapshot_peers(&self) -> Vec<DiscoveredPeer>;
    /// Takes `self.daemon.take()`, unregisters the local advertisement, and shuts down the daemon if enabled (no-op when `None`).
    pub fn shutdown(&mut self);
}
```


### 3.1 Live Module (`weft_sync::live`, Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]])

| Type | Responsibility | Key Dependencies | Requirements |
|---|---|---|---|
| `LiveNode<S>` | One iroh `Endpoint` per installation (minimal preset, ALPN `weft/live/1`, `LiveRelay::Default` or `Disabled`). `go_live`, `join`, `stop`, `forget`, `remember`, `invite`, `reset_invite`, `statuses`, `presence`, `local_change`, `update_presence`, `send_activity`, `records`, `shutdown`. Holds a `Room` per live document with its links, members and presence, and a `RoomRecord` per stopped session; `go_live` returns how it went live (`LiveStart`: new, resumed, rejoined with the inviter's code, or expired). | `iroh 1.7.0`, `tokio`, `blake3` | `FR-037`..`FR-043`, `FR-046` |
| `Invite` | Encodes and decodes `weft:` + base64 JSON invite codes (document id, secret, title, inviter, address), at most 8 KiB. | `base64`, `serde_json` | `FR-038` |
| `wire::Frame` | Length-prefixed frames (`Hello`, `Welcome`, `Reject`, `Sync`, `Heads`, `Presence`, `Activity`, `Members`, `Bye`), see [[Persistence-and-Transport]] §7.2. | `iroh` streams | `FR-037`, `NFR-013` |
| `LiveEvent` / `LiveEventSink` | What the engine tells the UI: `DocChanged`, `Joined`, `Presence`, `Status`, `Closed`, `CodeExpired`, `Activity` (joined, left, lost, code changed, checkpoint); coalesced per room every 33 ms. | — | `FR-039`..`FR-043` |
| `RoomRecord` | What a session keeps while stopped and across restarts: document id, secret, title, members' last addresses, whether it is live, who gave the code, whether that code was replaced. | `serde` | `FR-046` |

`LiveNode` calls only the synchronous live steps of `WeftService` (`prepare_live_doc`, `live_sync_state`, `live_generate`, `live_receive`, `complete_live_join`, `abandon_live_doc`, `persist_live`, `live_heads`, `live_has_heads`, `live_local_changes_since`, `body_cursor`, `resolve_body_cursor`), each under a short lock that is never held across `.await` ([[Synchronization-Design]] §6). A link's writer calls `LocalStore::flush_doc_changes` without that lock before a frame that may carry local edits ([[ADR-0011-Live-Collaboration-over-iroh]] §9). The lock is taken with `WeftService::lock_shared(&Mutex<Self>)`, as everywhere outside `weft-core`: if an earlier holder panicked, it rebuilds the open documents and clears the poison instead of failing every later command ([[ADR-0011-Live-Collaboration-over-iroh]] §8).

---

## 4. Crate `weft-eval` — Headless Verification & Evaluation Harness

`crates/weft-eval` directly exercises `weft-core` (plus optional `weft-sync` loopback tests) without compiling or running Tauri (`NFR-008`, `FR-032`, `AC-032`, `AC-040`).

| Runner / Module | Crate Dependency | Responsibility | Target Requirements |
|---|---|---|---|
| `convergence_proptest` | `proptest 1.12.0` (`[SRC-20]`) | Generates randomized multi-replica operation schedules (`add`, `edit`, `rename`, `delete`, `move`, `reorder`, `checkpoint`, arbitrary pairwise sync order), supports fixed-seed replay (`NFR-011`), and asserts identical `current_heads`, identical `ProjectedTree` equality, zero cycles, valid live parent chains, and canonical sibling ordering. | `NFR-001`, `NFR-002`, `NFR-011`, `FR-021`..`FR-023`, `FR-032` |
| `scale_benchmarks` | `criterion 0.8.2` (`[SRC-21]`) | Sweeps the graduated 3×3 workload matrix (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes) recording projection latency, semantic diff latency, sync round CPU duration, peak RSS memory, and serialized byte sizes with reproducible hardware/version metadata. | `NFR-005`, `NFR-011`, `ASM-01`, `FR-032` |
| `diff_accuracy_runner` | `weft-core` | Replays labeled ground-truth collaborative edit corpora (single operations, `move + edit`, `move + rename`, cyclic moves, delete-vs-child rescue, unmapped/duplicate actors, missing rationale notes) and computes per-facet & aggregate precision, recall, F1, and conflict-flagging metrics. | `NFR-006`, `NFR-007`, `FR-027`, `FR-028`, `FR-032` |

---

## 5. `apps/desktop` — Thin Tauri v2 & React/TypeScript Shell

### 5.1 Backend IPC Boundary (`apps/desktop/src-tauri`)

The Tauri v2 (`2.13.0`, `[SRC-19]`) backend process acts strictly as a thin adapter: it instantiates `FsLocalStore`, `WeftService`, `LanSyncServer`, `LanSyncClient`, and optional `MdnsDiscovery` inside `tauri::State<AppState>`, manages debounced commit flushing (`FR-011`), and forwards typed commands to React/TypeScript without duplicating CRDT or diff logic (`NFR-008`). Because `AppState::service` uses short-lived synchronous `std::sync::Mutex` locks (and `WeftService::sync_with_peer` never holds the lock across network `.await`s), local authoring and review commands never block behind slow or unreachable LAN peers (`FR-013`).

```rust
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use tauri::State;
use weft_core::{
    CheckpointId, DiffDigest, DocumentId, DocumentSummary, LocalProfile, NodeId,
    PeerAddress, ProjectedTree, SharedDocSummary, SyncSessionOutcome,
};
use weft_sync::{DiscoveredPeer, LanSyncClient, LanSyncServerHandle, MdnsDiscovery};

/// Controlled usability-study mode toggle (`FR-031`, `NFR-012`, `AC-031`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudyMode {
    /// Treatment condition: attributed semantic review digest panel enabled.
    Review,
    /// Conventional baseline: identical editor and on-demand LAN sync with review digest hidden.
    SilentMerge,
}

/// Complete workspace UI snapshot emitted/returned to React (`apps/desktop/src`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub local_profile: Option<LocalProfile>,
    pub active_doc_id: Option<DocumentId>,
    pub projected_tree: Option<ProjectedTree>,
    pub review_digest: Option<DiffDigest>,
    /// Optional default `start_heads` frontier tracked per document (`WeftService::checkpoint_baselines`), hex-encoded.
    pub checkpoint_baseline_heads: Option<Vec<String>>,
    pub study_mode: StudyMode,
    /// Where peers reach LAN Sync here; `None` until something has been shared.
    pub local_listen_addr: Option<String>,
    pub mdns_enabled: bool,
}

/// IPC error payload serialized cleanly to TypeScript without leaking raw internal traces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcError {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}

pub struct AppState {
    pub service: Arc<Mutex<weft_core::WeftService<FsLocalStore>>>,
    pub sync_client: LanSyncClient,
    pub mdns: Mutex<MdnsDiscovery>,
    pub active_doc_id: Mutex<Option<DocumentId>>,
    pub study_mode: Mutex<StudyMode>,
    pub saver: Saver,
    listener: Mutex<Option<LanSyncServerHandle>>,
    _workspace_lock: WorkspaceLock,
}
```

*Since `2026-12-25`* ([[Production-Readiness]]): `AppState` holds the workspace lock ([[Persistence-and-Transport]] §1.2); `AppState::listen()` opens the LAN listener on the first share or discovery; and `Saver` owns every save: after typing, right after other changes, again every 3 s for a document that could not be written, and at close, where the app asks before losing anything.

*Stage 6f:* `AppState` also holds `live: LiveHub`, which creates the `LiveNode` lazily on the first Go live or join, keeps `<workspace>/live/` files, commits live typing every 100 ms, resumes at startup the rooms that were live, and keeps stopped sessions for the next Go live; `AppState::service()` locks the service through `WeftService::lock_shared`, and `AppState::close()` (window close and exit) flushes, says goodbye to live peers within 500 ms, then shuts down; and an `EventBridge` that forwards `LiveEvent`s to the webview as `weft://live` and turns the LAN server's diagnostics for an inbound session that changed a document into `weft://sync-applied` (`FR-045`).

### 5.2 Tauri Command Surface (`#[tauri::command]`)

`src-tauri` parses hex head vectors (`Vec<String>` -> `Vec<automerge::ChangeHash>`) via a shared `parse_heads_hex(&[String])` helper before delegating to `WeftService`, translating malformed hex strings into `WeftError::InvalidHeads` -> `IpcError`.

| IPC Command (`#[tauri::command]`) | Core / Sync Delegation | Purpose & Requirement Mapping |
|---|---|---|
| `get_workspace_snapshot(state: State<'_, AppState>)` | `WeftService` + `AppState::active_doc_id` + `StudyMode` | Returns active `WorkspaceSnapshot` including `checkpoint_baseline_heads` and `study_mode: Review \| SilentMerge` (`FR-002`, `FR-031`) |
| `list_documents(state: State<'_, AppState>)` | `WeftService::list_documents` | Lists isolated workspace documents (`DocumentSummary`) with `ReviewState` (`FR-002`, `FR-004`). It keeps what it worked out about each until its heads, review or author change, and leaves out documents it cannot read; `count_unreadable_documents()` says how many those are |
| `create_document(title: String, state: State<'_, AppState>)` | `WeftService::create_document` | Creates a new hierarchical document, sets `active_doc_id`, and updates `WorkspaceSnapshot` (`FR-001`) |
| `rename_document(doc_id: DocumentId, title: String, state)` | `Saver` + `WeftService::rename_document` | Commits pending debounced edits, then writes an attributed, synced `root.title`; returns the stored (trimmed) title. Blank titles return `InvalidOperation` ("Document title cannot be blank.") without echoing the title (`FR-033`, `NFR-010`, Stage 6d) |
| `delete_document(doc_id: DocumentId, state)` | `Saver::forget` + `WeftService::delete_document` | Removes the document from this computer only: unshares it, deletes its stored files and clears `active_doc_id` when it was open; peers keep their copies (`FR-034`, `ADR-0009`, Stage 6d) |
| `open_document(doc_id: DocumentId, state: State<'_, AppState>)` | `WeftService::open_document` | Loads persisted Automerge document, sets `active_doc_id`, and restores `last_seen_heads` (`FR-002`) |
| `add_node(doc_id, parent_id, title, body, after_sibling, state)` | `WeftService::add_node` | Adds root or child node (`FR-005`) |
| `edit_node_body(doc_id, node_id, body, state)` | `WeftService::edit_node_body` | Updates Automerge `Text` `body` and schedules debounced auto-commit (`FR-006`, `FR-011`). Since Stage 6e a rich body returns `InvalidOperation` ("This section has formatting; edit it in the section editor."), so a plain write never drops formatting |
| `edit_node_body_blocks(doc_id, node_id, blocks: Vec<BodyBlock>, base: Option<Vec<BodyBlock>>, state) -> Option<Vec<BodyBlock>>` | `WeftService::edit_node_body_blocks` / `edit_node_body_blocks_from` | Stage 6e (`FR-035`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §3): writes the whole body as blocks and schedules the same debounced auto-commit. Plain content on a plain body stays plain; the first formatted write converts it. A bad heading level, nesting deeper than 6 or a link that is not `http`/`https`/`mailto` returns `InvalidOperation` with a fixed message that quotes no text or link (`NFR-010`). The desktop app sends every body edit through this command. *Stage 6f (`FR-044`, [[ADR-0011-Live-Collaboration-over-iroh]] §4):* with `base`, the write is merged three ways with whatever reached the body since `base`, and the merged body is returned when it differs from `blocks`; without `base` it writes `blocks` as before. On a live document the commit runs on the 100 ms live timer instead of the debounce |
| `rename_node(doc_id, node_id, title, state)` | `WeftService::rename_node` | Updates node `title` (`FR-007`) |
| `delete_node_subtree(doc_id, node_id, state)` | `WeftService::delete_node_subtree` | Sets `deleted = true` tombstone (`FR-008`) |
| `move_node(doc_id, node_id, new_parent, after_sibling, state)` | `WeftService::move_node` | Reparents node (`FR-009`) |
| `reorder_node(doc_id, node_id, prev_sibling, next_sibling, state)` | `WeftService::reorder_node` | Updates fractional `order_key` (`FR-010`) |
| `set_local_profile(display_name: String, state)` | `WeftService::set_local_profile` | Configures local `display_name` + `ActorId` (`FR-015`) |
| `add_rationale_checkpoint(doc_id, start_heads: Option<Vec<String>>, end_heads: Option<Vec<String>>, note: String, state)` | `parse_heads_hex` + `WeftService::add_rationale_checkpoint` | Parses optional hex `Option<Vec<String>>` head bounds into `Option<Vec<ChangeHash>>` (defaulting to `checkpoint_baselines` / post-flush `heads()`) and attaches rationale note (`FR-026`) |
| `compute_digest(doc_id, target_heads: Option<Vec<String>>, state)` | `parse_heads_hex` + `WeftService::compute_digest` | Parses optional hex `target_heads` (or `None` for latest heads) and computes snapshot-locked `DiffDigest` relative to `last_seen_heads` (`FR-027`..`FR-029`) |
| `mark_reviewed(doc_id, target_heads: Vec<String>, state)` | `parse_heads_hex` + `WeftService::mark_reviewed` | Parses `target_heads: Vec<String>` hex strings into `Vec<ChangeHash>` (`InvalidHeads` on malformed hex) and advances local `last_seen_heads` strictly to `target_heads` (`FR-030`) |
| `set_doc_shared(doc_id, shared: bool, state)` | `WeftService::set_doc_shared` | Marks/unmarks document in LAN session catalog (`FR-018`) |
| `toggle_mdns(enabled: bool, state)` | `MdnsDiscovery` | Enables or disables optional mDNS peer discovery (`FR-017`) |
| `list_discovered_peers(state)` | `MdnsDiscovery::snapshot_peers` | Lists mDNS-discovered `DiscoveredPeer` candidates (`FR-017`) |
| `fetch_peer_catalog(peer: PeerAddress, state)` | `LanSyncClient::list_shared_docs` | Queries remote peer's shared document catalog (`FR-018`) |
| `sync_with_peer(peer: PeerAddress, doc_id: DocumentId, state)` | `WeftService::sync_with_peer(&state.service, &state.sync_client, ...)` | Runs lock-free-over-I/O on-demand `sync::State` session and refreshes `WorkspaceSnapshot` (`FR-013`, `FR-016`, `FR-019`, `FR-020`) |
| `export_weft_archive(doc_id, path, include_last_seen, state)` | `WeftService::export_weft` | Writes `.weft` archive to user-selected path (`FR-031`) |
| `import_weft_archive(path, state)` | `WeftService::import_weft` | Imports `.weft` archive into isolated workspace entry (`FR-031`) |
| `open_waiting_files(state, waiting) -> OpenedFiles` | `opened::WaitingFiles` + `WeftService::import_weft` | Opening files (`FR-056`): imports the `.weft` files that were opened with Weft, from the arguments of a start or the event on macOS, or opens the copy that is here; the window asks at its start and on `weft://files-waiting` |
| `update_way() -> UpdateWay` | `updates::way` | Updates (`FR-057`): whether this Weft installs updates itself, leads to the download page, or does not look |
| `check_for_update(app, updates) -> Option<AvailableUpdate>` | `tauri-plugin-updater` | Updates (`FR-057`): reads `latest.json` of the latest release and keeps what it found |
| `install_update(app, updates) -> bool` | `tauri-plugin-updater` + `Saver::save_all` + `AppState::close` | Updates (`FR-057`): downloads with `weft://update-progress`, checks the signature and the version in it, saves, installs and starts Weft again; `false` when cancelled |
| `cancel_update(updates)` | `Updates::cancel` | Updates (`FR-057`): breaks off the download |
| `set_study_mode(mode: StudyMode, state)` | `AppState::study_mode` | Toggles `Review` vs. `SilentMerge` study mode (`FR-031`, `NFR-012`) |
| `get_projected_tree(doc_id, state) -> Option<ProjectedTree>` | `WeftService::project_tree` | Stage 6f (`FR-039`, `NFR-015`): the open document's tree alone, without a digest or a document list, for refreshing after a live change |
| `get_document_view(doc_id, state) -> DocumentView` | `document_view` (`WeftService::project_tree`, `compute_digest`) | Split view (`FR-047`, [[ADR-0012-Split-View-Panes]]): any document's tree, review digest (`Review` only) and checkpoint baseline, without opening it or committing pending edits; `get_workspace_snapshot` uses the same function for the active document |
| `settle_clash(doc_id, node_id, clash_id: String, choice: ClashChoice, state)` | `WeftService::settle_clash` | Clashing edits (`FR-054`, [[ADR-0013-Clashing-Edits]]): commits what is being typed, writes the chosen version over the words of one clash and commits it; `InvalidOperation` when the words have changed since the digest was opened |
| `live_go(doc_id, fresh, state) -> LiveSession` | `LiveHub::ensure_node` + `LiveNode::go_live` | Stage 6f (`FR-037`, `FR-038`, `FR-046`): starts the live endpoint on first use, continues the document's earlier session or opens a new one (always new when `fresh`), and returns the invite code, how it started, who gave the code and how many people were met in it; no code when that code was replaced; needs a display name |
| `live_join(code, state) -> DocumentId` | `LiveNode::join` | Stage 6f (`FR-038`): connects to the inviter, proves the secret, copies the document and opens it; a failure leaves nothing behind and says whether the code no longer works (`LiveCodeExpired`) or the document is not live right now (`LiveNotLive`) |
| `live_stop(doc_id, state)` | `Saver` + `LiveHub::stop` | Stage 6f (`FR-046`): closes the room and keeps its session; the document stays local |
| `live_invite(doc_id, state) -> Option<String>` | `LiveNode::invite` | Stage 6f (`FR-038`): the current invite code |
| `live_reset_invite(doc_id, state) -> String` | `LiveNode::reset_invite` | Stage 6f (`FR-038`): replaces the secret; earlier codes stop working and current links close |
| `preview_invite(code, state) -> InvitePreview` | `Invite::decode` | Stage 6f (`FR-038`): title, inviter and whether the document is already here, without connecting |
| `live_overview(state) -> LiveOverview` | `LiveNode::statuses` | Stage 6f (`FR-042`): every live room's members, paths, round-trip times and queued edits |
| `live_presence(doc_id, state) -> Vec<PeerPresence>` | `LiveNode::presence` | Stage 6f (`FR-040`): collaborators' carets, resolved to this copy's offsets |
| `live_update_presence(doc_id, update, state)` | `LiveNode::update_presence` | Stage 6f (`FR-040`): shares where this user is; a no-op for a document that is not live |

### 5.3 Frontend Presentation Shell (`apps/desktop/src`)

The React + TypeScript + Vite frontend strictly consumes `WorkspaceSnapshot`, `ProjectedTree`, and `DiffDigest` DTOs via typed Tauri `invoke` wrappers:

- **`WorkspaceSidebar`:** Document switcher (`DocumentSummary`), local listening `IP:port` display, `LocalProfile` badge, and `.weft` export/import actions. Since Stage 6d each document row's right-click and `⋯` menus also offer `Rename…` (`F2`, inline in the row, via `rename_document`) and `Delete…` (`Delete`), which opens **`DeleteDocumentDialog`**: an `alertdialog` that names the document, states it is removed from this computer only and that peers keep their copies, offers `Export to .weft`, and calls `delete_document` (`FR-033`, `FR-034`). The same menus offer `Pin to top` / `Unpin` (UX polish before Stage 7): pinned documents are listed in their own `Pinned` group above the rest, in list order. Pins are a webview preference (`pinnedDocuments.ts`, `weft.pinnedDocuments` in `localStorage`): no IPC command, nothing written to the document or shared with peers, and a deleted document's pin is dropped.
- **`DocumentTree` & `NodeEditor`:** Deterministic hierarchical outline rendered from `ProjectedTree`, expand/collapse/selection state, inline `title` + plain-text `body` editing, structural controls (`add`, `delete`, `move`, `reorder`), and optional `"Checkpoint / Add rationale note"` trigger. A successful `add_rationale_checkpoint` shows a `Checkpoint saved` confirmation in a persistent `role="status"` region for `2.6s`, then lets it leave through `Presence`.
- **`LanSyncModal`:** Manual `IP:port` target input (`FR-016`), optional mDNS peer picker (`FR-017`), peer shared-catalog browser (`FR-018`), and non-blocking unreachable/interrupted sync status banner (`FR-013`, `FR-020`). While open with discovery on, it re-reads the local peer list every 2 s, so peers that leave or return show without Refresh peers; a document the peer stopped sharing is reported as `NotShared`, and the catalog is fetched again.
- **`ReviewDigestPanel`:** Conditionally mounted **only when `study_mode === "Review"`** (`FR-031`, `NFR-012`). A `DiffDigest::document_rename` renders as a first `Document title` row (Stage 6d, `FR-033`). Displays each `DiffEntry` as a two-line disclosure row (title, then `SemanticFacet` words and a contributor summary; a `Conflict` marker for compound or multi-author changes, or `Needs a choice` when words in it clash). `DigestClashes` lists each clash with its versions and one button per version, which calls `settle_clash` and refreshes the workspace (`FR-054`). Opening a row shows move path diffs, plain-text excerpts, honest `ContributorInfo` labels, `RationaleStatus` (`"No rationale note provided"` fallback) and the rescue flag. Since `2026-12-22` opening a row moves nothing in the editor: **Go to section** selects a live section and marks its changes, and a deleted one offers tombstone modal inspection (`FR-029`, `FR-048`); `"Mark reviewed"` stays snapshot-locked (`FR-030`). The layout changed before Stage 7; the DTOs it reads did not.
- **Shell chrome (UX polish before Stage 7):** `ZoomIndicator`, `TruncationTooltip`, `PanelResizer` and `Presence` are presentation-only. `Presence` keeps a closing menu or dialog mounted, inert, until its exit keyframes end; dialogs read `usePresence()` to release Escape and return focus as closing starts. They read no DTOs beyond what is already rendered, add no IPC commands, and keep their state in the webview: zoom in `weft.displayPreferences` (applied natively with Tauri's `Webview::setZoom`, CSS `zoom` on `#root` in the browser preview), the left sidebar width in `weft.sidebarWidth`, the review digest width in `weft.drawerWidth`. `PanelResizer` is a WAI-ARIA window splitter (`role="separator"`, `aria-orientation="vertical"`, `aria-valuenow`/`min`/`max`), used on the sidebar's right edge (`200`–`480px`) and on the open review digest's left edge (`280`–`560px`): drag, arrow keys (`Shift` for larger steps; on the digest `←` widens), `Home`/`End`, double-click to reset, and CSS keeps the editor at least `400px` wide in narrow windows.
- **Find in document and the Parent picker (UX polish before Stage 7):** `FindBar` (`Ctrl+F` / `⌘F`) searches the already-projected `ProjectedTree` in the webview (`find.ts`: plain, case-insensitive matches over titles and bodies in depth-first outline order); it selects each match's section and expands its ancestors through the same handler the review digest uses, and paints highlights in a layer behind the title input (`FindHighlights`) and, since Stage 6e, as ProseMirror decorations on the body's text. `ParentPicker` replaces the native `<select>` for `Parent` with a WAI-ARIA select-only combobox and still calls the existing `move_node` command, only for a real change. Neither adds IPC commands or stores anything.
- **Rich section text (Stage 6e Phase C, `FR-035`, `FR-036`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]):** the body editor's schema (`bodySchema.ts`) is TipTap StarterKit without code blocks, horizontal rules, underline or trailing node, with the tables of `tables.ts`: paragraphs, headings 1–3, bulleted and numbered lists that nest, quotes, tables at the top level and hard line breaks (Shift+Enter); bold, italic, strikethrough, inline code and links (`autolink`, `linkOnPaste` and `openOnClick` off; `isAllowedUri` is `links.isAllowedLink`, so pasted or inserted HTML keeps a link only when it is `http`, `https` or `mailto`). `richText.ts` maps a body's `BodyBlock` list to the ProseMirror document and back (a list item block opens its own list item; a block's `parents` open or continue lists and quotes, outermost first; neighbouring lists of one kind and neighbouring quotes merge; `starts` opens a table, a row or a cell, and rows with fewer cells are shown even) and mirrors `weft_core::rich_text` exactly: normalisation, the plain projection, the plain-content rule and `projectWrite` (what a write leaves stored). A plain body reads as one paragraph per line. `App.tsx`'s per-node edit queue now carries block lists to `weftClient.editNodeBodyBlocks` and updates the snapshot in flight with `projectWrite`; `NodeEditor` keeps its draft as blocks (`bodyBlocksOf`). A change from outside is still one minimal replace step out of the undo history; when only formatting or a block's type changed, the selection is kept exactly. `FormatToolbar` sits above the text (sticky while it scrolls): Paragraph, Heading 1–3, Bold, Italic, Strikethrough, Code, Link, Bulleted list, Numbered list, Quote, Outdent, Indent and Insert table, as icon buttons with `aria-pressed`, the standard TipTap shortcuts in their tooltips and `aria-keyshortcuts`, one tab stop with arrow, Home and End movement (WAI-ARIA toolbar), acting on mouse down so the editor keeps its selection. Indent and Outdent are enabled only in a list; Quote is disabled where a quote cannot go (the first line of a list item). In a table the last button is Table and opens the menu of `tableMenu.ts`, which the text's right-click menu shows too. `LinkEditor` (`Mod+K` or the Link button) is a small non-modal dialog: it refuses any address `links.linkProblem` rejects with an inline message, links the selection (or inserts the address as linked text when nothing is selected), and for an existing link offers Open and Remove link; Escape returns to the text. A plain click on a link places the caret; Ctrl+click (Cmd+click on macOS) or Open calls `links.openLink`, which uses `openUrl` from `@tauri-apps/plugin-opener` `2.7.3` in the app (capability `opener:allow-open-url` scoped to `http://*`, `https://*` and `mailto:*`) and `window.open(url, "_blank", "noopener,noreferrer")` in the browser preview; the app window never navigates. `ReviewDigestPanel` shows "Formatting changed" on an `Edit` facet with `formatting_changed`, and the text once when only the formatting changed. `previewMock` stores blocks the same way, refuses invalid blocks with the app's messages, and its section 1.1 is formatted.
- **`BodyEditor` (Stage 6e Phase A, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]):** the section body is a TipTap `3.35.3` editor on ProseMirror in place of the `<textarea>`, still editing the plain `body` string through the unchanged `edit_node_body` command and the per-node edit queue in `App.tsx`. Each line is one paragraph (the string splits on `\n` and joins back losslessly; `plainBody.ts`). Local edits send the whole plain body; a body that changes outside the editor (a merged peer edit, a refresh) is applied as one minimal ProseMirror replace step (`Fragment.findDiffStart` / `findDiffEnd`) kept out of the undo history, so the caret stays and Undo only takes back the user's own typing. Paste inserts plain text, one paragraph per line, blank lines kept; copy writes one line break between lines. Find tints matches as decorations, and seeds its query from, and selects its match in, the editor through `bodyEditorRegistry.ts`; the right-click Edit menu runs the editor's own Undo, Redo, Cut, Copy, Paste and Select all (`buildBodyEditMenu`). The editable element keeps `id="node-body-editor"` with `role="textbox"`, `aria-multiline` and the `Node content` label. TipTap's injected stylesheet is off; the ProseMirror rules it needs are in `app.css`. TipTap and ProseMirror build as their own `editor` chunk. No IPC, `weft-core` or `src-tauri` change.
- **Live collaboration (Stage 6f, `FR-037`..`FR-046`, [[ADR-0011-Live-Collaboration-over-iroh]]):** `src/live/` holds the live layer. `liveStore.ts` is an external store (rooms, presence, notices, followed person) read through `useLive(selector, isEqual)`, so a component re-renders only when its slice changes (outline rows only when someone changes section or typing state). `useLiveSync` subscribes to `weft://live` and `weft://sync-applied`: a live change refreshes the open document's outline through `get_projected_tree` (one request at a time, refetched if a full refresh or a save raced it), the digest after 600 ms without changes and only in `Review`, and the document list after 1.5 s; an inbound on-demand sync reloads the workspace if that document is open. `presence.ts` sends this user's position at most every 50 ms, only for live documents. `BodyEditor` draws collaborators' carets and selections as ProseMirror decorations (never document content or undo history) and `TitleCarets` overlays the title; both fade 4 s after a collaborator's last move (`useIdleNow`). `LiveTitleControl` (title-bar avatars, count and people panel with path, round-trip time, Follow and queued edits), `OutlinePeers`, `FollowBanner`, `LiveNotices`, `InviteDialog` and `JoinLiveDialog` complete it; colours come from a hash of the Automerge actor, rendered with `oklch`. `NodeEditor` keeps the body the editor started from and sends it as `base`, applying a body from outside only when no save is in flight (`FR-044`). A `?live=demo` browser preview simulates two collaborators.
- **Split view (`2026-12-22`, `FR-047`, [[ADR-0012-Split-View-Panes]]):** `src/panes/` holds it. `layout.ts` is the split tree and its geometry, `workspace.ts` the state of every pane, `dropRegions.ts` where a drop lands; all three are pure functions without React. `App` keeps one `DocumentView` per document on screen, shared by the panes that show it, and one `PaneWorkspace`; `refreshWorkspace` reads what is on screen and applies pending pane changes together with it, so a pane never shows a document before its content is here. `PaneArea` places panes as flat, absolutely positioned siblings, so no change of layout remounts an editor, and moves dividers once per frame without React. `WorkspacePane` is memoized over stable actions (`useStableActions`): typing re-renders only the panes on that document. `usePaneCommands` holds what can be done to panes, for menus, shortcuts and drops alike: the same limits, focus and announcements. `usePaneDrag` and `PaneDropLayer` are the drag, rendered twice per drag (start and end) and otherwise moved through refs. The sidebar follows the focused pane. The layout is kept in `localStorage` (`weft.panes`) and checked on load. No CRDT, ordering or diff logic moved into the webview (`NFR-008`); `SilentMerge` has the same panes without digests (`NFR-012`).
- **Shell since the interface overhaul (`2026-12-22`):** there is no title bar. The sidebar's top row and the pane headers drag the window; `WindowControls` sit over the top right corner on Windows and Linux, and macOS keeps its native ones (`tauri.macos.conf.json`). The sidebar collapses to an icon rail. Settings and the user's name are at the sidebar's foot; the listen address moved to Settings and LAN Sync.
- **Home, change marks and window keys (`2026-12-22`, `FR-048`..`FR-052`):** presentation only; no IPC command was added.
  - `src/home/`: `HomePage` is what a pane shows without a document. `greeting.ts` chooses the line from the clock, `starters.ts` lists the section sets (created with the ordinary `add_node`), `recentDocuments.ts` keeps ids and times (`weft.recentDocuments`). The panes of the last session stay in `weft.panes` until a document is opened.
  - `sectionChanges.ts` turns a digest entry into what to mark; `BodyEditor` draws the ranges as ProseMirror decorations, outside the document and its undo history, and only while the body has the length the digest was computed for. `SectionChangesBar` is the key; `DigestEdit` lists the formatting changes. The ranges and the changes come from `weft-core` (`NFR-008`).
  - `ChargeButton` is the button that fills before it deletes. Cut-off text fades in CSS alone (`data-truncate`, `.cut-text`); `useCutOff` marks the title field, which CSS cannot.
  - `useAppWindow` holds the window's state and commands, full screen included (capabilities `core:window:allow-is-fullscreen` and `allow-set-fullscreen`). `browserKeys.ts` keeps the webview's shortcuts from acting where the setting does not reach: both Tauri configurations set `browserAcceleratorKeys: false` (Windows) and `devtools: false`.
  - `shortcuts.ts` names every key once and `shortcutList.ts` puts them in words, for menus, tooltips, `aria-keyshortcuts` and the Keyboard shortcuts page (`ShortcutsSettings`, `Keycaps`).
