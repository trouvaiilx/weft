export type DocumentId = string;
export type NodeId = string;
export type LocalUserId = string;
export type CheckpointId = string;

export interface LocalProfile {
  local_user_id: LocalUserId;
  actor_id_hex: string;
  display_name: string;
  updated_at_ms: number;
}

export type ReviewState =
  | "Reviewed"
  | { Unreviewed: { unreviewed_change_count: number } }
  | "Synced";

/** A document that was opened from a `.weft` file. */
export interface OpenedDocument {
  doc_id: DocumentId;
  /** It was here before: this is that copy, and nothing in the file went into it. */
  already_here: boolean;
}

/** What became of the files someone opened with Weft from their file manager. */
export interface OpenedFiles {
  opened: OpenedDocument[];
  failed: { name: string; message: string }[];
}

/** Whether this copy of Weft installs updates itself, only finds them, or neither. */
export type UpdateWay = "install" | "download" | "none";

/** How much of an update is here, in bytes. */
export interface UpdateProgress {
  received: number;
  total: number | null;
}

export interface DocumentSummary {
  doc_id: DocumentId;
  title: string;
  current_heads: string[];
  last_seen_heads: string[] | null;
  review_state: ReviewState;
  shared_for_session: boolean;
}

/** A block's own type in a rich body (Stage 6e, `ADR-0010` §2). */
export type BlockType = "paragraph" | "heading" | "unordered-list-item" | "ordered-list-item";

/** A container a block sits in, outermost first. */
export type ParentKind =
  | "unordered-list-item"
  | "ordered-list-item"
  | "blockquote"
  | "table-cell"
  | "table-header";

/** What the first block of a table cell begins. */
export type CellStart = "table" | "row" | "cell";

/** Inline formats of a run; absent keys are off. */
export interface InlineMarks {
  bold?: boolean;
  italic?: boolean;
  strike?: boolean;
  code?: boolean;
  /** Link target: an http, https or mailto address. */
  link?: string;
}

export interface InlineSpan {
  text: string;
  marks: InlineMarks;
}

export interface BodyBlock {
  type: BlockType;
  /** 1..=3 for a heading; absent otherwise. */
  level?: number;
  parents: ParentKind[];
  /** What this block begins in a table; absent for one that goes on in the same cell. */
  starts?: CellStart;
  spans: InlineSpan[];
}

export interface ProjectedNode {
  id: NodeId;
  parent_id: NodeId | null;
  raw_parent_id: NodeId | null;
  order_key: string;
  title: string;
  /** Plain text; for a rich body, its block texts joined with "\n". */
  body: string;
  /** The body's blocks once someone has formatted it; null or absent for a plain body. */
  body_blocks?: BodyBlock[] | null;
  children: NodeId[];
  rescued: boolean;
  cycle_broken: boolean;
}

export interface TombstoneRecord {
  id: NodeId;
  last_parent_id: NodeId | null;
  title: string;
  body: string;
}

export type ProjectionAnomaly =
  | {
      CycleBroken: {
        node_id: NodeId;
        broken_parent_id: NodeId;
        reassigned_parent_id: NodeId | null;
      };
    }
  | {
      ChildRescued: {
        child_id: NodeId;
        deleted_parent_id: NodeId;
        rescued_parent_id: NodeId | null;
      };
    };

export interface ProjectedTree {
  heads: string[];
  has_uncommitted_ops: boolean;
  roots: NodeId[];
  nodes: Record<NodeId, ProjectedNode>;
  tombstones: Record<NodeId, TombstoneRecord>;
  anomalies: ProjectionAnomaly[];
}

/** How a block is shown, apart from its text. */
export type BlockFormat = Pick<BodyBlock, "type" | "level" | "parents">;

/** Which ends of an excerpt leave text out; the excerpt has "..." there. */
export interface ExcerptCut {
  start: boolean;
  end: boolean;
}

/** One formatting change to text that was there before (`FR-036`): its inline formats, or its block. */
export interface FormatChange {
  /** The text it applies to, or the start of it; blocks changed alike are on their own lines. */
  text: string;
  /** The text goes on after what is given. */
  cut?: boolean;
  /** A link with a new target is in both. */
  added: InlineMarks;
  removed: InlineMarks;
  block?: { from: BlockFormat; to: BlockFormat };
}

/** Part of a body that changed, in offsets of the plain body. `removed` is an empty range. */
export interface ChangedRange {
  start: number;
  end: number;
  kind: "text" | "format" | "removed";
}

export type SemanticFacet =
  | "Add"
  | "Delete"
  | {
      Rename: {
        old_title: string;
        new_title: string;
      };
    }
  | {
      Edit: {
        before_excerpt: string;
        after_excerpt: string;
        /** Text present before and after is formatted differently (Stage 6e, `FR-036`). */
        formatting_changed?: boolean;
        before_cut?: ExcerptCut;
        after_cut?: ExcerptCut;
        /** Those formatting changes, in the order of the text. */
        format_changes?: FormatChange[];
        /** Where the body differs from before; for a body of `body_length` only. */
        changed_ranges?: ChangedRange[];
        body_length?: number;
      };
    }
  | {
      Move: {
        old_path: string[];
        new_path: string[];
        old_parent: NodeId | null;
        new_parent: NodeId | null;
      };
    }
  | {
      Rescued: {
        deleted_parent_id: NodeId;
        rescued_parent_id: NodeId | null;
      };
    }
  | {
      CycleResolved: {
        broken_parent_id: NodeId;
        reassigned_parent_id: NodeId | null;
      };
    };

export interface ContributorInfo {
  actor_id_hex: string;
  short_id: string;
  display_label: string;
  is_unknown_actor: boolean;
  latest_timestamp_ms: number | null;
}

export type RationaleStatus =
  | {
      Provided: {
        checkpoint_id: CheckpointId;
        note: string;
        author: ContributorInfo;
        created_at_ms: number;
      };
    }
  | "NotProvided";

/** What two or more people did to the same words (`FR-053`). */
export type ClashKind =
  | "same"
  | "number"
  | "punctuation"
  | "wording"
  | "removed"
  | "meaning";

/** What one person, or several who agreed, made of the words in a clash. */
export interface ClashVersion {
  /** Empty when they took the words out. */
  text: string;
  contributors: ContributorInfo[];
  is_own: boolean;
}

/** Words that several people changed without seeing each other's change (`FR-053`). */
export interface TextClash {
  id: string;
  kind: ClashKind;
  before: string;
  now: string;
  versions: ClashVersion[];
  /** Every version together, when they can stand together. */
  both?: string;
}

/** Which version of a clash to keep (`FR-054`): one by its index, or all of them. */
export type ClashChoice = { Version: number } | "Both";

export interface DiffEntry {
  node_id: NodeId;
  display_title: string;
  is_tombstoned: boolean;
  current_path: string[];
  facets: SemanticFacet[];
  contributors: ContributorInfo[];
  is_compound_or_conflict: boolean;
  rationales: RationaleStatus[];
  /** Absent when no words clash. */
  clashes?: TextClash[];
}

/** Document title change awaiting review (Stage 6d, `FR-033`). */
export interface DocumentRenameEntry {
  old_title: string;
  new_title: string;
  contributors: ContributorInfo[];
  is_conflict: boolean;
  rationales: RationaleStatus[];
}

export interface DiffDigest {
  doc_id: DocumentId;
  from_heads: string[];
  target_heads: string[];
  solo_local_nodes_excluded: number;
  entries: DiffEntry[];
  /** `null` (or absent in older fixtures) when the window holds no reviewable document rename. */
  document_rename?: DocumentRenameEntry | null;
}

export interface SharedDocSummary {
  doc_id: DocumentId;
  title: string;
  head_count: number;
}

export interface PeerAddress {
  host: string;
  port: number;
}

export interface DiscoveredPeer {
  instance_name: string;
  address: PeerAddress;
}

export interface SyncSessionOutcome {
  doc_id: DocumentId;
  rounds_completed: number;
  bytes_sent: number;
  bytes_received: number;
  converged: boolean;
  new_heads: string[];
}

export type StudyMode = "Review" | "SilentMerge";

/** One open document as an editor pane shows it (`get_document_view`). */
export interface DocumentView {
  projected_tree: ProjectedTree;
  review_digest: DiffDigest | null;
  checkpoint_baseline_heads: string[] | null;
}

export interface WorkspaceSnapshot {
  local_profile: LocalProfile | null;
  active_doc_id: DocumentId | null;
  projected_tree: ProjectedTree | null;
  review_digest: DiffDigest | null;
  checkpoint_baseline_heads: string[] | null;
  study_mode: StudyMode;
  /** Where peers reach LAN Sync here; null until something has been shared. */
  local_listen_addr: string | null;
  mdns_enabled: boolean;
}

export interface IpcError {
  code: string;
  message: string;
  recoverable: boolean;
}

// ---- Live collaboration (Stage 6f, `FR-037`..`FR-046`, `ADR-0011`) ----

/** Which part of a section a caret is in. */
export type PresenceField = "title" | "body";

/**
 * Where this user is, sent to the room. Offsets are UTF-16 code units into the
 * title, or into the body's plain text (blocks joined with "\n").
 */
export interface PresenceUpdate {
  node_id: NodeId | null;
  field: PresenceField | null;
  anchor: number | null;
  head: number | null;
  typing: boolean;
}

/** Another person's caret and selection, already mapped onto this copy. */
export interface PeerPresence {
  peer_id: string;
  /** Self-asserted display name. */
  name: string;
  /** Automerge actor, for a stable colour. */
  actor_hex: string;
  node_id: NodeId | null;
  field: PresenceField | null;
  anchor: number | null;
  head: number | null;
  typing: boolean;
  /** When this person last moved or typed (local clock, epoch ms). */
  active_at_ms: number;
}

/** How a collaborator is reached: on the LAN, directly over the internet, through a relay. */
export type PathKind = "connecting" | "lan" | "direct" | "relay";

export interface MemberStatus {
  peer_id: string;
  name: string;
  actor_hex: string;
  path: PathKind;
  rtt_ms: number | null;
}

export interface RoomStatus {
  doc_id: DocumentId;
  title: string;
  members: MemberStatus[];
  /** This computer's edits no collaborator has confirmed yet. */
  queued_changes: number;
  /** True until a join's first catch-up finishes. */
  joining: boolean;
  /** Who gave this computer the code, when it joined someone else's live document. */
  invited_by: string | null;
  /** People met here before who are not live now; they reconnect by themselves. */
  away: number;
}

export interface LiveOverview {
  /** This computer's live id; null until something was put live or joined. */
  endpoint_id: string | null;
  rooms: RoomStatus[];
}

/**
 * How a document went live: a new session, the one started here earlier,
 * someone else's with the code they gave, or not at all because that code no
 * longer works.
 */
export type LiveStart = "new" | "resumed" | "rejoined" | "expired";

export interface LiveSession {
  doc_id: DocumentId;
  /** null when `start` is "expired": nothing went live. */
  invite: string | null;
  start: LiveStart;
  /** Who gave this computer the code, if it was given one. */
  invited_by: string | null;
  /** People met in this session before, who are being reconnected. */
  people: number;
}

export interface InvitePreview {
  doc_id: DocumentId;
  title: string;
  inviter_name: string;
  already_here: boolean;
}

export type ActivityKind =
  | { kind: "joined" }
  /** Stopped live or closed Weft. */
  | { kind: "left" }
  /** The connection broke; Weft keeps trying. */
  | { kind: "lost" }
  /** Uses a new invite code now, so is no longer reachable with this one. */
  | { kind: "code_changed" }
  | { kind: "checkpoint"; note: string };

/** What the live engine tells the app (`weft://live`). */
export type LiveEvent =
  | { type: "doc_changed"; doc_id: DocumentId; heads: string[] }
  | { type: "joined"; doc_id: DocumentId }
  | { type: "presence"; doc_id: DocumentId; peers: PeerPresence[] }
  | ({ type: "status" } & RoomStatus)
  | { type: "closed"; doc_id: DocumentId }
  /** The code `name` gave this computer no longer works; "closed" follows. */
  | { type: "code_expired"; doc_id: DocumentId; title: string; name: string }
  | {
      type: "activity";
      doc_id: DocumentId;
      peer_id: string;
      name: string;
      actor_hex: string;
      activity: ActivityKind;
      at_ms: number;
    };
