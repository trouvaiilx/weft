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

export interface ProjectedNode {
  id: NodeId;
  parent_id: NodeId | null;
  raw_parent_id: NodeId | null;
  order_key: string;
  title: string;
  body: string;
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
