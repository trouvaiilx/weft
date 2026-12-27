import { isAllowedLink } from "../links";
import { MAX_PARENTS, plainBlocks, plainText, projectWrite } from "../richText";
import type {
  BodyBlock,
  ChangedRange,
  CheckpointId,
  ClashChoice,
  DiffDigest,
  DiscoveredPeer,
  DocumentId,
  DocumentSummary,
  DocumentView,
  InvitePreview,
  LiveEvent,
  LiveOverview,
  LiveSession,
  LocalProfile,
  PeerPresence,
  PresenceUpdate,
  RoomStatus,
  NodeId,
  OpenedDocument,
  PeerAddress,
  ProjectedTree,
  SharedDocSummary,
  StudyMode,
  SyncSessionOutcome,
  WorkspaceSnapshot,
} from "../types/ipc";

/** A table of plain cells under a header row. */
function sampleTable(rows: string[][]): BodyBlock[] {
  return rows.flatMap((row, y) =>
    row.map((text, x) => ({
      type: "paragraph" as const,
      parents: [y === 0 ? ("table-header" as const) : ("table-cell" as const)],
      starts: x > 0 ? ("cell" as const) : y > 0 ? ("row" as const) : ("table" as const),
      spans: [{ text, marks: {} }],
    }))
  );
}

/** A formatted sample section (Stage 6e): a heading, marks, a nested list, a quote, a link and a table. */
const SAMPLE_RICH_BODY: BodyBlock[] = [
  {
    type: "paragraph",
    parents: [],
    spans: [
      { text: "Nodes maintain ", marks: {} },
      { text: "explicit parent pointers", marks: { bold: true } },
      { text: ", fractional order keys, and recoverable tombstones.", marks: {} },
    ],
  },
  { type: "heading", level: 2, parents: [], spans: [{ text: "Cycles", marks: {} }] },
  {
    type: "unordered-list-item",
    parents: [],
    spans: [
      { text: "Concurrent parent cycles resolve deterministically by ", marks: {} },
      { text: "ChangeHash", marks: { code: true } },
      { text: " tie-breaking.", marks: {} },
    ],
  },
  {
    type: "unordered-list-item",
    parents: ["unordered-list-item"],
    spans: [{ text: "Child subtrees are never dropped.", marks: {} }],
  },
  {
    type: "paragraph",
    parents: ["blockquote"],
    spans: [
      { text: "See the ", marks: { italic: true } },
      { text: "Automerge documentation", marks: { italic: true, link: "https://automerge.org/docs/hello/" } },
      { text: ".", marks: { italic: true } },
    ],
  },
  ...sampleTable([
    ["What happens", "What Weft does"],
    ["Two people move sections into each other", "Keeps both, and says so"],
    ["Someone deletes a section you are editing", "Keeps your text"],
  ]),
];

/** A sample section a collaborator reworded and formatted, for the review digest. */
const SAMPLE_EDITED_BODY: BodyBlock[] = [
  {
    type: "paragraph",
    parents: [],
    spans: [
      {
        text: "Peers exchange session-shared document catalogs and multi-round Automerge sync frames over local TCP/WebSocket connections. A silent transfer stops after 645 seconds.",
        marks: {},
      },
    ],
  },
  { type: "paragraph", parents: [], spans: [] },
  {
    type: "paragraph",
    parents: ["blockquote"],
    spans: [
      { text: "Interrupted transfers retain ", marks: {} },
      { text: "partial sync state", marks: { bold: true } },
      { text: " safely.", marks: {} },
    ],
  },
];

/** The sample's changed parts, found by their text. */
function sampleRanges(parts: [text: string, kind: ChangedRange["kind"]][]): ChangedRange[] {
  const body = plainText(SAMPLE_EDITED_BODY);
  return parts.map(([text, kind]) => {
    const start = body.indexOf(text);
    return { start, end: kind === "removed" ? start : start + text.length, kind };
  });
}

/** The checks `weft_core::rich_text::normalize_blocks` makes, with the app's messages. */
function checkBlocks(blocks: BodyBlock[]): void {
  const refuse = (message: string) => {
    throw { code: "InvalidOperation", message, recoverable: true };
  };
  for (const block of blocks) {
    if (block.type === "heading" && !(block.level && block.level >= 1 && block.level <= 3)) {
      refuse("A heading needs a level from 1 to 3.");
    }
    if (block.type !== "heading" && block.level !== undefined) refuse("Only a heading has a level.");
    if (block.parents.length > MAX_PARENTS) refuse("A block can be nested at most 6 levels deep.");
    if (block.parents.slice(1).some((parent) => parent.startsWith("table-"))) {
      refuse("A table cannot be inside a list, a quote or another table.");
    }
    for (const span of block.spans) {
      if (span.marks.link !== undefined && !isAllowedLink(span.marks.link)) {
        refuse("A link must be a web (http, https) or email (mailto) address of at most 2,048 characters.");
      }
    }
  }
}

interface PreviewState {
  profile: LocalProfile | null;
  docs: DocumentSummary[];
  trees: Record<DocumentId, ProjectedTree>;
  digests: Record<DocumentId, DiffDigest>;
  baselines: Record<DocumentId, string[]>;
  activeDocId: DocumentId | null;
  studyMode: StudyMode;
  mdnsEnabled: boolean;
  localListenAddr: string;
  nextIdCounter: number;
  /** Live rooms in the browser preview (Stage 6f); `?live=demo` starts one with two people. */
  liveRooms: Record<DocumentId, RoomStatus>;
  livePresence: Record<DocumentId, PeerPresence[]>;
  liveDemo: boolean;
}

const PREVIEW_NOOR = {
  peer_id: "preview-peer-noor",
  name: "Noor Rahman",
  actor_hex: "5c3e9a71d2b8",
};
const PREVIEW_KAI = {
  peer_id: "preview-peer-kai",
  name: "Kai Tanaka",
  actor_hex: "e07b14c6a9f3",
};

function createDefaultPreviewState(): PreviewState {
  const params =
    typeof window !== "undefined"
      ? new URLSearchParams(window.location.search)
      : new URLSearchParams();

  const firstRun = params.get("firstrun") === "1";
  const empty = params.get("empty") === "1";
  const modeParam = params.get("mode");
  const studyMode: StudyMode =
    modeParam === "SilentMerge" ? "SilentMerge" : "Review";

  const docArch = "8f4b2a10-3e1c-4d2b-9a88-010203040501";
  const docNotes = "8f4b2a10-3e1c-4d2b-9a88-010203040502";

  const nOverview = "10000000-0000-4000-8000-000000000001";
  const nCrdt = "10000000-0000-4000-8000-000000000002";
  const nLan = "10000000-0000-4000-8000-000000000003";
  const nReview = "10000000-0000-4000-8000-000000000004";
  const nAttrib = "10000000-0000-4000-8000-000000000005";
  const nLock = "10000000-0000-4000-8000-000000000006";
  const nTombstone = "10000000-0000-4000-8000-000000000007";

  const nNotesIntro = "20000000-0000-4000-8000-000000000001";

  const profile: LocalProfile | null = firstRun
    ? null
    : {
        local_user_id: "70000000-0000-4000-8000-000000000001",
        actor_id_hex: "a418f2c091b3",
        display_name: "Elena Vance",
        updated_at_ms: 1733800000000,
      };

  const docs: DocumentSummary[] = empty
    ? []
    : [
        {
          doc_id: docArch,
          title: "Architecture Specification",
          current_heads: ["d7b41c8a9f204e11"],
          last_seen_heads: ["9b120e44a81103c2"],
          review_state: { Unreviewed: { unreviewed_change_count: 5 } },
          shared_for_session: true,
        },
        {
          doc_id: docNotes,
          title: "Usability Study Protocol",
          current_heads: ["3f0189ac2e557701"],
          last_seen_heads: ["3f0189ac2e557701"],
          review_state: "Reviewed",
          shared_for_session: false,
        },
      ];

  const trees: Record<DocumentId, ProjectedTree> = empty
    ? {}
    : {
        [docArch]: {
          heads: ["d7b41c8a9f204e11"],
          has_uncommitted_ops: false,
          roots: [nOverview, nReview],
          nodes: {
            [nOverview]: {
              id: nOverview,
              parent_id: null,
              raw_parent_id: null,
              order_key: "a0",
              title: "1. Offline-First Architecture",
              body: "Weft separates local CRDT durability and tree projection from the thin presentation shell.\n\nEach document persists independently so opening or syncing one document never blocks authoring in another.",
              children: [nCrdt, nLan],
              rescued: false,
              cycle_broken: false,
            },
            [nCrdt]: {
              id: nCrdt,
              parent_id: nOverview,
              raw_parent_id: nOverview,
              order_key: "a0",
              title: "1.1 Automerge Move-Tree Model",
              body: plainText(SAMPLE_RICH_BODY),
              body_blocks: SAMPLE_RICH_BODY,
              children: [],
              rescued: false,
              cycle_broken: false,
            },
            [nLan]: {
              id: nLan,
              parent_id: nOverview,
              raw_parent_id: nOverview,
              order_key: "b0",
              title: "1.2 Direct LAN WebSocket Sync",
              body: plainText(SAMPLE_EDITED_BODY),
              body_blocks: SAMPLE_EDITED_BODY,
              children: [],
              rescued: false,
              cycle_broken: false,
            },
            [nReview]: {
              id: nReview,
              parent_id: null,
              raw_parent_id: null,
              order_key: "b0",
              title: "2. Post-Merge Semantic Catch-Up",
              body: "Post-merge review aggregates remote and multi-author operations between your private last_seen_heads frontier and the target snapshot.",
              children: [nAttrib, nLock],
              rescued: false,
              cycle_broken: false,
            },
            [nAttrib]: {
              id: nAttrib,
              parent_id: nReview,
              raw_parent_id: nReview,
              order_key: "a0",
              title: "2.1 Honest Contributor Attribution",
              body: "Contributors resolve through the document actor table, disambiguating duplicate names with short IDs and reporting Unknown actor (<short-id>) when missing.",
              children: [],
              rescued: false,
              cycle_broken: false,
            },
            [nLock]: {
              id: nLock,
              parent_id: nReview,
              raw_parent_id: nReview,
              order_key: "b0",
              title: "2.2 Snapshot-Locked Review Frontier",
              body: "Mark reviewed advances last_seen_heads strictly to the exact target_heads snapshot inspected in the digest panel.",
              children: [],
              rescued: true,
              cycle_broken: false,
            },
          },
          tombstones: {
            [nTombstone]: {
              id: nTombstone,
              last_parent_id: nReview,
              title: "Legacy Relay Transport Draft",
              body: "Superseded by direct peer-to-peer LAN synchronization without hosted relays.",
            },
          },
          anomalies: [
            {
              ChildRescued: {
                child_id: nLock,
                deleted_parent_id: nTombstone,
                rescued_parent_id: nReview,
              },
            },
          ],
        },
        [docNotes]: {
          heads: ["3f0189ac2e557701"],
          has_uncommitted_ops: false,
          roots: [nNotesIntro],
          nodes: {
            [nNotesIntro]: {
              id: nNotesIntro,
              parent_id: null,
              raw_parent_id: null,
              order_key: "a0",
              title: "Experimental Comparison Conditions",
              body: "Compare Review mode (semantic digest and provenance indicators enabled) against SilentMerge baseline using identical authoring and sync workflows.",
              children: [],
              rescued: false,
              cycle_broken: false,
            },
          },
          tombstones: {},
          anomalies: [],
        },
      };

  const digests: Record<DocumentId, DiffDigest> = empty
    ? {}
    : {
        [docArch]: {
          doc_id: docArch,
          from_heads: ["9b120e44a81103c2"],
          target_heads: ["d7b41c8a9f204e11"],
          solo_local_nodes_excluded: 1,
          document_rename: {
            old_title: "Architecture Draft",
            new_title: "Architecture Specification",
            contributors: [
              {
                actor_id_hex: "b820c144e902",
                short_id: "b820c1",
                display_label: "Marcus Lin",
                is_unknown_actor: false,
                latest_timestamp_ms: 1733801700000,
              },
            ],
            is_conflict: false,
            rationales: ["NotProvided"],
          },
          entries: [
            {
              node_id: nLan,
              display_title: "1.2 Direct LAN WebSocket Sync",
              is_tombstoned: false,
              current_path: ["1. Offline-First Architecture", "1.2 Direct LAN WebSocket Sync"],
              facets: [
                {
                  Edit: {
                    before_excerpt:
                      "Peers exchange sync frames over TCP. A silent transfer stops after 30 seconds.",
                    after_excerpt:
                      "Peers exchange session-shared document catalogs and multi-round Automerge sync frames over local TCP/WebSocket connections. A silent transfer stops after 645 seconds.",
                    formatting_changed: true,
                    format_changes: [
                      {
                        text: "Interrupted transfers retain partial sync state safely.",
                        added: {},
                        removed: {},
                        block: {
                          from: { type: "paragraph", parents: [] },
                          to: { type: "paragraph", parents: ["blockquote"] },
                        },
                      },
                      { text: "partial sync state", added: { bold: true }, removed: {} },
                    ],
                    changed_ranges: sampleRanges([
                      ["session-shared document catalogs and multi-round Automerge", "text"],
                      ["local TCP/WebSocket connections", "text"],
                      ["645", "text"],
                      ["Interrupted transfers retain partial sync state safely.", "format"],
                    ]),
                    body_length: plainText(SAMPLE_EDITED_BODY).length,
                  },
                },
                {
                  Rename: {
                    old_title: "1.2 LAN Sync Framing",
                    new_title: "1.2 Direct LAN WebSocket Sync",
                  },
                },
              ],
              contributors: [
                {
                  actor_id_hex: "b820c144e902",
                  short_id: "b820c1",
                  display_label: "Marcus Lin",
                  is_unknown_actor: false,
                  latest_timestamp_ms: 1733801200000,
                },
              ],
              is_compound_or_conflict: true,
              rationales: [
                {
                  Provided: {
                    checkpoint_id: "cp-1001",
                    note: "Clarified session catalog framing and partial sync state retention.",
                    author: {
                      actor_id_hex: "b820c144e902",
                      short_id: "b820c1",
                      display_label: "Marcus Lin",
                      is_unknown_actor: false,
                      latest_timestamp_ms: 1733801200000,
                    },
                    created_at_ms: 1733801210000,
                  },
                },
              ],
              clashes: [
                {
                  id: "c1a5b00000000001",
                  kind: "number",
                  before: "30",
                  now: "645",
                  versions: [
                    {
                      text: "45",
                      contributors: [
                        {
                          actor_id_hex: "a418f2c091b3",
                          short_id: "a418f2",
                          display_label: "Elena Vance",
                          is_unknown_actor: false,
                          latest_timestamp_ms: null,
                        },
                      ],
                      is_own: true,
                    },
                    {
                      text: "60",
                      contributors: [
                        {
                          actor_id_hex: "b820c144e902",
                          short_id: "b820c1",
                          display_label: "Marcus Lin",
                          is_unknown_actor: false,
                          latest_timestamp_ms: null,
                        },
                      ],
                      is_own: false,
                    },
                  ],
                },
              ],
            },
            {
              node_id: nAttrib,
              display_title: "2.1 Honest Contributor Attribution",
              is_tombstoned: false,
              current_path: ["2. Post-Merge Semantic Catch-Up", "2.1 Honest Contributor Attribution"],
              facets: ["Add"],
              contributors: [
                {
                  actor_id_hex: "8c41f099210e",
                  short_id: "8c41f0",
                  display_label: "Unknown actor (8c41f0)",
                  is_unknown_actor: true,
                  latest_timestamp_ms: 1733801600000,
                },
              ],
              is_compound_or_conflict: false,
              rationales: ["NotProvided"],
            },
            {
              node_id: nLock,
              display_title: "2.2 Snapshot-Locked Review Frontier",
              is_tombstoned: false,
              current_path: ["2. Post-Merge Semantic Catch-Up", "2.2 Snapshot-Locked Review Frontier"],
              facets: [
                {
                  Move: {
                    old_path: ["2. Post-Merge Semantic Catch-Up", "Legacy Relay Transport Draft"],
                    new_path: ["2. Post-Merge Semantic Catch-Up"],
                    old_parent: nTombstone,
                    new_parent: nReview,
                  },
                },
                {
                  Rescued: {
                    deleted_parent_id: nTombstone,
                    rescued_parent_id: nReview,
                  },
                },
              ],
              contributors: [
                {
                  actor_id_hex: "b820c144e902",
                  short_id: "b820c1",
                  display_label: "Marcus Lin",
                  is_unknown_actor: false,
                  latest_timestamp_ms: 1733801800000,
                },
              ],
              is_compound_or_conflict: true,
              rationales: ["NotProvided"],
            },
            {
              node_id: nTombstone,
              display_title: "Legacy Relay Transport Draft",
              is_tombstoned: true,
              current_path: ["2. Post-Merge Semantic Catch-Up"],
              facets: ["Delete"],
              contributors: [
                {
                  actor_id_hex: "b820c144e902",
                  short_id: "b820c1",
                  display_label: "Marcus Lin",
                  is_unknown_actor: false,
                  latest_timestamp_ms: 1733801900000,
                },
              ],
              is_compound_or_conflict: false,
              rationales: ["NotProvided"],
            },
          ],
        },
        [docNotes]: {
          doc_id: docNotes,
          from_heads: ["3f0189ac2e557701"],
          target_heads: ["3f0189ac2e557701"],
          solo_local_nodes_excluded: 0,
          entries: [],
          document_rename: null,
        },
      };

  return {
    profile,
    docs,
    trees,
    digests,
    baselines: empty
      ? {}
      : {
          [docArch]: ["9b120e44a81103c2"],
          [docNotes]: ["3f0189ac2e557701"],
        },
    activeDocId: empty ? null : docArch,
    studyMode,
    mdnsEnabled: false,
    localListenAddr: "127.0.0.1:45123",
    nextIdCounter: 100,
    ...previewLiveDemo(params.get("live") === "demo" && !empty, docArch, nCrdt, nLan),
  };
}

function previewLiveDemo(
  demo: boolean,
  docId: DocumentId,
  bodyNode: NodeId,
  titleNode: NodeId
): Pick<PreviewState, "liveRooms" | "livePresence" | "liveDemo"> {
  if (!demo) return { liveRooms: {}, livePresence: {}, liveDemo: false };
  const now = Date.now();
  return {
    liveDemo: true,
    liveRooms: {
      [docId]: {
        doc_id: docId,
        title: "Architecture Specification",
        members: [
          { ...PREVIEW_NOOR, path: "lan", rtt_ms: 3 },
          { ...PREVIEW_KAI, path: "relay", rtt_ms: 84 },
        ],
        queued_changes: 0,
        joining: false,
        invited_by: null,
        away: 0,
      },
    },
    livePresence: {
      [docId]: [
        {
          ...PREVIEW_NOOR,
          node_id: bodyNode,
          field: "body",
          anchor: 15,
          head: 39,
          typing: false,
          active_at_ms: now,
        },
        {
          ...PREVIEW_KAI,
          node_id: titleNode,
          field: "title",
          anchor: 4,
          head: 4,
          typing: false,
          active_at_ms: now - 10_000,
        },
      ],
    },
  };
}

/** Live sessions stopped in the preview, to continue them as Weft does. */
const liveSessions = new Map<DocumentId, { room: RoomStatus; expired: boolean }>();

/** A joined code containing "expired" stands for one its giver replaces later. */
let previewCodeExpires = false;

const liveListeners = new Set<(event: LiveEvent) => void>();
let liveDemoTimer: number | null = null;

function emitLive(event: LiveEvent): void {
  for (const listener of liveListeners) listener(structuredClone(event));
}

/** In `?live=demo`, Noor's caret wanders through the body so cursors and fading can be seen. */
function tickLiveDemo(): void {
  for (const [docId, peers] of Object.entries(state.livePresence)) {
    const noor = peers.find((p) => p.peer_id === PREVIEW_NOOR.peer_id);
    if (!noor || noor.node_id === null) continue;
    const body = state.trees[docId]?.nodes[noor.node_id]?.body ?? "";
    if (Math.random() < 0.5) continue;
    const head = Math.min(body.length, ((noor.head ?? 0) + 7) % Math.max(1, body.length));
    noor.anchor = head;
    noor.head = head;
    noor.typing = Math.random() < 0.6;
    noor.active_at_ms = Date.now();
    emitLive({ type: "presence", doc_id: docId, peers });
  }
}

function previewInviteFor(docId: DocumentId): string {
  return `weft:preview-${docId}`;
}

let state: PreviewState = createDefaultPreviewState();

export function resetPreviewMock(): void {
  liveSessions.clear();
  previewCodeExpires = false;
  state = createDefaultPreviewState();
}

function nextSyntheticId(prefix: string): string {
  state.nextIdCounter += 1;
  return `${prefix}-${state.nextIdCounter}`;
}

export const previewMock = {
  async getWorkspaceSnapshot(): Promise<WorkspaceSnapshot> {
    const activeId = state.profile ? state.activeDocId : null;
    const tree = activeId ? (state.trees[activeId] ?? null) : null;
    const digest =
      activeId && state.profile && state.studyMode === "Review"
        ? (state.digests[activeId] ?? null)
        : null;
    return {
      local_profile: state.profile,
      active_doc_id: activeId,
      projected_tree: tree ? structuredClone(tree) : null,
      review_digest: digest ? structuredClone(digest) : null,
      checkpoint_baseline_heads: activeId
        ? (state.baselines[activeId] ?? null)
        : null,
      study_mode: state.studyMode,
      local_listen_addr: state.localListenAddr,
      mdns_enabled: state.mdnsEnabled,
    };
  },

  async listDocuments(): Promise<DocumentSummary[]> {
    return structuredClone(state.docs);
  },

  async createDocument(title: string): Promise<DocumentId> {
    const docId = nextSyntheticId("preview-doc");
    const head = `head${state.nextIdCounter}`;
    state.docs.push({
      doc_id: docId,
      title: title.trim() || "Untitled Document",
      current_heads: [head],
      last_seen_heads: [head],
      review_state: "Reviewed",
      shared_for_session: false,
    });
    state.trees[docId] = {
      heads: [head],
      has_uncommitted_ops: false,
      roots: [],
      nodes: {},
      tombstones: {},
      anomalies: [],
    };
    state.digests[docId] = {
      doc_id: docId,
      from_heads: [head],
      target_heads: [head],
      solo_local_nodes_excluded: 0,
      entries: [],
      document_rename: null,
    };
    state.baselines[docId] = [head];
    state.activeDocId = docId;
    return docId;
  },

  async renameDocument(docId: DocumentId, title: string): Promise<string> {
    const trimmed = title.trim();
    if (!trimmed) {
      throw {
        code: "InvalidOperation",
        message: "Document title cannot be blank.",
        recoverable: true,
      };
    }
    const doc = state.docs.find((d) => d.doc_id === docId);
    if (!doc) {
      throw { code: "DocumentNotFound", message: `Document ${docId} was not found.`, recoverable: true };
    }
    doc.title = trimmed;
    return trimmed;
  },

  async deleteDocument(docId: DocumentId): Promise<void> {
    if (!state.docs.some((d) => d.doc_id === docId)) {
      throw { code: "DocumentNotFound", message: `Document ${docId} was not found.`, recoverable: true };
    }
    state.docs = state.docs.filter((d) => d.doc_id !== docId);
    delete state.trees[docId];
    delete state.digests[docId];
    delete state.baselines[docId];
    if (state.activeDocId === docId) {
      state.activeDocId = null;
    }
  },

  async openDocument(docId: DocumentId): Promise<ProjectedTree> {
    state.activeDocId = docId;
    const tree = state.trees[docId];
    if (!tree) {
      throw { code: "DocumentNotFound", message: `Document ${docId} was not found.`, recoverable: true };
    }
    return structuredClone(tree);
  },

  async addNode(params: {
    docId: DocumentId;
    parentId: NodeId | null;
    title: string;
    body: string;
    afterSibling: NodeId | null;
  }): Promise<NodeId> {
    const tree = state.trees[params.docId];
    if (!tree) {
      throw { code: "DocumentNotFound", message: "Document not found.", recoverable: true };
    }
    const id = nextSyntheticId("preview-node");
    tree.nodes[id] = {
      id,
      parent_id: params.parentId,
      raw_parent_id: params.parentId,
      order_key: `k${state.nextIdCounter}`,
      title: params.title.trim(),
      body: params.body,
      children: [],
      rescued: false,
      cycle_broken: false,
    };
    if (params.parentId && tree.nodes[params.parentId]) {
      tree.nodes[params.parentId].children.push(id);
    } else {
      tree.roots.push(id);
    }
    return id;
  },

  async editNodeBody(docId: DocumentId, nodeId: NodeId, body: string): Promise<void> {
    const node = state.trees[docId]?.nodes[nodeId];
    if (node?.body_blocks) {
      throw {
        code: "InvalidOperation",
        message: "This section has formatting; edit it in the section editor.",
        recoverable: true,
      };
    }
    if (node) {
      node.body = body;
    }
  },

  async editNodeBodyBlocks(
    docId: DocumentId,
    nodeId: NodeId,
    blocks: BodyBlock[],
    _base: BodyBlock[] | null = null
  ): Promise<BodyBlock[] | null> {
    checkBlocks(blocks);
    const node = state.trees[docId]?.nodes[nodeId];
    if (node) {
      Object.assign(node, projectWrite(!!node.body_blocks, blocks));
    }
    return null;
  },

  async getDocumentView(docId: DocumentId): Promise<DocumentView> {
    const tree = await previewMock.getProjectedTree(docId);
    const digest =
      state.profile && state.studyMode === "Review" ? (state.digests[docId] ?? null) : null;
    return {
      projected_tree: tree,
      review_digest: digest ? structuredClone(digest) : null,
      checkpoint_baseline_heads: state.baselines[docId] ?? null,
    };
  },

  async getProjectedTree(docId: DocumentId): Promise<ProjectedTree> {
    const tree = state.trees[docId];
    if (!tree) {
      throw { code: "DocumentNotFound", message: `Document ${docId} was not found.`, recoverable: true };
    }
    return structuredClone(tree);
  },

  async renameNode(docId: DocumentId, nodeId: NodeId, title: string): Promise<void> {
    const node = state.trees[docId]?.nodes[nodeId];
    if (node) {
      node.title = title.trim();
    }
  },

  async settleClash(
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ): Promise<void> {
    const node = state.trees[docId]?.nodes[nodeId];
    const entry = state.digests[docId]?.entries.find((e) => e.node_id === nodeId);
    const clash = entry?.clashes?.find((c) => c.id === clashId);
    const chosen = choice === "Both" ? clash?.both : clash?.versions[choice.Version]?.text;
    if (!node || !entry || !clash || chosen === undefined) {
      throw {
        code: "InvalidOperation",
        message: "These words have changed since the review opened.",
        recoverable: true,
      };
    }
    const blocks = structuredClone(node.body_blocks ?? plainBlocks(node.body));
    const span = blocks.flatMap((b) => b.spans).find((s) => s.text.includes(clash.now));
    if (span) span.text = span.text.replace(clash.now, chosen);
    Object.assign(node, projectWrite(!!node.body_blocks, blocks));
    entry.clashes = entry.clashes?.filter((c) => c !== clash);
  },

  async deleteNodeSubtree(docId: DocumentId, nodeId: NodeId): Promise<void> {
    const tree = state.trees[docId];
    if (!tree || !tree.nodes[nodeId]) return;
    const node = tree.nodes[nodeId];
    if (node.parent_id && tree.nodes[node.parent_id]) {
      tree.nodes[node.parent_id].children = tree.nodes[node.parent_id].children.filter(
        (id) => id !== nodeId
      );
    } else {
      tree.roots = tree.roots.filter((id) => id !== nodeId);
    }
    const removeSubtree = (id: NodeId) => {
      const n = tree.nodes[id];
      if (!n) return;
      for (const childId of n.children) removeSubtree(childId);
      tree.tombstones[id] = {
        id,
        last_parent_id: n.parent_id,
        title: n.title,
        body: n.body,
      };
      delete tree.nodes[id];
    };
    removeSubtree(nodeId);
  },

  async moveNode(params: {
    docId: DocumentId;
    nodeId: NodeId;
    newParent: NodeId | null;
    afterSibling: NodeId | null;
  }): Promise<void> {
    const tree = state.trees[params.docId];
    const node = tree?.nodes[params.nodeId];
    if (!tree || !node) return;
    if (node.parent_id && tree.nodes[node.parent_id]) {
      tree.nodes[node.parent_id].children = tree.nodes[node.parent_id].children.filter(
        (id) => id !== params.nodeId
      );
    } else {
      tree.roots = tree.roots.filter((id) => id !== params.nodeId);
    }
    node.parent_id = params.newParent;
    if (params.newParent && tree.nodes[params.newParent]) {
      tree.nodes[params.newParent].children.push(params.nodeId);
    } else {
      tree.roots.push(params.nodeId);
    }
  },

  async reorderNode(params: {
    docId: DocumentId;
    nodeId: NodeId;
    prevSibling: NodeId | null;
    nextSibling: NodeId | null;
  }): Promise<void> {
    const tree = state.trees[params.docId];
    const node = tree?.nodes[params.nodeId];
    if (!tree || !node) return;
    const list = node.parent_id ? tree.nodes[node.parent_id]?.children : tree.roots;
    if (!list) return;
    const filtered = list.filter((id) => id !== params.nodeId);
    let insertIdx = filtered.length;
    if (params.nextSibling) {
      const idx = filtered.indexOf(params.nextSibling);
      if (idx !== -1) insertIdx = idx;
    } else if (params.prevSibling) {
      const idx = filtered.indexOf(params.prevSibling);
      if (idx !== -1) insertIdx = idx + 1;
    }
    filtered.splice(insertIdx, 0, params.nodeId);
    if (node.parent_id && tree.nodes[node.parent_id]) {
      tree.nodes[node.parent_id].children = filtered;
    } else {
      tree.roots = filtered;
    }
  },

  async setLocalProfile(displayName: string): Promise<LocalProfile> {
    const trimmed = displayName.trim();
    if (!trimmed) {
      throw { code: "InvalidOperation", message: "Display name cannot be blank.", recoverable: true };
    }
    state.profile = {
      local_user_id: state.profile?.local_user_id ?? "70000000-0000-4000-8000-000000000001",
      actor_id_hex: state.profile?.actor_id_hex ?? "a418f2c091b3",
      display_name: trimmed,
      updated_at_ms: Date.now(),
    };
    if (!state.activeDocId && state.docs.length > 0) {
      state.activeDocId = state.docs[0].doc_id;
    }
    return structuredClone(state.profile);
  },

  async addRationaleCheckpoint(params: {
    docId: DocumentId;
    startHeads: string[] | null;
    endHeads: string[] | null;
    note: string;
  }): Promise<CheckpointId> {
    if (!params.note.trim()) {
      throw { code: "EmptyRationaleNote", message: "Rationale note cannot be empty.", recoverable: true };
    }
    state.baselines[params.docId] =
      state.trees[params.docId]?.heads ?? state.baselines[params.docId] ?? [];
    return nextSyntheticId("preview-cp");
  },

  async computeDigest(docId: DocumentId): Promise<DiffDigest> {
    return structuredClone(
      state.digests[docId] ?? {
        doc_id: docId,
        from_heads: [],
        target_heads: [],
        solo_local_nodes_excluded: 0,
        entries: [],
        document_rename: null,
      }
    );
  },

  async markReviewed(docId: DocumentId, targetHeads: string[]): Promise<void> {
    const doc = state.docs.find((d) => d.doc_id === docId);
    if (doc) {
      doc.last_seen_heads = [...targetHeads];
      doc.review_state = "Reviewed";
    }
    if (state.digests[docId]) {
      state.digests[docId] = {
        ...state.digests[docId],
        from_heads: [...targetHeads],
        entries: [],
        document_rename: null,
      };
    }
  },

  async setDocShared(docId: DocumentId, shared: boolean): Promise<void> {
    const doc = state.docs.find((d) => d.doc_id === docId);
    if (doc) doc.shared_for_session = shared;
  },

  async toggleMdns(enabled: boolean): Promise<boolean> {
    state.mdnsEnabled = enabled;
    return state.mdnsEnabled;
  },

  async listDiscoveredPeers(): Promise<DiscoveredPeer[]> {
    return state.mdnsEnabled
      ? [{ instance_name: "Marcus Laptop", address: { host: "192.168.1.42", port: 45124 } }]
      : [];
  },

  async fetchPeerCatalog(_peer: PeerAddress): Promise<SharedDocSummary[]> {
    return [
      {
        doc_id: "8f4b2a10-3e1c-4d2b-9a88-010203040599",
        title: "Field Evaluation Notes (Peer)",
        head_count: 4,
      },
      {
        doc_id: "8f4b2a10-3e1c-4d2b-9a88-010203040501",
        title: "Architecture Specification",
        head_count: 6,
      },
    ];
  },

  async syncWithPeer(_peer: PeerAddress, docId: DocumentId): Promise<SyncSessionOutcome> {
    return {
      doc_id: docId,
      rounds_completed: 2,
      bytes_sent: 512,
      bytes_received: 768,
      converged: true,
      new_heads: state.trees[docId]?.heads ?? [],
    };
  },

  async exportWeftArchive(): Promise<void> {
    return undefined;
  },

  async importWeftArchive(): Promise<OpenedDocument> {
    return { doc_id: state.docs[0]?.doc_id ?? nextSyntheticId("preview-doc"), already_here: true };
  },

  async setStudyMode(mode: StudyMode): Promise<StudyMode> {
    state.studyMode = mode;
    return state.studyMode;
  },

  async liveGo(docId: DocumentId, fresh = false): Promise<LiveSession> {
    const doc = state.docs.find((d) => d.doc_id === docId);
    if (!doc) {
      throw { code: "DocumentNotFound", message: `Document ${docId} was not found.`, recoverable: true };
    }
    const earlier = fresh ? undefined : liveSessions.get(docId);
    if (earlier?.expired) {
      return {
        doc_id: docId,
        invite: null,
        start: "expired",
        invited_by: earlier.room.invited_by,
        people: 0,
      };
    }
    const known = state.liveRooms[docId] ?? earlier?.room;
    if (!state.liveRooms[docId]) {
      liveSessions.delete(docId);
      state.liveRooms[docId] = known ?? {
        doc_id: docId,
        title: doc.title,
        members: [],
        queued_changes: 0,
        joining: false,
        invited_by: null,
        away: 0,
      };
      emitLive({ type: "status", ...state.liveRooms[docId] });
    }
    return {
      doc_id: docId,
      invite: previewInviteFor(docId),
      start: !known ? "new" : known.invited_by ? "rejoined" : "resumed",
      invited_by: known?.invited_by ?? null,
      people: known?.members.length ?? 0,
    };
  },

  async previewInvite(code: string): Promise<InvitePreview> {
    const trimmed = code.trim();
    if (!trimmed.startsWith("weft:") || trimmed.length < 12) {
      throw {
        code: "InvalidOperation",
        message: "That is not a Weft invite code. Check that all of it was copied.",
        recoverable: true,
      };
    }
    const known = state.docs.find((d) => trimmed === previewInviteFor(d.doc_id));
    return {
      doc_id: known?.doc_id ?? "preview-joined-doc",
      title: known?.title ?? "Hackathon Plan",
      inviter_name: "Avery Chen",
      already_here: Boolean(known),
    };
  },

  async liveJoin(code: string): Promise<DocumentId> {
    const preview = await previewMock.previewInvite(code);
    const docId = preview.doc_id;
    if (!state.docs.some((d) => d.doc_id === docId)) {
      const head = `head${++state.nextIdCounter}`;
      const nodeId = nextSyntheticId("preview-node");
      state.docs.push({
        doc_id: docId,
        title: preview.title,
        current_heads: [head],
        last_seen_heads: [head],
        review_state: "Reviewed",
        shared_for_session: false,
      });
      state.trees[docId] = {
        heads: [head],
        has_uncommitted_ops: false,
        roots: [nodeId],
        nodes: {
          [nodeId]: {
            id: nodeId,
            parent_id: null,
            raw_parent_id: null,
            order_key: "a0",
            title: "Catering",
            body: "Pizza for 40, vegan option for 12.",
            children: [],
            rescued: false,
            cycle_broken: false,
          },
        },
        tombstones: {},
        anomalies: [],
      };
      state.digests[docId] = {
        doc_id: docId,
        from_heads: [head],
        target_heads: [head],
        solo_local_nodes_excluded: 0,
        entries: [],
        document_rename: null,
      };
      state.baselines[docId] = [head];
    }
    state.liveRooms[docId] = {
      doc_id: docId,
      title: preview.title,
      members: [
        { peer_id: "preview-peer-avery", name: "Avery Chen", actor_hex: "9d21c4e8b07a", path: "lan", rtt_ms: 2 },
      ],
      queued_changes: 0,
      joining: false,
      invited_by: "Avery Chen",
      away: 0,
    };
    previewCodeExpires = code.includes("expired");
    state.activeDocId = docId;
    emitLive({ type: "status", ...state.liveRooms[docId] });
    emitLive({ type: "joined", doc_id: docId });
    return docId;
  },

  async liveStop(docId: DocumentId): Promise<void> {
    const room = state.liveRooms[docId];
    if (room) {
      liveSessions.set(docId, { room, expired: Boolean(room.invited_by) && previewCodeExpires });
    }
    delete state.liveRooms[docId];
    delete state.livePresence[docId];
    emitLive({ type: "closed", doc_id: docId });
  },

  async liveInvite(docId: DocumentId): Promise<string | null> {
    return state.liveRooms[docId] ? previewInviteFor(docId) : null;
  },

  async liveResetInvite(docId: DocumentId): Promise<string> {
    if (!state.liveRooms[docId]) {
      throw { code: "InvalidOperation", message: "This document is not live.", recoverable: true };
    }
    state.liveRooms[docId].members = [];
    state.liveRooms[docId].invited_by = null;
    state.livePresence[docId] = [];
    emitLive({ type: "status", ...state.liveRooms[docId] });
    emitLive({ type: "presence", doc_id: docId, peers: [] });
    return `${previewInviteFor(docId)}-${++state.nextIdCounter}`;
  },

  async liveOverview(): Promise<LiveOverview> {
    const rooms = Object.values(state.liveRooms);
    return {
      endpoint_id: rooms.length > 0 ? "preview-endpoint" : null,
      rooms: structuredClone(rooms),
    };
  },

  async livePresence(docId: DocumentId): Promise<PeerPresence[]> {
    return structuredClone(state.livePresence[docId] ?? []);
  },

  async liveUpdatePresence(_docId: DocumentId, _update: PresenceUpdate): Promise<void> {},

  onLiveEvent(callback: (event: LiveEvent) => void): () => void {
    liveListeners.add(callback);
    if (state.liveDemo && liveDemoTimer === null && typeof window !== "undefined") {
      liveDemoTimer = window.setInterval(tickLiveDemo, 1200);
    }
    return () => {
      liveListeners.delete(callback);
      if (liveListeners.size === 0 && liveDemoTimer !== null) {
        window.clearInterval(liveDemoTimer);
        liveDemoTimer = null;
      }
    };
  },
};
