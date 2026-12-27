use std::collections::BTreeMap;
use std::fmt;

use automerge::ChangeHash;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stable unique identifier for a collaborative hierarchical document (`FR-004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DocumentId(pub Uuid);

impl DocumentId {
    /// Generates a new random `DocumentId`.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for DocumentId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Stable immutable identifier for a hierarchical node across renames, edits, moves,
/// and tombstoning (`FR-005`..`FR-010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub Uuid);

impl NodeId {
    /// Generates a new random `NodeId`.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Persistent installation-scoped local user identifier (`ADR-0006`, `FR-024`),
/// scoping private `last_seen_heads` checkpoints outside shared CRDT state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LocalUserId(pub Uuid);

impl LocalUserId {
    /// Generates a new random `LocalUserId`.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for LocalUserId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for LocalUserId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for an optional author rationale checkpoint (`FR-026`, `ADR-0004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CheckpointId(pub Uuid);

impl CheckpointId {
    /// Generates a new random `CheckpointId`.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for CheckpointId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CheckpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Persisted author rationale checkpoint metadata stored under root `checkpoints` (`FR-026`, `ADR-0004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointRecord {
    /// Unique identifier for this rationale checkpoint.
    pub id: CheckpointId,
    /// Lowercase hex-encoded Automerge `ActorId` of the author.
    pub author_actor: String,
    /// Frontier marking the start of the annotated batch.
    pub start_heads: Vec<ChangeHash>,
    /// Frontier marking the end of the annotated batch.
    pub end_heads: Vec<ChangeHash>,
    /// Non-empty trimmed author rationale note.
    pub note: String,
    /// Authoritative client Unix epoch milliseconds (`ASM-02`).
    pub created_at_ms: i64,
}

/// Local installation identity pairing `LocalUserId` with a self-asserted `display_name`
/// and Automerge `ActorId` hex encoding (`FR-015`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalProfile {
    /// Persistent installation-scoped local user identifier.
    pub local_user_id: LocalUserId,
    /// Lowercase hex-encoded Automerge `ActorId`.
    pub actor_id_hex: String,
    /// Self-asserted local display name.
    pub display_name: String,
    /// Client Unix epoch milliseconds of the latest profile update.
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
    Unreviewed {
        /// Number of unreviewed remote or multi-author changes since `last_seen_heads`.
        unreviewed_change_count: usize,
    },
    /// Initial document state or newly joined snapshot before edits arrive (`FR-024`).
    Synced,
}

/// Summary metadata for workspace document listing (`FR-002`, `FR-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentSummary {
    /// Unique identifier of the document.
    pub doc_id: DocumentId,
    /// Document-level display title.
    pub title: String,
    /// Hex-encoded current committed heads of the document.
    pub current_heads: Vec<String>,
    /// Hex-encoded personal `last_seen_heads` if initialized.
    pub last_seen_heads: Option<Vec<String>>,
    /// Derived catch-up review lifecycle state.
    pub review_state: ReviewState,
    /// Whether the document is marked shared in the active LAN session.
    pub shared_for_session: bool,
}

/// A single live node inside a deterministic tree projection (`FR-003`, `NFR-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedNode {
    /// Immutable node identifier.
    pub id: NodeId,
    /// Projected parent in the cycle-free, child-rescued tree (`None` means root).
    pub parent_id: Option<NodeId>,
    /// Raw CRDT `parent_id` prior to cycle breaking or deleted-parent rescue.
    pub raw_parent_id: Option<NodeId>,
    /// Base-62 fractional ordering key among siblings.
    pub order_key: String,
    /// Plain-text node heading.
    pub title: String,
    /// Plain text of the node body. For a rich body (Stage 6e, `ADR-0010`), its block texts
    /// joined with `\n`, so find, excerpts and evaluation read every body the same way.
    pub body: String,
    /// The body's blocks when it is a rich body; `None` for a plain body (`FR-035`).
    #[serde(default)]
    pub body_blocks: Option<Vec<BodyBlock>>,
    /// Deterministically sorted child `NodeId`s (`(order_key, NodeId)`).
    pub children: Vec<NodeId>,
    /// True if projected upward because a CRDT ancestor was tombstoned (`FR-023`).
    pub rescued: bool,
    /// True if a concurrent move cycle forced deterministic edge breaking (`FR-022`).
    pub cycle_broken: bool,
}

/// Block types of a rich section body, named as Automerge's block markers name them (`ADR-0010` §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockType {
    /// A paragraph.
    #[serde(rename = "paragraph")]
    Paragraph,
    /// A heading; `BodyBlock::level` holds `1..=3`.
    #[serde(rename = "heading")]
    Heading,
    /// An item of a bulleted list.
    #[serde(rename = "unordered-list-item")]
    UnorderedListItem,
    /// An item of a numbered list.
    #[serde(rename = "ordered-list-item")]
    OrderedListItem,
}

/// A container enclosing a block: a list item it continues or nests in, a quote, or a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ParentKind {
    /// Inside an item of a bulleted list.
    #[serde(rename = "unordered-list-item")]
    UnorderedListItem,
    /// Inside an item of a numbered list.
    #[serde(rename = "ordered-list-item")]
    OrderedListItem,
    /// Inside a quote.
    #[serde(rename = "blockquote")]
    Blockquote,
    /// Inside a cell of a table. Always outermost, as a table is in nothing else.
    #[serde(rename = "table-cell")]
    TableCell,
    /// Inside a header cell of a table. Always outermost.
    #[serde(rename = "table-header")]
    TableHeader,
}

impl ParentKind {
    /// True for a cell of a table, header cells included.
    pub fn is_cell(self) -> bool {
        matches!(self, Self::TableCell | Self::TableHeader)
    }
}

/// What the first block of a table cell begins. A table is stored as its cells in reading order,
/// so this is all that says where its rows are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellStart {
    /// A new table, with its first row and cell.
    Table,
    /// A new row, with its first cell.
    Row,
    /// The next cell of the row.
    Cell,
}

/// Inline formats on a run of text in a rich body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InlineMarks {
    /// Bold.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    /// Italic.
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    /// Strikethrough.
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    /// Inline code.
    #[serde(default, skip_serializing_if = "is_false")]
    pub code: bool,
    /// Link target (`http`, `https` or `mailto`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

impl InlineMarks {
    /// True when the run carries no format.
    pub fn is_empty(&self) -> bool {
        !self.bold && !self.italic && !self.strike && !self.code && self.link.is_none()
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A run of text with one set of inline formats. `\n` inside it is a hard line break.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InlineSpan {
    /// The text of the run.
    pub text: String,
    /// Its formats.
    #[serde(default)]
    pub marks: InlineMarks,
}

/// One block of a rich section body (`FR-035`, `ADR-0010` §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyBlock {
    /// What kind of block this is.
    #[serde(rename = "type")]
    pub block_type: BlockType,
    /// Heading level `1..=3`; `None` for every other type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Enclosing containers, outermost first (at most six).
    #[serde(default)]
    pub parents: Vec<ParentKind>,
    /// What this block begins in a table; `None` for a block that goes on in the same cell, and
    /// for every block outside a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<CellStart>,
    /// Inline content, in order.
    #[serde(default)]
    pub spans: Vec<InlineSpan>,
}

impl BodyBlock {
    /// The block's plain text: its runs, concatenated.
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /// The table cell the block is in, if it is in one.
    pub fn cell(&self) -> Option<ParentKind> {
        self.parents.first().copied().filter(|kind| kind.is_cell())
    }
}

/// Preserved metadata for a tombstoned (`deleted = true`) node (`FR-008`, `FR-029`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TombstoneRecord {
    /// Immutable node identifier.
    pub id: NodeId,
    /// Last recorded CRDT `parent_id` before or at tombstoning.
    pub last_parent_id: Option<NodeId>,
    /// Preserved node title.
    pub title: String,
    /// Preserved node body.
    pub body: String,
}

/// Explicit structural anomaly surfaced when concurrent moves or deletes collide (`FR-022`, `FR-023`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionAnomaly {
    /// Deterministic Lamport-tiebroken edge cut resolving a concurrent move cycle (`FR-022`).
    CycleBroken {
        /// Node whose parent edge was broken.
        node_id: NodeId,
        /// Original parent edge that formed the cycle.
        broken_parent_id: NodeId,
        /// Reassigned parent after breaking the cycle (`None` means root).
        reassigned_parent_id: Option<NodeId>,
    },
    /// Upward promotion of a live node whose CRDT ancestor was tombstoned (`FR-023`).
    ChildRescued {
        /// Live child node rescued upward.
        child_id: NodeId,
        /// Tombstoned immediate CRDT parent.
        deleted_parent_id: NodeId,
        /// Nearest live ancestor (or `None` for root) receiving the child.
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
    /// Deterministically ordered top-level root `NodeId`s.
    pub roots: Vec<NodeId>,
    /// Map of all live projected nodes keyed by `NodeId`.
    pub nodes: BTreeMap<NodeId, ProjectedNode>,
    /// Map of all tombstoned nodes keyed by `NodeId`.
    pub tombstones: BTreeMap<NodeId, TombstoneRecord>,
    /// Explicit structural anomalies resolved during projection.
    pub anomalies: Vec<ProjectionAnomaly>,
}

/// How a block is shown, apart from its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockFormat {
    /// What kind of block it is.
    #[serde(rename = "type")]
    pub block_type: BlockType,
    /// Heading level `1..=3`; `None` for every other type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Enclosing containers, outermost first.
    #[serde(default)]
    pub parents: Vec<ParentKind>,
}

/// A block that became another kind, or moved in or out of a list or quote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockFormatChange {
    /// How it was shown at the start of the diff window.
    pub from: BlockFormat,
    /// How it is shown at the target snapshot.
    pub to: BlockFormat,
}

/// Which ends of an excerpt leave text out. An excerpt marks them with `...` as well, which
/// alone could be the author's own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcerptCut {
    /// Text before the excerpt was left out.
    pub start: bool,
    /// Text after the excerpt was left out.
    pub end: bool,
}

impl ExcerptCut {
    /// Nothing was left out.
    pub fn is_whole(&self) -> bool {
        !self.start && !self.end
    }
}

/// One formatting change to text that was there before and after the diff window (`FR-036`):
/// to its inline formats, or to the block around it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatChange {
    /// The text it applies to, or the start of it; blocks changed alike are on their own lines.
    pub text: String,
    /// The text goes on after what is given.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// Inline formats the text gained. A link with a new target is both here and in `removed`.
    #[serde(default)]
    pub added: InlineMarks,
    /// Inline formats the text lost.
    #[serde(default)]
    pub removed: InlineMarks,
    /// The change to the block around the text, if it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<BlockFormatChange>,
}

/// What a [`ChangedRange`] marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    /// New text.
    Text,
    /// Text that was there before, formatted differently.
    Format,
    /// The place text was removed from: an empty range.
    Removed,
}

/// Part of a body that changed in the diff window, for showing it in the text (`FR-029`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedRange {
    /// Start in the plain body at the target snapshot, in UTF-16 code units.
    pub start: u32,
    /// End, exclusive.
    pub end: u32,
    /// What changed there.
    pub kind: ChangeKind,
}

/// What two or more people did to the same words (`FR-053`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClashKind {
    /// Everyone made the same change, and it was merged in more than once.
    Same,
    /// They wrote different numbers.
    Number,
    /// They used different punctuation.
    Punctuation,
    /// They wrote different words.
    Wording,
    /// One took the words out and another changed them.
    Removed,
    /// A "not" came or went in a sentence someone else changed too, so each change may be right
    /// and the sentence still wrong.
    Meaning,
}

/// What one person, or several who agreed, made of the words in a [`TextClash`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClashVersion {
    /// Their words. Empty when they took them out.
    pub text: String,
    /// Who wrote it.
    pub contributors: Vec<ContributorInfo>,
    /// True when it is this user's own version.
    pub is_own: bool,
}

/// Words that two or more people changed without seeing each other's change (`FR-053`,
/// `ADR-0013`). Automerge keeps every character of every version, so what it makes of them can
/// be something nobody wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextClash {
    /// Names this clash while it lasts; the same on every computer.
    pub id: String,
    /// What kind of clash it is.
    pub kind: ClashKind,
    /// The words before anyone changed them. Empty when they are new.
    pub before: String,
    /// What the section says there now.
    pub now: String,
    /// The versions to choose from, by text.
    pub versions: Vec<ClashVersion>,
    /// Every version together, when they can stand together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both: Option<String>,
}

/// Which version of a [`TextClash`] to keep (`FR-054`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClashChoice {
    /// The version at this index.
    Version(usize),
    /// [`TextClash::both`].
    Both,
}

/// Semantic operation facet detected between `last_seen_heads` and `target_heads` (`FR-027`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SemanticFacet {
    /// Node was newly created in the diff window.
    Add,
    /// Node was tombstoned in the diff window.
    Delete,
    /// Node title changed (or experienced an LWW-overridden concurrent title write).
    Rename {
        /// Title at the start of the diff window.
        old_title: String,
        /// Title at the target snapshot (or concurrent title write).
        new_title: String,
    },
    /// Node body changed in the diff window.
    Edit {
        /// Excerpt of body before the diff window.
        before_excerpt: String,
        /// Excerpt of body after the diff window.
        after_excerpt: String,
        /// True when text present before and after the window is formatted differently
        /// (other marks, or another block type, level or nesting) (`FR-036`, Stage 6e).
        #[serde(default)]
        formatting_changed: bool,
        /// Which ends of `before_excerpt` leave text out.
        #[serde(default, skip_serializing_if = "ExcerptCut::is_whole")]
        before_cut: ExcerptCut,
        /// Which ends of `after_excerpt` leave text out.
        #[serde(default, skip_serializing_if = "ExcerptCut::is_whole")]
        after_cut: ExcerptCut,
        /// Those formatting changes, in the order of the text.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        format_changes: Vec<FormatChange>,
        /// Where the body differs from before the window.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        changed_ranges: Vec<ChangedRange>,
        /// Length in UTF-16 code units of the body `changed_ranges` point into, so they are
        /// not shown in a body that has moved on.
        #[serde(default)]
        body_length: u32,
    },
    /// Node parent or sibling position changed in the diff window.
    Move {
        /// Human-readable title path before the move.
        old_path: Vec<String>,
        /// Human-readable title path after the move.
        new_path: Vec<String>,
        /// Parent `NodeId` before the move (`None` means root).
        old_parent: Option<NodeId>,
        /// Parent `NodeId` after the move (`None` means root).
        new_parent: Option<NodeId>,
    },
    /// Node was rescued upward due to concurrent ancestor deletion (`FR-023`).
    Rescued {
        /// Tombstoned parent `NodeId`.
        deleted_parent_id: NodeId,
        /// Rescued target parent `NodeId` (`None` means root).
        rescued_parent_id: Option<NodeId>,
    },
    /// Node participated in a concurrent move cycle broken deterministically (`FR-022`).
    CycleResolved {
        /// Broken parent edge `NodeId`.
        broken_parent_id: NodeId,
        /// Reassigned parent `NodeId` (`None` means root).
        reassigned_parent_id: Option<NodeId>,
    },
}

/// Honest contributor attribution derived from Automerge history and `actors` (`FR-028`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributorInfo {
    /// Lowercase hex-encoded Automerge `ActorId`.
    pub actor_id_hex: String,
    /// Short prefix of `actor_id_hex` used for disambiguation and fallback labels.
    pub short_id: String,
    /// Resolved `display_name` (disambiguated on collision) or `"Unknown actor (<short-id>)"`.
    pub display_label: String,
    /// True when no entry exists in the document's `actors` directory.
    pub is_unknown_actor: bool,
    /// Latest commit timestamp in milliseconds observed for this actor in the window.
    pub latest_timestamp_ms: Option<i64>,
}

/// Explicit rationale note state—never fabricated when absent (`FR-026`, `FR-028`, `NFR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RationaleStatus {
    /// Explicit author-supplied rationale checkpoint intersecting the node's changes.
    Provided {
        /// Identifier of the matching checkpoint.
        checkpoint_id: CheckpointId,
        /// Author-supplied rationale note text.
        note: String,
        /// Attributed author of the checkpoint.
        author: ContributorInfo,
        /// Client Unix epoch milliseconds when the checkpoint was created.
        created_at_ms: i64,
    },
    /// Rendered to users explicitly as `"No rationale note provided"`.
    NotProvided,
}

/// Attributed semantic diff entry for a single affected node (`FR-027`..`FR-029`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    /// Affected node identifier.
    pub node_id: NodeId,
    /// Best human-readable title for this node.
    pub display_title: String,
    /// True if the node is tombstoned at `target_heads`.
    pub is_tombstoned: bool,
    /// Path of titles to this node at `target_heads`.
    pub current_path: Vec<String>,
    /// Detected semantic facets for this node in the review window.
    pub facets: Vec<SemanticFacet>,
    /// Distinct attributed contributors touching this node in the review window.
    pub contributors: Vec<ContributorInfo>,
    /// True when multiple operations or multiple authors touch this node (`FR-028`).
    pub is_compound_or_conflict: bool,
    /// Explicit rationale statuses matching changes on this node.
    pub rationales: Vec<RationaleStatus>,
    /// Words in the body that several people changed at once and nobody has settled (`FR-053`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clashes: Vec<TextClash>,
}

/// Document-level rename reported by the review digest (`FR-033`, `ADR-0009` §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentRenameEntry {
    /// Document title at `last_seen_heads`.
    pub old_title: String,
    /// Document title at `target_heads`, or the intermediate title of a rename that was
    /// reverted inside the window.
    pub new_title: String,
    /// Distinct attributed authors of title writes in the review window.
    pub contributors: Vec<ContributorInfo>,
    /// True when several authors renamed the document, concurrent titles exist at
    /// `target_heads`, or a rename was reverted inside the window.
    pub is_conflict: bool,
    /// Explicit rationale statuses matching the title writes.
    pub rationales: Vec<RationaleStatus>,
}

/// Snapshot-locked attributed review digest between `last_seen_heads` and `target_heads` (`FR-027`..`FR-030`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffDigest {
    /// Target document identifier.
    pub doc_id: DocumentId,
    /// Hex-encoded starting frontier (`last_seen_heads`).
    pub from_heads: Vec<String>,
    /// Exact snapshot frozen for this digest; passed back into `mark_reviewed` (`FR-030`).
    pub target_heads: Vec<String>,
    /// Count of nodes touched exclusively by solo local edits and omitted from review (`FR-025`).
    pub solo_local_nodes_excluded: usize,
    /// Ordered semantic diff entries for nodes requiring review.
    pub entries: Vec<DiffEntry>,
    /// Document title change requiring review, if any (`FR-033`).
    #[serde(default)]
    pub document_rename: Option<DocumentRenameEntry>,
}

impl DiffDigest {
    /// Number of review items: one per section entry plus one for a document rename.
    pub fn review_item_count(&self) -> usize {
        self.entries.len() + usize::from(self.document_rename.is_some())
    }

    /// True when the digest has nothing to review.
    pub fn is_empty(&self) -> bool {
        self.review_item_count() == 0
    }
}

/// Lightweight document entry advertised during LAN session catalog exchange (`FR-018`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedDocSummary {
    /// Document identifier.
    pub doc_id: DocumentId,
    /// Document title.
    pub title: String,
    /// Number of current Automerge heads.
    pub head_count: usize,
}

/// Explicit LAN peer network address (`IP:port` baseline or resolved mDNS target, `FR-016`, `FR-017`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeerAddress {
    /// IP literal or hostname.
    pub host: String,
    /// TCP port number.
    pub port: u16,
}

/// Outcome metrics returned after an on-demand Automerge `sync::State` session (`FR-019`, `FR-020`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSessionOutcome {
    /// Synchronized document identifier.
    pub doc_id: DocumentId,
    /// Number of sync message rounds completed.
    pub rounds_completed: usize,
    /// Total encoded sync bytes sent during the session.
    pub bytes_sent: usize,
    /// Total encoded sync bytes received during the session.
    pub bytes_received: usize,
    /// True if both sides converged cleanly.
    pub converged: bool,
    /// Hex-encoded `heads` returned by `SyncRoundHandler::finalize`.
    pub new_heads: Vec<String>,
}
