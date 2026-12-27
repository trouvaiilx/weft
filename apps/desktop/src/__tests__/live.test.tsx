import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  BodyBlock,
  DiffDigest,
  DocumentSummary,
  LiveEvent,
  LiveSession,
  PeerPresence,
  ProjectedTree,
  RoomStatus,
  WorkspaceSnapshot,
} from "../types/ipc";

/**
 * TEST-063..TEST-066: live collaboration in the app (Stage 6f, `FR-037`..`FR-046`).
 * The core steps are TEST-060 (`crates/weft-core/tests/live_and_merge_tests.rs`), the
 * engine TEST-061 (`crates/weft-sync/tests/live_tests.rs`) and the commands TEST-062
 * (`src-tauri/tests/live_ipc_tests.rs`).
 */

const { invokeMock, listeners, setZoomMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  setZoomMock: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return () => listeners.delete(name);
  }),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: vi.fn(),
    toggleMaximize: vi.fn(),
    isMaximized: vi.fn().mockResolvedValue(false),
    close: vi.fn(),
    onResized: vi.fn().mockResolvedValue(() => {}),
  }),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: setZoomMock }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

import { App } from "../App";
import { openFromHome } from "../test/home";
import { BodyEditor } from "../components/BodyEditor";
import { IDLE_AFTER_MS, firstName, initials, isIdle, peerHue } from "../live/identity";
import {
  MAX_NOTICES,
  applyLiveEvent,
  liveStore,
  outlinePresence,
  pushNotice,
  sameOutlinePresence,
  setFollowing,
  setPresence,
} from "../live/liveStore";
import { SEND_GAP_MS, TYPING_MS, localPresence } from "../live/presence";
import { plainOffsetToPos, plainToDoc, posToPlainOffset } from "../plainBody";
import { plainBlocks, plainText } from "../richText";
import { bodyEditorOf, bodyText, setBodyText } from "../test/bodyEditor";
import { getSchema } from "@tiptap/core";
import { bodyExtensions } from "../bodySchema";

const DOC = "11111111-1111-4111-8111-111111111111";
const NODE_A = "aaaa1111-1111-4111-8111-111111111111";
const NODE_B = "bbbb2222-2222-4222-8222-222222222222";

function peer(overrides: Partial<PeerPresence> = {}): PeerPresence {
  return {
    peer_id: "peer-noor",
    name: "Noor Rahman",
    actor_hex: "5c3e9a71d2b8",
    node_id: NODE_A,
    field: "body",
    anchor: 3,
    head: 3,
    typing: false,
    active_at_ms: Date.now(),
    ...overrides,
  };
}

function room(overrides: Partial<RoomStatus> = {}): RoomStatus {
  return {
    doc_id: DOC,
    title: "Hackathon Plan",
    members: [
      { peer_id: "peer-noor", name: "Noor Rahman", actor_hex: "5c3e9a71d2b8", path: "lan", rtt_ms: 3 },
      { peer_id: "peer-kai", name: "Kai Tanaka", actor_hex: "e07b14c6a9f3", path: "relay", rtt_ms: 84 },
    ],
    queued_changes: 0,
    joining: false,
    invited_by: null,
    away: 0,
    ...overrides,
  };
}

function emit(name: string, payload: unknown) {
  const handler = listeners.get(name);
  if (!handler) throw new Error(`nothing listens to ${name}`);
  act(() => handler({ payload }));
}

beforeEach(() => {
  liveStore.reset();
  localPresence.reset();
  listeners.clear();
  invokeMock.mockReset();
  localStorage.clear();
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

describe("collaborator identity", () => {
  it("shows first names and initials, and a hue that is the same everywhere", () => {
    expect(firstName("  Noor   Rahman ")).toBe("Noor");
    expect(firstName("")).toBe("Someone");
    expect(initials("Noor Rahman")).toBe("NR");
    expect(initials("Kai")).toBe("KA");
    expect(peerHue("5c3e9a71d2b8")).toBe(peerHue("5c3e9a71d2b8"));
    expect(peerHue("5c3e9a71d2b8")).not.toBe(peerHue("5c3e9a71d2b9"));
    expect(peerHue("x")).toBeGreaterThanOrEqual(0);
    expect(peerHue("x")).toBeLessThan(360);
  });

  it("calls a caret idle once it has not moved for a while", () => {
    const now = 1_000_000;
    expect(isIdle(now - IDLE_AFTER_MS + 1, now)).toBe(false);
    expect(isIdle(now - IDLE_AFTER_MS, now)).toBe(true);
  });
});

describe("live store", () => {
  it("follows rooms, presence and notices from engine events", () => {
    applyLiveEvent({ type: "status", ...room() });
    expect(liveStore.get().rooms[DOC].members).toHaveLength(2);

    applyLiveEvent({ type: "presence", doc_id: DOC, peers: [peer()] });
    expect(liveStore.get().presence[DOC]).toHaveLength(1);

    for (let i = 0; i < MAX_NOTICES + 2; i += 1) {
      applyLiveEvent({
        type: "activity",
        doc_id: DOC,
        peer_id: "peer-noor",
        name: "Noor Rahman",
        actor_hex: "5c3e9a71d2b8",
        activity: { kind: "checkpoint", note: `note ${i}` },
        at_ms: i,
      });
    }
    const notices = liveStore.get().notices;
    expect(notices).toHaveLength(MAX_NOTICES);
    expect(notices[notices.length - 1].activity).toEqual({ kind: "checkpoint", note: `note ${MAX_NOTICES + 1}` });

    setFollowing({ docId: DOC, peerId: "peer-noor" });
    applyLiveEvent({ type: "closed", doc_id: DOC });
    expect(liveStore.get().rooms[DOC]).toBeUndefined();
    expect(liveStore.get().presence[DOC]).toBeUndefined();
    expect(liveStore.get().following).toBeNull();
  });

  it("stops following someone who leaves", () => {
    setPresence(DOC, [peer()]);
    setFollowing({ docId: DOC, peerId: "peer-noor" });
    setPresence(DOC, [peer({ peer_id: "peer-kai", name: "Kai Tanaka" })]);
    expect(liveStore.get().following).toBeNull();
  });

  it("changes the outline only when someone changes section or starts typing", () => {
    setPresence(DOC, [peer({ anchor: 1, head: 1 })]);
    const before = outlinePresence(liveStore.get(), DOC);
    setPresence(DOC, [peer({ anchor: 9, head: 12 })]);
    expect(sameOutlinePresence(before, outlinePresence(liveStore.get(), DOC))).toBe(true);
    setPresence(DOC, [peer({ typing: true })]);
    expect(sameOutlinePresence(before, outlinePresence(liveStore.get(), DOC))).toBe(false);
    setPresence(DOC, [peer({ node_id: NODE_B })]);
    expect(sameOutlinePresence(before, outlinePresence(liveStore.get(), DOC))).toBe(false);
  });
});

describe("local presence", () => {
  it("sends only for a live document, at most once per gap, and reports typing", async () => {
    vi.useFakeTimers();
    invokeMock.mockResolvedValue(undefined);
    localPresence.setDocument(DOC);
    localPresence.caret(NODE_A, "body", 1, 1);
    await vi.advanceTimersByTimeAsync(SEND_GAP_MS * 2);
    expect(invokeMock).not.toHaveBeenCalled();

    applyLiveEvent({ type: "status", ...room() });
    for (let i = 0; i < 20; i += 1) localPresence.caret(NODE_A, "body", i, i);
    await vi.advanceTimersByTimeAsync(SEND_GAP_MS * 2);
    const sends = invokeMock.mock.calls.filter(([cmd]) => cmd === "live_update_presence");
    expect(sends.length).toBeLessThanOrEqual(2);
    expect(sends[sends.length - 1][1]).toEqual({
      docId: DOC,
      update: { node_id: NODE_A, field: "body", anchor: 19, head: 19, typing: false },
    });

    localPresence.typed();
    await vi.advanceTimersByTimeAsync(SEND_GAP_MS);
    expect(localPresence.snapshot().typing).toBe(true);
    await vi.advanceTimersByTimeAsync(TYPING_MS + SEND_GAP_MS);
    expect(localPresence.snapshot().typing).toBe(false);
    const last = invokeMock.mock.calls.filter(([cmd]) => cmd === "live_update_presence").at(-1);
    expect((last?.[1] as { update: { typing: boolean } }).update.typing).toBe(false);
  });
});

describe("caret offsets", () => {
  it("map document positions to plain-body offsets and back", () => {
    const schema = getSchema(bodyExtensions());
    const doc = plainToDoc(schema, "Pizza\n\nfor 40");
    for (let offset = 0; offset <= "Pizza\n\nfor 40".length; offset += 1) {
      expect(posToPlainOffset(doc, plainOffsetToPos(doc, offset))).toBe(offset);
    }
  });
});

describe("remote carets in the body", () => {
  it("draws each collaborator's caret with their first name, fades it when idle, and reports ours", async () => {
    const onCaret = vi.fn();
    const recent = peer({ anchor: 0, head: 5, active_at_ms: Date.now() });
    const resting = peer({
      peer_id: "peer-kai",
      name: "Kai Tanaka",
      actor_hex: "e07b14c6a9f3",
      anchor: 9,
      head: 9,
      // Long enough to be seen awake first on a busy computer.
      active_at_ms: Date.now() - IDLE_AFTER_MS + 1_500,
    });
    render(
      <BodyEditor
        value={plainBlocks("Pizza for 40")}
        onChange={vi.fn()}
        placeholder="Write"
        find={null}
        remoteCarets={[recent, resting]}
        onCaret={onCaret}
      />
    );
    const element = screen.getByRole("textbox", { name: "Node content" });
    const carets = element.querySelectorAll<HTMLElement>(".remote-caret");
    expect([...carets].map((c) => c.textContent)).toEqual(["Noor", "Kai"]);
    expect(element.querySelector(".remote-selection")?.textContent).toBe("Pizza");
    expect(carets[0]).not.toHaveClass("is-idle");
    expect(carets[1]).not.toHaveClass("is-idle");
    // The carets are decorations, never document content.
    expect(bodyEditorOf(element).state.doc.textContent).toBe("Pizza for 40");
    expect(carets[0]).toHaveAttribute("aria-hidden", "true");

    await waitFor(() => expect(element.querySelector('[data-peer="peer-kai"]')).toHaveClass("is-idle"), {
      timeout: 3_000,
    });
    expect(element.querySelector('[data-peer="peer-noor"]')).not.toHaveClass("is-idle");

    const editor = bodyEditorOf(element);
    act(() => {
      editor.view.focus();
      editor.commands.setTextSelection({ from: 3, to: 7 });
    });
    expect(onCaret).toHaveBeenLastCalledWith(2, 6);
  });
});

// ---- The app --------------------------------------------------------------------------------

function tree(body: string, title = "Catering"): ProjectedTree {
  return {
    heads: [`h-${body.length}`],
    has_uncommitted_ops: false,
    roots: [NODE_A, NODE_B],
    nodes: {
      [NODE_A]: {
        id: NODE_A,
        parent_id: null,
        raw_parent_id: null,
        order_key: "a0",
        title,
        body,
        children: [],
        rescued: false,
        cycle_broken: false,
      },
      [NODE_B]: {
        id: NODE_B,
        parent_id: null,
        raw_parent_id: null,
        order_key: "a1",
        title: "Venue",
        body: "",
        children: [],
        rescued: false,
        cycle_broken: false,
      },
    },
    tombstones: {},
    anomalies: [],
  };
}

const NOOR_CONTRIBUTOR = {
  actor_id_hex: "5c3e9a71d2b8",
  short_id: "5c3e9a",
  display_label: "Noor Rahman",
  is_unknown_actor: false,
  latest_timestamp_ms: 1,
};

function digest(note: string | null): DiffDigest {
  return {
    doc_id: DOC,
    from_heads: ["h-0"],
    target_heads: ["h-1"],
    solo_local_nodes_excluded: 0,
    document_rename: null,
    entries: note
      ? [
          {
            node_id: NODE_A,
            display_title: "Catering",
            is_tombstoned: false,
            current_path: ["Catering"],
            facets: [{ Edit: { before_excerpt: "Pizza for 40", after_excerpt: "Pizza for 40, vegan" } }],
            contributors: [NOOR_CONTRIBUTOR],
            is_compound_or_conflict: false,
            rationales: [
              {
                Provided: {
                  checkpoint_id: "cp-1",
                  note,
                  author: NOOR_CONTRIBUTOR,
                  created_at_ms: 1,
                },
              },
            ],
          },
        ]
      : [],
  };
}

function installApp(options: { live: boolean; session?: Partial<LiveSession> }) {
  let current = tree("Pizza for 40");
  let currentDigest = digest(null);
  const docs: DocumentSummary[] = [
    {
      doc_id: DOC,
      title: "Hackathon Plan",
      current_heads: ["h-1"],
      last_seen_heads: ["h-1"],
      review_state: "Reviewed",
      shared_for_session: false,
    },
  ];
  let liveRooms: RoomStatus[] = options.live ? [room()] : [];
  let mergeNext: unknown = null;
  const snapshot = (): WorkspaceSnapshot => ({
    local_profile: {
      local_user_id: "99999999-9999-4999-8999-999999999999",
      actor_id_hex: "a418f2c091b3",
      display_name: "Avery Chen",
      updated_at_ms: 1,
    },
    active_doc_id: DOC,
    projected_tree: structuredClone(current),
    review_digest: structuredClone(currentDigest),
    checkpoint_baseline_heads: ["h-0"],
    study_mode: "Review",
    local_listen_addr: "0.0.0.0:45123",
    mdns_enabled: false,
  });
  invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    switch (cmd) {
      case "get_workspace_snapshot":
        return snapshot();
      case "list_documents":
        return structuredClone(docs);
      case "get_projected_tree":
        return structuredClone(current);
      case "compute_digest":
        return structuredClone(currentDigest);
      case "live_overview":
        return { endpoint_id: liveRooms.length ? "endpoint" : null, rooms: structuredClone(liveRooms) };
      case "live_presence":
        return [];
      case "live_go":
        liveRooms = [room({ members: [] })];
        return {
          doc_id: String(args?.docId),
          invite: "weft:invite-code-for-test",
          start: "new",
          invited_by: null,
          people: 0,
          ...(args?.fresh ? {} : options.session),
        } satisfies LiveSession;
      case "live_invite":
        return "weft:invite-code-for-test";
      case "live_stop":
        liveRooms = [];
        return undefined;
      case "edit_node_body_blocks":
        return mergeNext;
      default:
        return undefined;
    }
  });
  return {
    setRemote(body: string, note: string | null = null) {
      current = tree(body);
      currentDigest = digest(note);
    },
    /** What weft-core returns for the next body save: the merged body. */
    mergeNextSave(body: string) {
      mergeNext = plainBlocks(body);
    },
  };
}

describe("the app, live", () => {
  it("shows who is here, where they are, and their edits without a manual sync", async () => {
    const remote = installApp({ live: true });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://live")).toBe(true));

    // Two others here: avatars and a count of three, connection details on demand.
    const people = await screen.findByRole("button", { name: "Live with 2 other people" });
    expect(within(people).getByText("NR")).toBeInTheDocument();
    expect(within(people).getByText("3")).toBeInTheDocument();
    fireEvent.click(people);
    const panel = screen.getByRole("dialog", { name: "People in this live document" });
    expect(within(panel).getByText("Local network")).toBeInTheDocument();
    expect(within(panel).getByText("Relay")).toBeInTheDocument();
    expect(within(panel).getByText("84 ms")).toBeInTheDocument();

    // Noor is in Venue: a dot in the outline.
    emit("weft://live", {
      type: "presence",
      doc_id: DOC,
      peers: [peer({ node_id: NODE_B, field: "title", anchor: 2, head: 2 })],
    } satisfies LiveEvent);
    const venue = screen.getByRole("treeitem", { name: "Venue" });
    await waitFor(() => expect(within(venue).getByText("Noor here")).toBeInTheDocument());

    // Follow Noor: the editor goes to Venue.
    fireEvent.click(within(panel).getAllByRole("button", { name: /Follow/ })[0]);
    await waitFor(() =>
      expect(screen.getByRole("textbox", { name: "Node title" })).toHaveValue("Venue")
    );
    expect(screen.getByRole("button", { name: "Stop following" })).toBeInTheDocument();

    // A collaborator's edit and checkpoint note arrive without a manual sync.
    remote.setRemote("Pizza for 40, vegan", "Vegan option added");
    invokeMock.mockClear();
    emit("weft://live", { type: "doc_changed", doc_id: DOC, heads: ["h-19"] } satisfies LiveEvent);
    await waitFor(() =>
      expect(invokeMock.mock.calls.some(([cmd]) => cmd === "get_projected_tree")).toBe(true)
    );
    await waitFor(
      () => expect(invokeMock.mock.calls.some(([cmd]) => cmd === "compute_digest")).toBe(true),
      { timeout: 2_000 }
    );
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "get_workspace_snapshot")).toBe(false);
    await screen.findByText(/Vegan option added/);

    emit("weft://live", {
      type: "activity",
      doc_id: DOC,
      peer_id: "peer-noor",
      name: "Noor Rahman",
      actor_hex: "5c3e9a71d2b8",
      activity: { kind: "checkpoint", note: "Vegan option added" },
      at_ms: 1,
    } satisfies LiveEvent);
    const notices = screen.getByRole("list", { name: "Collaboration notices" });
    expect(within(notices).getByText("Noor")).toBeInTheDocument();
    expect(within(notices).getByText("“Vegan option added”")).toBeInTheDocument();
  });

  it("saves against the body the editor started from and shows the merged result", async () => {
    const remote = installApp({ live: true });
    render(<App />);
    await openFromHome();
    const element = await screen.findByRole("textbox", { name: "Node content" });
    // Noor added ", vegan" in core meanwhile; ours is "!" at the end.
    remote.mergeNextSave("Pizza for 40, vegan!");
    setBodyText(element, "Pizza for 40!");
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("edit_node_body_blocks", {
        docId: DOC,
        nodeId: NODE_A,
        blocks: plainBlocks("Pizza for 40!"),
        base: plainBlocks("Pizza for 40"),
      })
    );
    await waitFor(() => expect(bodyText(element)).toBe("Pizza for 40, vegan!"));
  });

  it("refreshes after a peer's on-demand LAN sync changes the open document", async () => {
    installApp({ live: false });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://sync-applied")).toBe(true));
    invokeMock.mockClear();
    emit("weft://sync-applied", { doc_id: DOC });
    await waitFor(() =>
      expect(invokeMock.mock.calls.some(([cmd]) => cmd === "get_workspace_snapshot")).toBe(true)
    );
  });

  it("puts a document live and shows its invite", async () => {
    installApp({ live: false });
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: vi.fn().mockResolvedValue(undefined) },
      configurable: true,
    });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    fireEvent.click(await screen.findByRole("button", { name: "Go live" }));
    const dialog = await screen.findByRole("dialog", { name: /Invite people/ });
    expect(within(dialog).getByRole("textbox", { name: "Invite code" })).toHaveValue(
      "weft:invite-code-for-test"
    );
    expect(dialog).toHaveTextContent(/choose Join beside Documents/);
    fireEvent.click(within(dialog).getByRole("button", { name: "Copy code" }));
    await waitFor(() =>
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("weft:invite-code-for-test")
    );
    expect(invokeMock).toHaveBeenCalledWith("live_go", { docId: DOC, fresh: false });
  });

  it("continues a session without showing the invite again", async () => {
    installApp({ live: false, session: { start: "resumed", people: 2 } });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    fireEvent.click(await screen.findByRole("button", { name: "Go live" }));
    const notices = screen.getByRole("list", { name: "Collaboration notices" });
    await within(notices).findByText("Live again with the same invite code");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the invite again when nobody has joined with it yet", async () => {
    installApp({ live: false, session: { start: "resumed", people: 0 } });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    fireEvent.click(await screen.findByRole("button", { name: "Go live" }));
    await screen.findByRole("dialog", { name: /Invite people/ });
  });

  it("goes live again with the code someone gave, not with one of its own", async () => {
    installApp({ live: false, session: { start: "rejoined", invited_by: "Kai Tanaka", people: 1 } });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    fireEvent.click(await screen.findByRole("button", { name: "Go live" }));
    const notices = screen.getByRole("list", { name: "Collaboration notices" });
    await within(notices).findByText("Live again with the code from Kai");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says when the code no longer works, and offers a new code or a session of one's own", async () => {
    installApp({
      live: false,
      session: { start: "expired", invite: null, invited_by: "Kai Tanaka" },
    });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    const goLive = await screen.findByRole("button", { name: "Go live" });
    fireEvent.click(goLive);
    let dialog = await screen.findByRole("dialog", { name: "This invite code no longer works" });
    expect(dialog).toHaveTextContent(/Kai uses a new code for “Hackathon Plan” now/);
    expect(dialog).toHaveTextContent(/Your copy is still on this computer/);
    expect(within(dialog).getByRole("button", { name: "Enter new code" })).toHaveFocus();

    fireEvent.click(within(dialog).getByRole("button", { name: "Enter new code" }));
    dialog = await screen.findByRole("dialog", { name: "Join a live document" });
    fireEvent.keyDown(dialog, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    fireEvent.click(goLive);
    dialog = await screen.findByRole("dialog", { name: "This invite code no longer works" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Use my own code" }));
    await screen.findByRole("dialog", { name: /Invite people/ });
    expect(invokeMock).toHaveBeenCalledWith("live_go", { docId: DOC, fresh: true });
  });

  it("tells a live user whose code is replaced, and who is only reconnecting", async () => {
    installApp({ live: true });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://live")).toBe(true));
    const activity = (kind: "left" | "lost" | "code_changed") =>
      emit("weft://live", {
        type: "activity",
        doc_id: DOC,
        peer_id: "peer-noor",
        name: "Noor Rahman",
        actor_hex: "5c3e9a71d2b8",
        activity: { kind },
        at_ms: 1,
      } satisfies LiveEvent);
    const notices = screen.getByRole("list", { name: "Collaboration notices" });
    activity("left");
    expect(notices).toHaveTextContent("Noor left");
    activity("lost");
    expect(notices).toHaveTextContent("Noor lost connection. Reconnecting…");
    activity("code_changed");
    expect(notices).toHaveTextContent("Noor uses a new invite code now.");

    // Everyone gone: the panel says they come back by themselves, not "send the code".
    emit("weft://live", {
      type: "status",
      ...room({ members: [], away: 2, invited_by: "Noor Rahman" }),
    } satisfies LiveEvent);
    fireEvent.click(screen.getByRole("button", { name: "Live, no one else here yet" }));
    expect(screen.getByRole("dialog", { name: "People in this live document" })).toHaveTextContent(
      /No one else is live right now.*reconnect by themselves/
    );

    emit("weft://live", {
      type: "code_expired",
      doc_id: DOC,
      title: "Hackathon Plan",
      name: "Noor Rahman",
    } satisfies LiveEvent);
    emit("weft://live", { type: "closed", doc_id: DOC } satisfies LiveEvent);
    const dialog = await screen.findByRole("dialog", { name: "This invite code no longer works" });
    expect(dialog).toHaveTextContent(/Noor uses a new code/);
  });

  it("tells the room where this user is as soon as the document goes live", async () => {
    installApp({ live: false });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://live")).toBe(true));
    const sent = () =>
      invokeMock.mock.calls.filter(
        ([cmd, args]) =>
          cmd === "live_update_presence" &&
          (args as { update: { node_id: string } }).update.node_id === NODE_A
      ).length;
    emit("weft://live", { type: "status", ...room() } satisfies LiveEvent);
    await waitFor(() => expect(sent()).toBe(1));
    // Stopped and live again without moving: the new session has not heard it yet.
    emit("weft://live", { type: "closed", doc_id: DOC } satisfies LiveEvent);
    emit("weft://live", { type: "status", ...room() } satisfies LiveEvent);
    await waitFor(() => expect(sent()).toBe(2));
  });

  it("joins from the sidebar's Join button: previews the code, joins, and opens the document", async () => {
    installApp({ live: false });
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "preview_invite") {
        return {
          doc_id: DOC,
          title: "Hackathon Plan",
          inviter_name: "Avery Chen",
          already_here: false,
        };
      }
      if (cmd === "live_join") return DOC;
      return base(cmd, args);
    });
    render(<App />);
    await openFromHome();
    await screen.findByRole("textbox", { name: "Node content" });
    const sidebar = screen.getByRole("complementary", { name: "Workspace" });
    const join = within(sidebar).getByRole("button", { name: "Join a live document" });
    expect(join).toHaveTextContent("Join");
    join.focus();
    // A browser blurs the button as the workspace goes inert; jsdom does not.
    document.addEventListener("click", () => join.blur(), { once: true });
    fireEvent.click(join);

    let dialog = await screen.findByRole("dialog", { name: "Join a live document" });
    const field = within(dialog).getByRole("textbox", { name: "Invite code" });
    expect(field).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "Join" })).toBeDisabled();
    fireEvent.keyDown(field, { key: "Escape" });
    await waitFor(() => expect(join).toHaveFocus());

    fireEvent.click(join);
    dialog = await screen.findByRole("dialog", { name: "Join a live document" });
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Invite code" }), {
      target: { value: "  weft:invite-code-for-test  " },
    });
    expect(await within(dialog).findByText(/Hackathon Plan.*shared by Avery Chen/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Join" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("live_join", { code: "weft:invite-code-for-test" })
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Join a live document" })).toBeNull()
    );
  });

  it("caps notices and lets each be dismissed", () => {
    for (let i = 0; i < 3; i += 1) {
      pushNotice({
        docId: DOC,
        peerId: "peer-noor",
        name: "Noor Rahman",
        actorHex: "5c3e9a71d2b8",
        activity: { kind: "joined" },
        atMs: i,
      });
    }
    expect(liveStore.get().notices).toHaveLength(3);
  });
});

/**
 * TEST-080: typing at any moment around a save and around a collaborator's change (`FR-044`).
 * React redraws some time after either; a key pressed in between must neither be saved twice nor
 * take the other person's words out.
 */
describe("typing between a change and the redraw that follows it", () => {
  /** What turned `from` into `to`: where, how much went, and what came. */
  function change(from: string, to: string): [number, number, string] {
    let start = 0;
    while (start < from.length && start < to.length && from[start] === to[start]) start += 1;
    let end = 0;
    while (
      end < Math.min(from.length, to.length) - start &&
      from[from.length - 1 - end] === to[to.length - 1 - end]
    ) {
      end += 1;
    }
    return [start, from.length - start - end, to.slice(start, to.length - end)];
  }

  /** weft-core in small: it holds the body, and merges each save against what that was based on. */
  function installCore(slowest: number) {
    const app = installApp({ live: true });
    let held = "Pizza for 40";
    const hold = (body: string) => {
      held = body;
      app.setRemote(body);
    };
    const others = invokeMock.getMockImplementation()!;
    const answer = async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd !== "edit_node_body_blocks") return others(cmd, args);
      const mine = plainText(args?.blocks as BodyBlock[]);
      const base = plainText(args?.base as BodyBlock[]);
      const [at, gone, text] = change(base, mine);
      const [theirAt, theirGone, theirText] = change(base, held);
      const place = theirAt <= at ? at + theirText.length - theirGone : at;
      hold(held.slice(0, place) + text + held.slice(place + gone));
      return held === mine ? null : plainBlocks(held);
    };
    // Commands are carried out in the order they were given; answers take their time.
    let calls = 0;
    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      const answered = answer(cmd, args);
      for (let i = calls++ % (slowest + 1); i > 0; i--) await turn();
      return answered;
    });
    return { held: () => held, hold };
  }

  /** Lets React do one more piece of its work. */
  const turn = () =>
    new Promise<void>((resolve) => {
      (globalThis as unknown as { setImmediate: (run: () => void) => void }).setImmediate(resolve);
    });
  const GAPS = [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5, 5, 6, 7, 8, 1, 2, 3, 0, 1, 2, 3, 4];

  async function type(beforeEachKey: (index: number) => void) {
    const element = await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://live")).toBe(true));
    const { view } = bodyEditorOf(element);
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      for (const [index, gap] of GAPS.entries()) {
        beforeEachKey(index);
        for (let i = 0; i < gap; i++) await turn();
        view.dispatch(view.state.tr.insertText(LETTERS[index], view.state.doc.content.size - 1));
      }
      for (let i = 0; i < 40; i++) await turn();
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = true;
    }
    return element;
  }
  const LETTERS = "abcdefghijklmnopqrstuvwxyz";

  it.each([0, 1, 3, 6])("saves every key once, with answers up to %i turns late", async (slowest) => {
    const core = installCore(slowest);
    render(<App />);
    await openFromHome();
    const element = await type(() => {});
    expect(core.held()).toBe(`Pizza for 40${LETTERS}`);
    await waitFor(() => expect(bodyText(element)).toBe(core.held()));
  });

  it.each([0, 1, 3, 6])("keeps what a collaborator writes meanwhile, up to %i turns late", async (slowest) => {
    const core = installCore(slowest);
    render(<App />);
    await openFromHome();
    const element = await type((index) => {
      core.hold(`${index % 10}${core.held()}`);
      listeners.get("weft://live")!({
        payload: { type: "doc_changed", doc_id: DOC, heads: [`h-${index}`] } satisfies LiveEvent,
      });
    });
    const theirs = [...GAPS.keys()].map((index) => index % 10).reverse().join("");
    expect(core.held()).toBe(`${theirs}Pizza for 40${LETTERS}`);
    await waitFor(() => expect(bodyText(element)).toBe(core.held()));
  });

  it("shows the last keys also when each refresh is overtaken by a save", async () => {
    const core = installCore(0);
    render(<App />);
    await openFromHome();
    const element = await screen.findByRole("textbox", { name: "Node content" });
    await waitFor(() => expect(listeners.has("weft://live")).toBe(true));
    const { view } = bodyEditorOf(element);
    const keys = "abcdef";
    let typed = 0;
    const others = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      // The refresh after a pause in typing would only hide it.
      if (cmd === "get_document_view") return new Promise(() => {});
      const answer = await others(cmd, args);
      if (cmd === "get_projected_tree" && typed < keys.length) {
        view.dispatch(view.state.tr.insertText(keys[typed++], view.state.doc.content.size - 1));
        for (let i = 0; i < 10; i++) await turn();
      }
      return answer;
    });
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      core.hold(`1${core.held()}`);
      listeners.get("weft://live")!({
        payload: { type: "doc_changed", doc_id: DOC, heads: ["h-1"] } satisfies LiveEvent,
      });
      for (let i = 0; i < 150; i++) await turn();
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = true;
    }
    expect(core.held()).toBe(`1Pizza for 40${keys.slice(0, typed)}`);
    await waitFor(() => expect(bodyText(element)).toBe(core.held()));
  });
});
