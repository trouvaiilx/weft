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
export type ParentKind = "unordered-list-item" | "ordered-list-item" | "blockquote";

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

export interface DiffEntry {
  node_id: NodeId;
  display_title: string;
  is_tombstoned: boolean;
  current_path: string[];
  facets: SemanticFacet[];
  contributors: ContributorInfo[];
  is_compound_or_conflict: boolean;
  rationales: RationaleStatus[];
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

export interface WorkspaceSnapshot {
  local_profile: LocalProfile | null;
  active_doc_id: DocumentId | null;
  projected_tree: ProjectedTree | null;
  review_digest: DiffDigest | null;
  checkpoint_baseline_heads: string[] | null;
  study_mode: StudyMode;
  local_listen_addr: string;
  mdns_enabled: boolean;
}

export interface IpcError {
  code: string;
  message: string;
  recoverable: boolean;
}
