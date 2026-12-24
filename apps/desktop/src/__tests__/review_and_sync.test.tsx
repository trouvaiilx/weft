import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setBodyText } from "../test/bodyEditor";
import type {
  BodyBlock,
  DiffDigest,
  DiscoveredPeer,
  DocumentSummary,
  ProjectedTree,
  SharedDocSummary,
  StudyMode,
  SyncSessionOutcome,
  WorkspaceSnapshot,
} from "../types/ipc";

const {
  invokeMock,
  openDialogMock,
  saveDialogMock,
  minimizeMock,
  toggleMaximizeMock,
  isMaximizedMock,
  closeWindowMock,
  onResizedMock,
} = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  openDialogMock: vi.fn(),
  saveDialogMock: vi.fn(),
  minimizeMock: vi.fn().mockResolvedValue(undefined),
  toggleMaximizeMock: vi.fn().mockResolvedValue(undefined),
  isMaximizedMock: vi.fn().mockResolvedValue(false),
  closeWindowMock: vi.fn().mockResolvedValue(undefined),
  onResizedMock: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: minimizeMock,
    toggleMaximize: toggleMaximizeMock,
    isMaximized: isMaximizedMock,
    close: closeWindowMock,
    onResized: onResizedMock,
  }),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: vi.fn().mockResolvedValue(undefined) }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: openDialogMock,
  save: saveDialogMock,
}));

import { plainBlocks, projectWrite } from "../richText";
import { App } from "../App";
import { openFromHome } from "../test/home";
import { previewMock, resetPreviewMock } from "../api/previewMock";
import { ReviewDigestPanel } from "../components/ReviewDigestPanel";
import { PEER_REFRESH_MS } from "../components/LanSyncModal";
import { TombstoneModal } from "../components/TombstoneModal";

function buildRichReviewAndSyncFixture(options?: {
  studyMode?: StudyMode;
  divergedTreeHeads?: boolean;
}) {
  const doc1 = "11111111-1111-4111-8111-111111111111";
  const doc2 = "22222222-2222-4222-8222-222222222222";
  const docRemote = "33333333-3333-4333-8333-333333333333";

  const nRoot = "aaaa0001-0000-4000-8000-000000000001";
  const nAdded = "aaaa0002-0000-4000-8000-000000000002";
  const nEditedRenamed = "aaaa0003-0000-4000-8000-000000000003";
  const nMovedRescued = "aaaa0004-0000-4000-8000-000000000004";
  const nCycle = "aaaa0005-0000-4000-8000-000000000005";
  const nTombstone = "aaaa0006-0000-4000-8000-000000000006";

  const snapshotTargetHeads = ["cafebabe00000002"];
  const liveTreeHeads = options?.divergedTreeHeads
    ? ["deadbeef00000099"]
    : snapshotTargetHeads;

  let currentMode: StudyMode = options?.studyMode ?? "Review";
  let mdnsEnabled = false;
  let reviewedAtHeads: string[] | null = ["9999000000000001"];

  const docs: DocumentSummary[] = [
    {
      doc_id: doc1,
      title: "Architecture Spec",
      current_heads: [...liveTreeHeads],
      last_seen_heads: reviewedAtHeads,
      review_state: { Unreviewed: { unreviewed_change_count: 5 } },
      shared_for_session: true,
    },
    {
      doc_id: doc2,
      title: "Protocol Checklist",
      current_heads: ["1111222233334444"],
      last_seen_heads: ["1111222233334444"],
      review_state: "Reviewed",
      shared_for_session: false,
    },
  ];

  const treeDoc1: ProjectedTree = {
    heads: [...liveTreeHeads],
    has_uncommitted_ops: false,
    roots: [nRoot, nCycle],
    nodes: {
      [nRoot]: {
        id: nRoot,
        parent_id: null,
        raw_parent_id: null,
        order_key: "a0",
        title: "Core Architecture",
        body: "Root overview section.",
        children: [nAdded, nEditedRenamed, nMovedRescued],
        rescued: false,
        cycle_broken: false,
      },
      [nAdded]: {
        id: nAdded,
        parent_id: nRoot,
        raw_parent_id: nRoot,
        order_key: "a0",
        title: "Attribution Guarantee",
        body: "Newly added section body.",
        children: [],
        rescued: false,
        cycle_broken: false,
      },
      [nEditedRenamed]: {
        id: nEditedRenamed,
        parent_id: nRoot,
        raw_parent_id: nRoot,
        order_key: "b0",
        title: "Transport Protocol v2",
        body: "Updated half-duplex WebSocket sync framing.",
        children: [],
        rescued: false,
        cycle_broken: false,
      },
      [nMovedRescued]: {
        id: nMovedRescued,
        parent_id: nRoot,
        raw_parent_id: nTombstone,
        order_key: "c0",
        title: "Snapshot Frontier",
        body: "Rescued child section.",
        children: [],
        rescued: true,
        cycle_broken: false,
      },
      [nCycle]: {
        id: nCycle,
        parent_id: null,
        raw_parent_id: nEditedRenamed,
        order_key: "b0",
        title: "Cycle Guarded Section",
        body: "Cycle resolved deterministically.",
        children: [],
        rescued: false,
        cycle_broken: true,
      },
    },
    tombstones: {
      [nTombstone]: {
        id: nTombstone,
        last_parent_id: nRoot,
        title: "Deprecated Relay Spec",
        body: "Preserved tombstone body describing old relay prototype.",
      },
    },
    anomalies: [
      {
        ChildRescued: {
          child_id: nMovedRescued,
          deleted_parent_id: nTombstone,
          rescued_parent_id: nRoot,
        },
      },
      {
        CycleBroken: {
          node_id: nCycle,
          broken_parent_id: nEditedRenamed,
          reassigned_parent_id: null,
        },
      },
    ],
  };

  let currentDigest: DiffDigest = {
    doc_id: doc1,
    from_heads: ["9999000000000001"],
    target_heads: [...snapshotTargetHeads],
    solo_local_nodes_excluded: 2,
    entries: [
      {
        node_id: nAdded,
        display_title: "Attribution Guarantee",
        is_tombstoned: false,
        current_path: ["Core Architecture", "Attribution Guarantee"],
        facets: ["Add"],
        contributors: [
          {
            actor_id_hex: "8c41f099210e",
            short_id: "8c41f0",
            display_label: "Unknown actor (8c41f0)",
            is_unknown_actor: true,
            latest_timestamp_ms: 1733801100000,
          },
        ],
        is_compound_or_conflict: false,
        rationales: ["NotProvided"],
      },
      {
        node_id: nEditedRenamed,
        display_title: "Transport Protocol v2",
        is_tombstoned: false,
        current_path: ["Core Architecture", "Transport Protocol v2"],
        facets: [
          {
            Rename: {
              old_title: "Transport Protocol",
              new_title: "Transport Protocol v2",
            },
          },
          {
            Edit: {
              before_excerpt: "Initial TCP draft framing.",
              after_excerpt: "Updated half-duplex WebSocket sync framing.",
            },
          },
        ],
        contributors: [
          {
            actor_id_hex: "a1b2c3000001",
            short_id: "a1b2c3",
            display_label: "Alice (a1b2c3)",
            is_unknown_actor: false,
            latest_timestamp_ms: 1733801200000,
          },
          {
            actor_id_hex: "d4e5f6000002",
            short_id: "d4e5f6",
            display_label: "Alice (d4e5f6)",
            is_unknown_actor: false,
            latest_timestamp_ms: 1733801250000,
          },
        ],
        is_compound_or_conflict: true,
        rationales: [
          {
            Provided: {
              checkpoint_id: "cp-5555",
              note: "Upgraded framing to half-duplex WebSocket messages.",
              author: {
                actor_id_hex: "a1b2c3000001",
                short_id: "a1b2c3",
                display_label: "Alice (a1b2c3)",
                is_unknown_actor: false,
                latest_timestamp_ms: 1733801200000,
              },
              created_at_ms: 1733801260000,
            },
          },
        ],
      },
      {
        node_id: nMovedRescued,
        display_title: "Snapshot Frontier",
        is_tombstoned: false,
        current_path: ["Core Architecture", "Snapshot Frontier"],
        facets: [
          {
            Move: {
              old_path: ["Core Architecture", "Deprecated Relay Spec"],
              new_path: ["Core Architecture"],
              old_parent: nTombstone,
              new_parent: nRoot,
            },
          },
          {
            Rescued: {
              deleted_parent_id: nTombstone,
              rescued_parent_id: nRoot,
            },
          },
        ],
        contributors: [
          {
            actor_id_hex: "b820c144e902",
            short_id: "b820c1",
            display_label: "Marcus Lin",
            is_unknown_actor: false,
            latest_timestamp_ms: 1733801300000,
          },
        ],
        is_compound_or_conflict: true,
        rationales: ["NotProvided"],
      },
      {
        node_id: nCycle,
        display_title: "Cycle Guarded Section",
        is_tombstoned: false,
        current_path: ["Cycle Guarded Section"],
        facets: [
          {
            CycleResolved: {
              broken_parent_id: nEditedRenamed,
              reassigned_parent_id: null,
            },
          },
        ],
        contributors: [
          {
            actor_id_hex: "b820c144e902",
            short_id: "b820c1",
            display_label: "Marcus Lin",
            is_unknown_actor: false,
            latest_timestamp_ms: 1733801350000,
          },
        ],
        is_compound_or_conflict: true,
        rationales: ["NotProvided"],
      },
      {
        node_id: nTombstone,
        display_title: "Deprecated Relay Spec",
        is_tombstoned: true,
        current_path: ["Core Architecture"],
        facets: ["Delete"],
        contributors: [
          {
            actor_id_hex: "b820c144e902",
            short_id: "b820c1",
            display_label: "Marcus Lin",
            is_unknown_actor: false,
            latest_timestamp_ms: 1733801400000,
          },
        ],
        is_compound_or_conflict: false,
        rationales: [
          {
            Provided: {
              checkpoint_id: "cp-5559",
              note: "Removed obsolete relay transport section after LAN switchover.",
              author: {
                actor_id_hex: "b820c144e902",
                short_id: "b820c1",
                display_label: "Marcus Lin",
                is_unknown_actor: false,
                latest_timestamp_ms: 1733801400000,
              },
              created_at_ms: 1733801410000,
            },
          },
        ],
      },
    ],
  };

  const discoveredPeers: DiscoveredPeer[] = [
    {
      instance_name: "Bob Workstation",
      address: { host: "192.168.1.88", port: 45125 },
    },
  ];

  const peerCatalog: SharedDocSummary[] = [
    {
      doc_id: docRemote,
      title: "Peer Research Notes",
      head_count: 3,
    },
  ];

  const makeSnapshot = (): WorkspaceSnapshot => ({
    local_profile: {
      local_user_id: "99999999-9999-4999-8999-999999999999",
      actor_id_hex: "a418f2c091b3",
      display_name: "Elena Vance",
      updated_at_ms: 1733800000000,
    },
    active_doc_id: doc1,
    projected_tree: structuredClone(treeDoc1),
    review_digest:
      currentMode === "Review" ? structuredClone(currentDigest) : null,
    checkpoint_baseline_heads: ["9999000000000001"],
    study_mode: currentMode,
    local_listen_addr: "127.0.0.1:45123",
    mdns_enabled: mdnsEnabled,
  });

  invokeMock.mockImplementation(
    async (cmd: string, args?: Record<string, unknown>) => {
      switch (cmd) {
        case "get_workspace_snapshot":
          return makeSnapshot();
        case "list_documents":
          return structuredClone(docs);
        case "set_study_mode": {
          currentMode = args?.mode as StudyMode;
          return currentMode;
        }
        case "edit_node_body_blocks": {
          const node = treeDoc1.nodes[String(args?.nodeId)];
          if (node) {
            Object.assign(node, projectWrite(!!node.body_blocks, args?.blocks as BodyBlock[]));
          }
          return undefined;
        }
        case "mark_reviewed": {
          const targetHeads = (args?.targetHeads as string[]) ?? [];
          reviewedAtHeads = [...targetHeads];
          docs[0].last_seen_heads = [...targetHeads];
          docs[0].review_state = "Reviewed";
          currentDigest = {
            ...currentDigest,
            from_heads: [...targetHeads],
            entries: [],
          };
          return undefined;
        }
        case "set_doc_shared": {
          const docId = String(args?.docId);
          const shared = Boolean(args?.shared);
          const found = docs.find((d) => d.doc_id === docId);
          if (found) found.shared_for_session = shared;
          return undefined;
        }
        case "toggle_mdns": {
          mdnsEnabled = Boolean(args?.enabled);
          return mdnsEnabled;
        }
        case "list_discovered_peers":
          return mdnsEnabled ? structuredClone(discoveredPeers) : [];
        case "fetch_peer_catalog":
          return structuredClone(peerCatalog);
        case "sync_with_peer": {
          const docId = String(args?.docId);
          if (!docs.some((d) => d.doc_id === docId)) {
            docs.push({
              doc_id: docId,
              title: "Peer Research Notes",
              current_heads: ["abcd0001"],
              last_seen_heads: ["abcd0001"],
              review_state: "Synced",
              shared_for_session: false,
            });
          }
          const outcome: SyncSessionOutcome = {
            doc_id: docId,
            rounds_completed: 2,
            bytes_sent: 420,
            bytes_received: 1088,
            converged: true,
            new_heads: ["abcd0001"],
          };
          return outcome;
        }
        default:
          return undefined;
      }
    }
  );

  return {
    doc1,
    doc2,
    docRemote,
    nRoot,
    nAdded,
    nEditedRenamed,
    nMovedRescued,
    nCycle,
    nTombstone,
    snapshotTargetHeads,
  };
}

describe("ReviewDigestPanel, TombstoneModal, and LanSyncModal", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    document.documentElement.removeAttribute("data-theme");
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: vi.fn().mockResolvedValue(undefined) },
      configurable: true,
    });
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("mounts ReviewDigestPanel ONLY in Review mode and hides it plus badges/provenance in SilentMerge", async () => {
    const fixture = buildRichReviewAndSyncFixture({ studyMode: "Review" });
    const { container } = render(<App />);
    await openFromHome();

    const digestPanel = await screen.findByRole("complementary", {
      name: /review digest/i,
    });
    expect(digestPanel).toBeInTheDocument();
    expect(within(digestPanel).getByText("Attribution Guarantee")).toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", { name: /workspace/i });
    expect(within(sidebar).getByText(/unreviewed/i)).toBeInTheDocument();

    // Collapsed parent rolls up unique descendant provenance facets; expanding shifts pips to children
    const tree = within(sidebar).getByRole("tree", { name: /document outline/i });
    const rootItem = within(tree).getByRole("treeitem", { name: /core architecture/i });
    const rootRollup = rootItem.querySelector(
      `[data-node-provenance="${fixture.nRoot}"]`
    );
    expect(rootRollup).not.toBeNull();
    expect(rootRollup?.querySelectorAll(".provenance-seg")).toHaveLength(5);

    fireEvent.keyDown(rootItem, { key: "ArrowRight" });
    await waitFor(() => {
      expect(
        container.querySelector(`[data-node-provenance="${fixture.nAdded}"]`)
      ).not.toBeNull();
    });
    expect(
      rootItem.querySelector(`[data-node-provenance="${fixture.nRoot}"]`)
    ).toBeNull();

    // Switch to SilentMerge from the Settings dialog
    fireEvent.click(screen.getByRole("button", { name: /settings/i }));
    const settingsDialog = await screen.findByRole("dialog", { name: /settings/i });
    fireEvent.click(
      within(
        within(settingsDialog).getByRole("navigation", { name: /settings sections/i })
      ).getByRole("button", { name: /review/i })
    );
    fireEvent.click(within(settingsDialog).getByRole("radio", { name: /silentmerge/i }));

    await waitFor(() => {
      expect(
        screen.queryByRole("complementary", { name: /review digest/i })
      ).not.toBeInTheDocument();
    });
    expect(within(sidebar).queryByText(/unreviewed/i)).not.toBeInTheDocument();
    expect(container.querySelector(".provenance-thread-pip")).toBeNull();

    // Editor and LAN Sync remain intact and operational in SilentMerge
    const bodyInput = screen.getByLabelText(/node content/i);
    setBodyText(bodyInput, "Edited while in SilentMerge");
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("edit_node_body_blocks", {
        docId: fixture.doc1,
        nodeId: fixture.nRoot,
        blocks: plainBlocks("Edited while in SilentMerge"),
        base: expect.any(Array),
      });
    });

    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    expect(
      await screen.findByRole("dialog", { name: /lan sync/i })
    ).toBeInTheDocument();
  });

  it("renders segmented provenance rails, all SemanticFacets, compound/conflict badge, Move trails, Edit excerpts, honest attribution, rationales, and facet filters", async () => {
    const fixture = buildRichReviewAndSyncFixture({ studyMode: "Review" });
    render(<App />);
    await openFromHome();

    const digestPanel = await screen.findByRole("complementary", {
      name: /review digest/i,
    });

    // Segmented Weft Provenance Thread rail: 1 segment for isolated Add, multi-segment for compound/conflict
    const addedCard = digestPanel.querySelector(
      `[data-digest-node="${fixture.nAdded}"]`
    ) as HTMLElement;
    expect(addedCard).not.toBeNull();
    const addedRail = addedCard.querySelector(".digest-thread-rail");
    expect(addedRail).not.toBeNull();
    expect(addedRail?.querySelectorAll(".digest-thread-seg")).toHaveLength(1);

    const compoundCard = digestPanel.querySelector(
      `[data-digest-node="${fixture.nEditedRenamed}"]`
    ) as HTMLElement;
    expect(compoundCard).not.toBeNull();
    const compoundRail = compoundCard.querySelector(".digest-thread-rail");
    expect(compoundRail).not.toBeNull();
    expect(compoundRail?.querySelectorAll(".digest-thread-seg").length).toBeGreaterThan(1);

    // Each row says what happened under its title, for every SemanticFacet
    for (const phrase of [
      "Added",
      "Edited",
      "Renamed",
      "Moved",
      "Deleted",
      "Rescued",
      "Cycle resolved",
    ]) {
      expect(within(digestPanel).getAllByText(phrase).length).toBeGreaterThanOrEqual(1);
    }

    // Rows are closed disclosures; opening one shows its details
    const compoundHead = within(compoundCard).getByRole("button", {
      name: /transport protocol v2/i,
    });
    expect(compoundHead).toHaveAttribute("aria-expanded", "false");
    const compoundDetails = document.getElementById(
      compoundHead.getAttribute("aria-controls") ?? ""
    );
    expect(compoundDetails).toHaveAttribute("inert");
    fireEvent.click(compoundHead);
    expect(compoundHead).toHaveAttribute("aria-expanded", "true");
    expect(compoundDetails).not.toHaveAttribute("inert");

    // Conflict marker on the compound row, not on the simple Add row
    expect(within(compoundCard).getByText("Conflict")).toBeInTheDocument();
    expect(within(addedCard).queryByText("Conflict")).not.toBeInTheDocument();

    // Rename & Edit excerpts
    expect(within(compoundCard).getByText("Transport Protocol")).toBeInTheDocument();
    expect(within(compoundCard).getByText("Initial TCP draft framing.")).toBeInTheDocument();
    expect(
      within(compoundCard).getByText("Updated half-duplex WebSocket sync framing.")
    ).toBeInTheDocument();

    // Move old_path -> new_path trail
    const movedCard = digestPanel.querySelector(
      `[data-digest-node="${fixture.nMovedRescued}"]`
    ) as HTMLElement;
    const moveTrail = movedCard.querySelector(".digest-trail") as HTMLElement;
    expect(moveTrail).not.toBeNull();
    expect(
      within(moveTrail).getByText("Core Architecture / Deprecated Relay Spec")
    ).toBeInTheDocument();
    expect(within(moveTrail).getByText("Core Architecture")).toBeInTheDocument();

    // Honest attribution: Unknown actor (<short-id>) and disambiguated duplicates
    expect(within(addedCard).getByText("Unknown actor (8c41f0)")).toBeInTheDocument();
    expect(within(compoundCard).getAllByText(/Alice \(a1b2c3\)/).length).toBeGreaterThanOrEqual(1);
    expect(within(compoundCard).getByText("Alice (d4e5f6)")).toBeInTheDocument();

    // Rationale display: Provided note + "No rationale note provided" fallback
    expect(
      within(compoundCard).getByText("Upgraded framing to half-duplex WebSocket messages.")
    ).toBeInTheDocument();
    expect(within(addedCard).getByText("No rationale note provided")).toBeInTheDocument();

    // Solo local exclusion disclosure
    expect(
      within(digestPanel).getByText(/2 sections with only your own edits are not listed/i)
    ).toBeInTheDocument();

    // Facet filter chips: All, Add, Edit, Rename, Move, Delete, Conflict
    const filterGroup = within(digestPanel).getByRole("group", {
      name: /filter changes/i,
    });
    for (const label of ["All", "Add", "Edit", "Rename", "Move", "Delete", "Conflict"]) {
      expect(
        within(filterGroup).getByRole("button", { name: new RegExp(`^${label}\\b`, "i") })
      ).toBeInTheDocument();
    }

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Add\b/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /attribution guarantee/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /snapshot frontier/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Edit\b/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /transport protocol v2/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /attribution guarantee/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Rename\b/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /transport protocol v2/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /deprecated relay spec/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Move\b/i }));
    await waitFor(() => {
      expect(
        within(filterGroup).getByRole("button", { name: /^Move\b/i })
      ).toHaveAttribute("aria-pressed", "true");
    });
    expect(
      within(digestPanel).getByRole("button", { name: /snapshot frontier/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /attribution guarantee/i })
    ).not.toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /transport protocol v2/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Delete\b/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /deprecated relay spec/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /snapshot frontier/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^Conflict\b/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /transport protocol v2/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).getByRole("button", { name: /snapshot frontier/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).getByRole("button", { name: /cycle guarded section/i })
    ).toBeInTheDocument();
    expect(
      within(digestPanel).queryByRole("button", { name: /attribution guarantee/i })
    ).not.toBeInTheDocument();

    fireEvent.click(within(filterGroup).getByRole("button", { name: /^All$/i }));
    expect(
      within(digestPanel).getByRole("button", { name: /attribution guarantee/i })
    ).toBeInTheDocument();
  });

  it("titles the digest, opens every row at once, and moves between rows with the arrow keys", async () => {
    buildRichReviewAndSyncFixture({ studyMode: "Review" });
    render(<App />);
    await openFromHome();
    const digestPanel = await screen.findByRole("complementary", { name: /review digest/i });

    // Header: the title, then the digest's own actions. Its switch is in the pane header.
    const header = digestPanel.querySelector(".review-drawer-header") as HTMLElement;
    expect(header.firstElementChild).toBe(
      within(header).getByRole("heading", { name: /review digest/i })
    );
    expect(within(header).getByRole("button", { name: /refresh digest/i })).toBeInTheDocument();
    const toggle = screen.getByRole("button", { name: /collapse review digest/i });
    expect(toggle).toHaveAttribute("aria-controls", digestPanel.id);
    expect(digestPanel).not.toContainElement(toggle);

    // Rows start closed.
    const list = within(digestPanel).getByRole("list", { name: /unreviewed changes/i });
    const heads = Array.from(
      list.querySelectorAll<HTMLButtonElement>(":scope > li > .digest-item-head")
    );
    expect(heads.length).toBeGreaterThan(2);
    expect(heads.every((head) => head.getAttribute("aria-expanded") === "false")).toBe(true);

    // Expand all opens every row; Collapse all closes them again.
    fireEvent.click(within(digestPanel).getByRole("button", { name: /expand all changes/i }));
    expect(heads.every((head) => head.getAttribute("aria-expanded") === "true")).toBe(true);
    fireEvent.click(within(digestPanel).getByRole("button", { name: /collapse all changes/i }));
    expect(heads.every((head) => head.getAttribute("aria-expanded") === "false")).toBe(true);

    // Arrow keys, Home and End move between rows without opening them.
    heads[0].focus();
    fireEvent.keyDown(heads[0], { key: "ArrowDown" });
    expect(heads[1]).toHaveFocus();
    fireEvent.keyDown(heads[1], { key: "End" });
    expect(heads[heads.length - 1]).toHaveFocus();
    fireEvent.keyDown(heads[heads.length - 1], { key: "ArrowDown" });
    expect(heads[heads.length - 1]).toHaveFocus();
    fireEvent.keyDown(heads[heads.length - 1], { key: "Home" });
    expect(heads[0]).toHaveFocus();
    fireEvent.keyDown(heads[0], { key: "ArrowUp" });
    expect(heads[0]).toHaveFocus();
    expect(heads.every((head) => head.getAttribute("aria-expanded") === "false")).toBe(true);

    // The snapshot the button marks is named beside it.
    expect(digestPanel.querySelector(".review-drawer-footer-note")).toHaveTextContent(
      /marks snapshot \S+ as reviewed for you only/i
    );
  });

  it("navigates to live nodes on click, opens TombstoneModal for deleted nodes (FR-029), and locks Mark reviewed to digest.target_heads (FR-030)", async () => {
    const fixture = buildRichReviewAndSyncFixture({
      studyMode: "Review",
      divergedTreeHeads: true,
    });
    const { container } = render(<App />);
    await openFromHome();

    const digestPanel = await screen.findByRole("complementary", {
      name: /review digest/i,
    });

    // Opening a row shows its details and leaves the editor where it is.
    const titleBefore = screen.getByLabelText<HTMLInputElement>(/node title/i).value;
    expect(titleBefore).not.toBe("Attribution Guarantee");
    const liveRow = within(digestPanel).getByRole("button", { name: /attribution guarantee/i });
    fireEvent.click(liveRow);
    expect(liveRow).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByLabelText(/node title/i)).toHaveValue(titleBefore);

    // Its button jumps editor selection and expands ancestor in tree
    fireEvent.click(
      within(liveRow.closest("li") as HTMLElement).getByRole("button", { name: /go to section/i })
    );
    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("Attribution Guarantee");
    });
    expect(
      screen.queryByRole("dialog", { name: /deprecated relay spec/i })
    ).not.toBeInTheDocument();

    // Opening a tombstoned entry offers to inspect it; that opens TombstoneModal
    // with preserved metadata and an inert background
    const tombRow = within(digestPanel).getByRole("button", {
      name: /deprecated relay spec/i,
    });
    fireEvent.click(tombRow);
    expect(tombRow).toHaveAttribute("aria-expanded", "true");
    expect(
      screen.queryByRole("dialog", { name: /deprecated relay spec/i })
    ).not.toBeInTheDocument();
    const tombButton = within(
      tombRow.closest("li") as HTMLElement
    ).getByRole("button", { name: /inspect deleted section/i });
    tombButton.focus();
    fireEvent.click(tombButton);

    const tombModal = await screen.findByRole("dialog", {
      name: /deprecated relay spec/i,
    });
    expect(container.querySelector(".workspace-grid")).toHaveAttribute("inert");
    expect(
      within(tombModal).getByText(
        "Preserved tombstone body describing old relay prototype."
      )
    ).toBeInTheDocument();
    expect(
      within(tombModal).getByText("Removed obsolete relay transport section after LAN switchover.")
    ).toBeInTheDocument();

    // Escape closes TombstoneModal and restores focus
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: /deprecated relay spec/i })
      ).not.toBeInTheDocument();
    });
    expect(container.querySelector(".workspace-grid")).not.toHaveAttribute("inert");
    expect(document.activeElement).toBe(tombButton);

    // Snapshot-locked Mark reviewed passes digest.target_heads verbatim (NOT diverged liveTreeHeads!)
    fireEvent.click(
      within(digestPanel).getByRole("button", { name: /mark reviewed/i })
    );
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("mark_reviewed", {
        docId: fixture.doc1,
        targetHeads: fixture.snapshotTargetHeads,
      });
    });
    await waitFor(() => {
      expect(
        within(digestPanel).getByText("All changes reviewed")
      ).toBeInTheDocument();
    });
  });

  it("supports LanSyncModal sharing toggles, IPv4 & IPv6 peer targeting, mDNS peer picker, catalog sync, and non-blocking PeerUnreachable / TransportInterrupted banners", async () => {
    const fixture = buildRichReviewAndSyncFixture({ studyMode: "Review" });
    const baseImpl = invokeMock.getMockImplementation()!;
    render(<App />);
    await openFromHome();

    await screen.findByRole("complementary", { name: /review digest/i });

    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    const lanDialog = await screen.findByRole("dialog", { name: /lan sync/i });

    // 1. Toggle local document LAN sharing via set_doc_shared
    const protocolShareToggle = within(lanDialog).getByRole("checkbox", {
      name: /protocol checklist/i,
    });
    expect(protocolShareToggle).not.toBeChecked();
    fireEvent.click(protocolShareToggle);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_doc_shared", {
        docId: fixture.doc2,
        shared: true,
      });
    });

    // 2. Toggle mDNS discovery and pick discovered peer
    const mdnsToggle = within(lanDialog).getByRole("checkbox", {
      name: /mdns/i,
    });
    fireEvent.click(mdnsToggle);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("toggle_mdns", { enabled: true });
      expect(invokeMock).toHaveBeenCalledWith("list_discovered_peers", undefined);
    });

    const peerBtn = await within(lanDialog).findByRole("button", {
      name: /bob workstation/i,
    });
    fireEvent.click(peerBtn);

    const hostInput = within(lanDialog).getByLabelText(/peer host/i);
    const portInput = within(lanDialog).getByLabelText(/port/i);
    expect(hostInput).toHaveValue("192.168.1.88");
    expect(portInput).toHaveValue("45125");

    // 3. Support manual IPv6 input -> fetch_peer_catalog -> sync_with_peer
    fireEvent.change(hostInput, { target: { value: "[::1]" } });
    fireEvent.change(portInput, { target: { value: "45200" } });
    fireEvent.click(within(lanDialog).getByRole("button", { name: /fetch catalog/i }));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("fetch_peer_catalog", {
        peer: { host: "::1", port: 45200 },
      });
    });

    const remoteDocTitle = await within(lanDialog).findByText("Peer Research Notes");
    expect(remoteDocTitle).toBeInTheDocument();

    fireEvent.click(
      within(lanDialog).getByRole("button", { name: /sync peer research notes/i })
    );
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("sync_with_peer", {
        peer: { host: "::1", port: 45200 },
        docId: fixture.docRemote,
      });
    });
    expect(await within(lanDialog).findByText(/converged/i)).toBeInTheDocument();

    // 4. Non-blocking PeerUnreachable and TransportInterrupted alerts (FR-013, FR-020)
    invokeMock.mockImplementation(
      async (cmd: string, args?: Record<string, unknown>) => {
        if (cmd === "fetch_peer_catalog") {
          throw {
            code: "PeerUnreachable",
            message: "Could not reach LAN peer at 192.168.1.99:45123.",
            recoverable: true,
          };
        }
        if (cmd === "sync_with_peer") {
          throw {
            code: "TransportInterrupted",
            message:
              "Connection to LAN peer [::1]:45200 was interrupted; partial sync progress was saved.",
            recoverable: true,
          };
        }
        return baseImpl(cmd, args);
      }
    );

    // Trigger TransportInterrupted on sync
    fireEvent.click(
      within(lanDialog).getByRole("button", { name: /sync peer research notes/i })
    );
    const interruptedAlert = await within(lanDialog).findByRole("alert");
    expect(interruptedAlert).toHaveTextContent(/partial sync progress was saved/i);

    // Trigger PeerUnreachable on catalog fetch
    fireEvent.change(hostInput, { target: { value: "192.168.1.99" } });
    fireEvent.change(portInput, { target: { value: "45123" } });
    fireEvent.click(within(lanDialog).getByRole("button", { name: /fetch catalog/i }));
    const unreachableAlert = await within(lanDialog).findByRole("alert");
    expect(unreachableAlert).toHaveTextContent(
      "Could not reach LAN peer at 192.168.1.99:45123."
    );

    // Dismissing LAN Sync modal leaves editor fully responsive and editable (FR-013)
    fireEvent.click(within(lanDialog).getByRole("button", { name: /close/i }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /lan sync/i })).not.toBeInTheDocument();
    });

    const bodyInput = screen.getByLabelText(/node content/i);
    setBodyText(bodyInput, "Authoring stays responsive after peer errors.");
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("edit_node_body_blocks", {
        docId: fixture.doc1,
        nodeId: fixture.nRoot,
        blocks: plainBlocks("Authoring stays responsive after peer errors."),
        base: expect.any(Array),
      });
    });
  });

  it("keeps the LAN peer list current without a click, and says when a document is no longer shared (FR-017, FR-018)", async () => {
    buildRichReviewAndSyncFixture({ studyMode: "Review" });
    const baseImpl = invokeMock.getMockImplementation()!;
    let nearby = true;
    let shared = true;
    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "list_discovered_peers" && !nearby) return [];
      if (cmd === "fetch_peer_catalog" && !shared) return [];
      if (cmd === "sync_with_peer" && !shared) {
        throw {
          code: "NotShared",
          message: "This document is not being shared from that computer any more.",
          recoverable: true,
        };
      }
      return baseImpl(cmd, args);
    });
    render(<App />);
    await openFromHome();
    await screen.findByRole("complementary", { name: /review digest/i });
    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    const lanDialog = await screen.findByRole("dialog", { name: /lan sync/i });
    fireEvent.click(within(lanDialog).getByRole("checkbox", { name: /mdns/i }));
    const bob = { name: /bob workstation/i };
    await within(lanDialog).findByRole("button", bob);

    // Bob turns discovery off, then on again; nothing is pressed here.
    const soon = { timeout: PEER_REFRESH_MS + 1_000 };
    nearby = false;
    await waitFor(
      () => expect(within(lanDialog).queryByRole("button", bob)).not.toBeInTheDocument(),
      soon
    );
    nearby = true;
    fireEvent.click(await within(lanDialog).findByRole("button", bob, soon));

    // Bob stops sharing after the catalog was fetched.
    fireEvent.click(within(lanDialog).getByRole("button", { name: /fetch catalog/i }));
    await within(lanDialog).findByText("Peer Research Notes");
    shared = false;
    fireEvent.click(within(lanDialog).getByRole("button", { name: /sync peer research notes/i }));
    const alert = await within(lanDialog).findByRole("alert");
    expect(alert).toHaveTextContent("No longer shared");
    expect(alert).toHaveTextContent(/Your copy is unaffected/);
    await waitFor(() =>
      expect(within(lanDialog).queryByText("Peer Research Notes")).not.toBeInTheDocument()
    );
  }, 15_000);

  it("enforces strict port/colon validation, new_heads Open document guard, mDNS race guard, ReviewDigestPanel doc switch guard, Tombstone full path, and previewMock compound flags", async () => {
    // 1. previewMock compound flags: isolated Add/Delete false, multi-facet true
    resetPreviewMock();
    const previewSnap = await previewMock.getWorkspaceSnapshot();
    const previewEntries = previewSnap.review_digest?.entries ?? [];
    expect(previewEntries.find((e) => e.facets.includes("Add"))?.is_compound_or_conflict).toBe(false);
    expect(previewEntries.find((e) => e.facets.includes("Delete"))?.is_compound_or_conflict).toBe(false);
    expect(previewEntries.filter((e) => e.facets.length > 1).every((e) => e.is_compound_or_conflict)).toBe(true);

    // 2. TombstoneModal shows full ancestor trail even when tombstone.last_parent_id is set
    const { rerender, unmount } = render(
      <TombstoneModal
        entry={{
          node_id: "node-deleted",
          display_title: "Leaf Draft",
          is_tombstoned: true,
          current_path: ["1. Architecture", "1.2 Transport"],
          facets: ["Delete"],
          contributors: [],
          is_compound_or_conflict: false,
          rationales: ["NotProvided"],
        }}
        tombstone={{
          id: "node-deleted",
          last_parent_id: "parent-2",
          title: "Leaf Draft",
          body: "Old text",
        }}
        tree={{
          heads: ["h1"],
          has_uncommitted_ops: false,
          roots: ["parent-1"],
          nodes: {
            "parent-1": {
              id: "parent-1",
              parent_id: null,
              raw_parent_id: null,
              order_key: "a0",
              title: "1. Architecture",
              body: "",
              children: ["parent-2"],
              rescued: false,
              cycle_broken: false,
            },
            "parent-2": {
              id: "parent-2",
              parent_id: "parent-1",
              raw_parent_id: "parent-1",
              order_key: "a0",
              title: "1.2 Transport",
              body: "",
              children: [],
              rescued: false,
              cycle_broken: false,
            },
          },
          tombstones: {},
          anomalies: [],
        }}
        onClose={() => {}}
      />
    );
    expect(screen.getByText("1. Architecture / 1.2 Transport")).toBeInTheDocument();
    unmount();

    // 3. ReviewDigestPanel ignores mid-flight error/finally after docId switch
    let rejectMark!: (err: unknown) => void;
    const onMark = vi.fn(
      () =>
        new Promise<void>((_res, rej) => {
          rejectMark = rej;
        })
    );
    const digestA: DiffDigest = {
      doc_id: "doc-a",
      from_heads: ["h0"],
      target_heads: ["h1"],
      solo_local_nodes_excluded: 0,
      entries: [
        {
          node_id: "n1",
          display_title: "Node A",
          is_tombstoned: false,
          current_path: ["Node A"],
          facets: ["Add"],
          contributors: [],
          is_compound_or_conflict: false,
          rationales: ["NotProvided"],
        },
      ],
    };
    const digestB: DiffDigest = {
      doc_id: "doc-b",
      from_heads: ["h2"],
      target_heads: ["h3"],
      solo_local_nodes_excluded: 0,
      entries: [],
    };
    const renderedDigest = render(
      <ReviewDigestPanel
        docId="doc-a"
        digest={digestA}
        tree={null}
        onGoToSection={() => {}}
        onInspectTombstone={() => {}}
        onMarkReviewed={onMark}
        onSettleClash={async () => {}}
      />
    );
    fireEvent.click(screen.getByRole("button", { name: /mark reviewed/i }));
    expect(screen.getByRole("button", { name: /marking reviewed/i })).toBeDisabled();

    renderedDigest.rerender(
      <ReviewDigestPanel
        docId="doc-b"
        digest={digestB}
        tree={null}
        onGoToSection={() => {}}
        onInspectTombstone={() => {}}
        onMarkReviewed={onMark}
        onSettleClash={async () => {}}
      />
    );
    rejectMark(new Error("Stale doc-a failure"));
    await waitFor(() => {
      expect(screen.getByText("All changes reviewed")).toBeInTheDocument();
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    renderedDigest.unmount();

    // 4. LanSyncModal strict port/colon checks, mDNS race guard, and Open document guard
    const fixture = buildRichReviewAndSyncFixture({ studyMode: "Review" });
    const baseImpl = invokeMock.getMockImplementation()!;
    let resolvePeers!: (peers: DiscoveredPeer[]) => void;
    let resolveOpenDoc!: () => void;
    let returnEmptyHeads = true;

    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "list_discovered_peers") {
        return new Promise<DiscoveredPeer[]>((res) => {
          resolvePeers = res;
        });
      }
      if (cmd === "sync_with_peer") {
        return {
          doc_id: String(args?.docId),
          rounds_completed: 1,
          bytes_sent: 10,
          bytes_received: 20,
          converged: true,
          new_heads: returnEmptyHeads ? [] : ["newhash01"],
        } satisfies SyncSessionOutcome;
      }
      if (cmd === "open_document" && holdOpen) {
        return new Promise<void>((res) => {
          resolveOpenDoc = res;
        });
      }
      return baseImpl(cmd, args);
    });

    let holdOpen = false;
    const appRender = render(<App />);
    void rerender;
    await openFromHome();
    holdOpen = true;
    await screen.findByRole("complementary", { name: /review digest/i });
    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    const lanDialog = await screen.findByRole("dialog", { name: /lan sync/i });

    const hostInput = within(lanDialog).getByLabelText(/peer host/i);
    const portInput = within(lanDialog).getByLabelText(/port/i);

    for (const [badHost, badPort] of [
      ["192.168.1.24", "1e3"],
      ["192.168.1.24", "0x50"],
      ["192.168.1.24:45123", "45123"],
      ["[::1]:45200", "45200"],
    ]) {
      fireEvent.change(hostInput, { target: { value: badHost } });
      fireEvent.change(portInput, { target: { value: badPort } });
      fireEvent.click(within(lanDialog).getByRole("button", { name: /fetch catalog/i }));
      expect(await within(lanDialog).findByRole("alert")).toHaveTextContent(/valid peer host/i);
    }
    expect(invokeMock).not.toHaveBeenCalledWith("fetch_peer_catalog", expect.anything());

    // mDNS rapid toggle off while list_discovered_peers is in flight
    const mdnsToggle = within(lanDialog).getByRole("checkbox", { name: /mdns/i });
    fireEvent.click(mdnsToggle);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("list_discovered_peers", undefined);
    });
    fireEvent.click(mdnsToggle);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("toggle_mdns", { enabled: false });
    });
    resolvePeers([{ instance_name: "Stale Peer", address: { host: "192.168.1.77", port: 45123 } }]);
    await waitFor(() => {
      expect(within(lanDialog).queryByText("Stale Peer")).not.toBeInTheDocument();
    });

    // Fetch catalog cleanly & test Open document guard (empty new_heads vs non-empty new_heads)
    fireEvent.change(hostInput, { target: { value: "192.168.1.24" } });
    fireEvent.change(portInput, { target: { value: "45123" } });
    fireEvent.click(within(lanDialog).getByRole("button", { name: /fetch catalog/i }));
    await within(lanDialog).findByText("Peer Research Notes");

    fireEvent.click(within(lanDialog).getByRole("button", { name: /sync peer research notes/i }));
    await within(lanDialog).findByText(/converged/i);
    expect(within(lanDialog).queryByRole("button", { name: /open document/i })).not.toBeInTheDocument();

    returnEmptyHeads = false;
    fireEvent.click(within(lanDialog).getByRole("button", { name: /sync peer research notes/i }));
    const openDocBtn = await within(lanDialog).findByRole("button", { name: /open document/i });
    fireEvent.click(openDocBtn);
    await waitFor(() => {
      expect(within(lanDialog).getByRole("button", { name: /opening…/i })).toBeDisabled();
    });
    resolveOpenDoc();
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /lan sync/i })).not.toBeInTheDocument();
    });
    void fixture;
    appRender.unmount();
  });

  it("reports a formatting change as part of an edit, showing unchanged text once (FR-036, AC-051)", () => {
    const entry = (nodeId: string, title: string, before: string, after: string): DiffDigest["entries"][number] => ({
      node_id: nodeId,
      display_title: title,
      is_tombstoned: false,
      current_path: [title],
      facets: [{ Edit: { before_excerpt: before, after_excerpt: after, formatting_changed: true } }],
      contributors: [],
      is_compound_or_conflict: false,
      rationales: ["NotProvided"],
    });
    const digest: DiffDigest = {
      doc_id: "doc-f",
      from_heads: ["h0"],
      target_heads: ["h1"],
      solo_local_nodes_excluded: 0,
      entries: [
        entry("n-format", "Styled only", "Same words.", "Same words."),
        entry("n-both", "Styled and edited", "Old words.", "New words."),
      ],
    };
    render(
      <ReviewDigestPanel
        docId="doc-f"
        digest={digest}
        tree={null}
        onGoToSection={() => {}}
        onInspectTombstone={() => {}}
        onMarkReviewed={async () => {}}
        onSettleClash={async () => {}}
      />
    );
    const open = (name: RegExp) => {
      const head = screen.getByRole("button", { name });
      fireEvent.click(head);
      return document.getElementById(head.getAttribute("aria-controls") ?? "")!;
    };

    const styled = open(/styled only/i);
    expect(within(styled).getByText("Formatting changed; the text is the same")).toBeInTheDocument();
    expect(within(styled).getAllByText("Same words.")).toHaveLength(1);
    expect(within(styled).queryByText("Before")).not.toBeInTheDocument();

    const both = open(/styled and edited/i);
    expect(within(both).getByText("Formatting changed")).toBeInTheDocument();
    expect(within(both).getByText("Old words.")).toBeInTheDocument();
    expect(within(both).getByText("New words.")).toBeInTheDocument();

    // Still one of the five categories, and the row says which of the two changed.
    expect(screen.getByRole("button", { name: /styled only/i })).toHaveTextContent("Formatted");
    expect(screen.getByRole("button", { name: /styled and edited/i })).toHaveTextContent(
      "Edited, formatted"
    );
    fireEvent.click(screen.getByRole("button", { name: /^edit\b/i }));
    expect(screen.getByRole("button", { name: /styled only/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /styled and edited/i })).toBeInTheDocument();
  });
});
