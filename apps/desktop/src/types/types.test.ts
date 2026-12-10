import { describe, expect, it } from "vitest";
import type {
  DiscoveredPeer,
  IpcError,
  ProjectionAnomaly,
  RationaleStatus,
  ReviewState,
  SemanticFacet,
  StudyMode,
  WorkspaceSnapshot,
} from "./ipc";

describe("weft-core and weft-sync serde JSON shapes", () => {
  it("matches externally tagged ReviewState variants", () => {
    const reviewed: ReviewState = JSON.parse('"Reviewed"');
    const synced: ReviewState = JSON.parse('"Synced"');
    const unreviewed: ReviewState = JSON.parse(
      '{"Unreviewed":{"unreviewed_change_count":3}}'
    );

    expect(reviewed).toBe("Reviewed");
    expect(synced).toBe("Synced");
    expect(unreviewed).toEqual({ Unreviewed: { unreviewed_change_count: 3 } });
  });

  it("matches externally tagged ProjectionAnomaly, SemanticFacet, and RationaleStatus variants", () => {
    const anomalies: ProjectionAnomaly[] = JSON.parse(
      JSON.stringify([
        {
          CycleBroken: {
            node_id: "00000000-0000-4000-8000-000000000001",
            broken_parent_id: "00000000-0000-4000-8000-000000000002",
            reassigned_parent_id: null,
          },
        },
        {
          ChildRescued: {
            child_id: "00000000-0000-4000-8000-000000000003",
            deleted_parent_id: "00000000-0000-4000-8000-000000000004",
            rescued_parent_id: "00000000-0000-4000-8000-000000000001",
          },
        },
      ])
    );

    const facets: SemanticFacet[] = JSON.parse(
      JSON.stringify([
        "Add",
        "Delete",
        { Rename: { old_title: "Before", new_title: "After" } },
        { Edit: { before_excerpt: "old", after_excerpt: "new" } },
        {
          Move: {
            old_path: ["Root"],
            new_path: ["Section", "Child"],
            old_parent: "00000000-0000-4000-8000-000000000001",
            new_parent: null,
          },
        },
        {
          Rescued: {
            deleted_parent_id: "00000000-0000-4000-8000-000000000004",
            rescued_parent_id: "00000000-0000-4000-8000-000000000001",
          },
        },
        {
          CycleResolved: {
            broken_parent_id: "00000000-0000-4000-8000-000000000002",
            reassigned_parent_id: null,
          },
        },
      ])
    );

    const rationales: RationaleStatus[] = JSON.parse(
      JSON.stringify([
        {
          Provided: {
            checkpoint_id: "00000000-0000-4000-8000-000000000005",
            note: "Clarified edge case",
            author: {
              actor_id_hex: "abcd1234",
              short_id: "abcd12",
              display_label: "Alice",
              is_unknown_actor: false,
              latest_timestamp_ms: 1700000005000,
            },
            created_at_ms: 1700000006000,
          },
        },
        "NotProvided",
      ])
    );

    expect(anomalies).toHaveLength(2);
    expect(facets).toHaveLength(7);
    expect(rationales[1]).toBe("NotProvided");
  });

  it("matches WorkspaceSnapshot, StudyMode, DiscoveredPeer, and IpcError payloads", () => {
    const mode: StudyMode = "Review";
    const snapshot: WorkspaceSnapshot = {
      local_profile: {
        local_user_id: "00000000-0000-4000-8000-000000000010",
        actor_id_hex: "01020304",
        display_name: "Alice",
        updated_at_ms: 1700000000000,
      },
      active_doc_id: null,
      projected_tree: null,
      review_digest: null,
      checkpoint_baseline_heads: null,
      study_mode: mode,
      local_listen_addr: "0.0.0.0:45123",
      mdns_enabled: false,
    };
    const peer: DiscoveredPeer = {
      instance_name: "Bob Laptop",
      address: { host: "192.168.1.24", port: 45124 },
    };
    const err: IpcError = {
      code: "InvalidHeads",
      message: "invalid heads: malformed hex",
      recoverable: true,
    };

    expect(snapshot.study_mode).toBe("Review");
    expect(peer.address.port).toBe(45124);
    expect(err.recoverable).toBe(true);
  });
});
