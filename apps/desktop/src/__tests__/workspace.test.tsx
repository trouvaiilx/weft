import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { bodyText, selectBodyText, setBodyText } from "../test/bodyEditor";
import type {
  BodyBlock,
  DocumentSummary,
  ProjectedTree,
  StudyMode,
  WorkspaceSnapshot,
  DocumentView,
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
  setZoomMock,
} = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  openDialogMock: vi.fn(),
  saveDialogMock: vi.fn(),
  minimizeMock: vi.fn().mockResolvedValue(undefined),
  toggleMaximizeMock: vi.fn().mockResolvedValue(undefined),
  isMaximizedMock: vi.fn().mockResolvedValue(false),
  closeWindowMock: vi.fn().mockResolvedValue(undefined),
  onResizedMock: vi.fn().mockResolvedValue(() => {}),
  setZoomMock: vi.fn().mockResolvedValue(undefined),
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
  getCurrentWebview: () => ({ setZoom: setZoomMock }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: openDialogMock,
  save: saveDialogMock,
}));

import { plainBlocks, plainText, projectWrite } from "../richText";
import { App } from "../App";
import { chargeAndPress } from "../test/charge";
import { createFromHome, openFromHome } from "../test/home";

function buildFixtureState(overrides?: {
  localProfileNull?: boolean;
  studyMode?: StudyMode;
  /** Adds a peer's document rename to the open document's review digest. */
  documentRename?: boolean;
}) {
  const studyMode: StudyMode = overrides?.studyMode ?? "Review";
  const doc1 = "11111111-1111-4111-8111-111111111111";
  const doc2 = "22222222-2222-4222-8222-222222222222";
  const nodeRootA = "aaaa1111-1111-4111-8111-111111111111";
  const nodeChildA1 = "bbbb2222-2222-4222-8222-222222222222";
  const nodeRootB = "cccc3333-3333-4333-8333-333333333333";

  let profile = overrides?.localProfileNull
    ? null
    : {
        local_user_id: "99999999-9999-4999-8999-999999999999",
        actor_id_hex: "a418f2c091b3",
        display_name: "Alice",
        updated_at_ms: 1700000000000,
      };

  let currentMode: StudyMode = studyMode;
  let activeDocId: string | null = doc1;

  const docs: DocumentSummary[] = [
    {
      doc_id: doc1,
      title: "Architecture Spec",
      current_heads: ["head0002"],
      last_seen_heads: ["head0001"],
      review_state: { Unreviewed: { unreviewed_change_count: 2 } },
      shared_for_session: true,
    },
    {
      doc_id: doc2,
      title: "Field Notes",
      current_heads: ["head0003"],
      last_seen_heads: ["head0003"],
      review_state: "Reviewed",
      shared_for_session: false,
    },
  ];

  const trees: Record<string, ProjectedTree> = {
    [doc1]: {
      heads: ["head0002"],
      has_uncommitted_ops: false,
      roots: [nodeRootA, nodeRootB],
      nodes: {
        [nodeRootA]: {
          id: nodeRootA,
          parent_id: null,
          raw_parent_id: null,
          order_key: "a0",
          title: "Overview",
          body: "Initial architecture overview body.",
          children: [nodeChildA1],
          rescued: false,
          cycle_broken: false,
        },
        [nodeChildA1]: {
          id: nodeChildA1,
          parent_id: nodeRootA,
          raw_parent_id: nodeRootA,
          order_key: "a0",
          title: "CRDT Semantics",
          body: "Nested child section details.",
          children: [],
          rescued: false,
          cycle_broken: false,
        },
        [nodeRootB]: {
          id: nodeRootB,
          parent_id: null,
          raw_parent_id: null,
          order_key: "b0",
          title: "Transport Protocol",
          body: "WebSocket framing over LAN TCP.",
          children: [],
          rescued: false,
          cycle_broken: false,
        },
      },
      tombstones: {},
      anomalies: [],
    },
    [doc2]: {
      heads: ["head0003"],
      has_uncommitted_ops: false,
      roots: [],
      nodes: {},
      tombstones: {},
      anomalies: [],
    },
  };

  /** What `get_document_view` returns, and a snapshot includes for the active document. */
  const makeView = (docId: string): DocumentView => ({
    projected_tree: structuredClone(trees[docId]),
    review_digest:
      profile && currentMode === "Review" && docId === doc1
        ? {
            doc_id: doc1,
            from_heads: ["head0001"],
            target_heads: ["head0002"],
            solo_local_nodes_excluded: 0,
            document_rename: overrides?.documentRename
              ? {
                  old_title: "Architecture Draft",
                  new_title: "Architecture Spec",
                  contributors: [
                    {
                      actor_id_hex: "b820c1",
                      short_id: "b820c1",
                      display_label: "Bob",
                      is_unknown_actor: false,
                      latest_timestamp_ms: 1700000004000,
                    },
                  ],
                  is_conflict: false,
                  rationales: ["NotProvided"],
                }
              : null,
            entries: [
              {
                node_id: nodeChildA1,
                display_title: "CRDT Semantics",
                is_tombstoned: false,
                current_path: ["Overview", "CRDT Semantics"],
                facets: [
                  {
                    Edit: {
                      before_excerpt: "Draft",
                      after_excerpt: "Nested child section details.",
                    },
                  },
                ],
                contributors: [
                  {
                    actor_id_hex: "b820c1",
                    short_id: "b820c1",
                    display_label: "Bob",
                    is_unknown_actor: false,
                    latest_timestamp_ms: 1700000005000,
                  },
                ],
                is_compound_or_conflict: false,
                rationales: ["NotProvided"],
              },
            ],
          }
        : null,
    checkpoint_baseline_heads: profile ? ["head0001"] : null,
  });

  const makeSnapshot = (): WorkspaceSnapshot => ({
    local_profile: profile ? structuredClone(profile) : null,
    active_doc_id: profile ? activeDocId : null,
    ...(profile && activeDocId
      ? makeView(activeDocId)
      : { projected_tree: null, review_digest: null, checkpoint_baseline_heads: null }),
    study_mode: currentMode,
    local_listen_addr: "0.0.0.0:45123",
    mdns_enabled: false,
  });

  invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    switch (cmd) {
      case "get_workspace_snapshot":
        return makeSnapshot();
      case "get_document_view": {
        const docId = String(args?.docId);
        if (!trees[docId]) throw { code: "DocumentNotFound", message: "Not found.", recoverable: true };
        return makeView(docId);
      }
      case "list_documents":
        return [...docs];
      case "set_local_profile": {
        const displayName = String(args?.displayName ?? "").trim();
        profile = {
          local_user_id: "99999999-9999-4999-8999-999999999999",
          actor_id_hex: "a418f2c091b3",
          display_name: displayName,
          updated_at_ms: 1700000001000,
        };
        return profile;
      }
      case "set_study_mode": {
        currentMode = args?.mode as StudyMode;
        return currentMode;
      }
      case "create_document": {
        const newId = "33333333-3333-4333-8333-333333333333";
        const title = String(args?.title ?? "Untitled");
        docs.push({
          doc_id: newId,
          title,
          current_heads: ["head0004"],
          last_seen_heads: ["head0004"],
          review_state: "Reviewed",
          shared_for_session: false,
        });
        trees[newId] = {
          heads: ["head0004"],
          has_uncommitted_ops: false,
          roots: [],
          nodes: {},
          tombstones: {},
          anomalies: [],
        };
        activeDocId = newId;
        return newId;
      }
      case "open_document": {
        activeDocId = String(args?.docId);
        return trees[activeDocId];
      }
      case "add_node": {
        const docId = String(args?.docId);
        const parentId = (args?.parentId as string | null) ?? null;
        const title = String(args?.title ?? "New Node");
        const body = String(args?.body ?? "");
        const newId = `node-${Object.keys(trees[docId].nodes).length + 1}`;
        trees[docId].nodes[newId] = {
          id: newId,
          parent_id: parentId,
          raw_parent_id: parentId,
          order_key: "z0",
          title,
          body,
          children: [],
          rescued: false,
          cycle_broken: false,
        };
        if (parentId) {
          trees[docId].nodes[parentId].children.push(newId);
        } else {
          trees[docId].roots.push(newId);
        }
        return newId;
      }
      case "edit_node_body_blocks": {
        const docId = String(args?.docId);
        const node = trees[docId].nodes[String(args?.nodeId)];
        Object.assign(node, projectWrite(!!node.body_blocks, args?.blocks as BodyBlock[]));
        return undefined;
      }
      case "rename_node": {
        const docId = String(args?.docId);
        const nodeId = String(args?.nodeId);
        trees[docId].nodes[nodeId].title = String(args?.title ?? "");
        return undefined;
      }
      case "delete_node_subtree": {
        const docId = String(args?.docId);
        const nodeId = String(args?.nodeId);
        const node = trees[docId].nodes[nodeId];
        if (node?.parent_id) {
          trees[docId].nodes[node.parent_id].children = trees[docId].nodes[
            node.parent_id
          ].children.filter((id) => id !== nodeId);
        } else {
          trees[docId].roots = trees[docId].roots.filter((id) => id !== nodeId);
        }
        delete trees[docId].nodes[nodeId];
        return undefined;
      }
      case "move_node": {
        const docId = String(args?.docId);
        const nodeId = String(args?.nodeId);
        const newParent = (args?.newParent as string | null) ?? null;
        const oldParent = trees[docId].nodes[nodeId].parent_id;
        if (oldParent) {
          trees[docId].nodes[oldParent].children = trees[docId].nodes[
            oldParent
          ].children.filter((id) => id !== nodeId);
        } else {
          trees[docId].roots = trees[docId].roots.filter((id) => id !== nodeId);
        }
        trees[docId].nodes[nodeId].parent_id = newParent;
        if (newParent) {
          trees[docId].nodes[newParent].children.push(nodeId);
        } else {
          trees[docId].roots.push(nodeId);
        }
        return undefined;
      }
      case "reorder_node": {
        const docId = String(args?.docId);
        const nodeId = String(args?.nodeId);
        const prevSibling = (args?.prevSibling as string | null) ?? null;
        const nextSibling = (args?.nextSibling as string | null) ?? null;
        const node = trees[docId].nodes[nodeId];
        const list = node.parent_id ? trees[docId].nodes[node.parent_id].children : trees[docId].roots;
        const filtered = list.filter((id) => id !== nodeId);
        let idx = filtered.length;
        if (nextSibling) {
          const found = filtered.indexOf(nextSibling);
          if (found !== -1) idx = found;
        } else if (prevSibling) {
          const found = filtered.indexOf(prevSibling);
          if (found !== -1) idx = found + 1;
        }
        filtered.splice(idx, 0, nodeId);
        if (node.parent_id) {
          trees[docId].nodes[node.parent_id].children = filtered;
        } else {
          trees[docId].roots = filtered;
        }
        return undefined;
      }
      case "add_rationale_checkpoint":
        return "cp-0001";
      case "export_weft_archive":
        return undefined;
      case "rename_document": {
        const docId = String(args?.docId);
        const title = String(args?.title ?? "").trim();
        if (!title) {
          throw {
            code: "InvalidOperation",
            message: "Document title cannot be blank.",
            recoverable: true,
          };
        }
        const doc = docs.find((d) => d.doc_id === docId);
        if (!doc) {
          throw { code: "DocumentNotFound", message: "Document was not found.", recoverable: true };
        }
        doc.title = title;
        return title;
      }
      case "delete_document": {
        const docId = String(args?.docId);
        const index = docs.findIndex((d) => d.doc_id === docId);
        if (index === -1) {
          throw { code: "DocumentNotFound", message: "Document was not found.", recoverable: true };
        }
        docs.splice(index, 1);
        delete trees[docId];
        if (activeDocId === docId) activeDocId = null;
        return undefined;
      }
      case "import_weft_archive":
        return { doc_id: doc2, already_here: false };
      case "open_waiting_files":
        return { opened: [], failed: [] };
      default:
        return undefined;
    }
  });

  return { doc1, doc2, nodeRootA, nodeChildA1, nodeRootB };
}

describe("Weft Desktop 3-pane authoring shell", () => {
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
    vi.useRealTimers();
    cleanup();
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("requires non-blank LocalProfile on first run and saves via set_local_profile", async () => {
    buildFixtureState({ localProfileNull: true });
    render(<App />);

    const dialog = await screen.findByRole("dialog", {
      name: /display name/i,
    });
    const submitBtn = within(dialog).getByRole("button", {
      name: /continue/i,
    });
    const input = within(dialog).getByLabelText(/display name/i);

    fireEvent.change(input, { target: { value: "   " } });
    fireEvent.click(submitBtn);

    expect(invokeMock).not.toHaveBeenCalledWith(
      "set_local_profile",
      expect.anything()
    );
    expect(within(dialog).getByRole("alert")).toBeInTheDocument();

    fireEvent.change(input, { target: { value: "Elena Vance" } });
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_local_profile", {
        displayName: "Elena Vance",
      });
    });

    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: /display name/i })
      ).not.toBeInTheDocument();
    });
  });

  it("renders window controls, drag regions and the Settings dialog without StudyMode chrome banners", async () => {
    buildFixtureState({ studyMode: "Review" });
    const { container } = render(<App />);
    await openFromHome();

    const titlebar = await screen.findByRole("banner");
    // No title bar: the sidebar's top row and the pane header drag the window.
    expect(container.querySelector(".sidebar-top")).toHaveAttribute("data-tauri-drag-region");
    const header = container.querySelector(".pane-header") as HTMLElement;
    expect(header).toHaveAttribute("data-tauri-drag-region");
    expect(within(header).queryByText(/review mode/i)).not.toBeInTheDocument();
    expect(within(header).queryByText(/silentmerge/i)).not.toBeInTheDocument();
    const sidebar = screen.getByRole("complementary", { name: /workspace/i });
    expect(within(sidebar).queryByText(/^weft$/i)).not.toBeInTheDocument();

    fireEvent.click(within(titlebar).getByRole("button", { name: /minimize window/i }));
    fireEvent.click(within(titlebar).getByRole("button", { name: /maximize window/i }));
    fireEvent.click(within(titlebar).getByRole("button", { name: /close window/i }));

    await waitFor(() => {
      expect(minimizeMock).toHaveBeenCalledTimes(1);
      expect(toggleMaximizeMock).toHaveBeenCalledTimes(1);
      expect(closeWindowMock).toHaveBeenCalledTimes(1);
    });

    // Settings opens from the user's own row, at the bottom of the sidebar.
    const profile = within(container.querySelector(".sidebar-footer") as HTMLElement).getByRole(
      "button",
      { name: /settings/i }
    );
    expect(profile).toHaveTextContent("Alice");
    fireEvent.click(profile);
    const popover = await screen.findByRole("dialog", { name: /settings/i });
    expect(popover).toHaveAttribute("aria-modal", "true");
    expect(container.querySelector(".workspace-grid")).toHaveAttribute("inert");
    const nav = within(popover).getByRole("navigation", { name: /settings sections/i });

    // The user's own page comes first; the rest follow in the list.
    expect(within(nav).getAllByRole("button")[0]).toHaveTextContent("Profile");
    expect(within(nav).getByRole("button", { name: "Profile" })).toHaveAttribute("aria-current", "page");
    expect(within(popover).getByLabelText(/display name/i)).toBeInTheDocument();

    fireEvent.click(within(nav).getByRole("button", { name: /appearance/i }));
    fireEvent.click(within(popover).getByRole("button", { name: /dark theme/i }));
    expect(document.documentElement.dataset.theme).toBe("dark");

    fireEvent.click(within(nav).getByRole("button", { name: /local network/i }));
    expect(within(popover).getByText("0.0.0.0:45123")).toBeInTheDocument();
    fireEvent.click(within(popover).getByRole("button", { name: /copy/i }));
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith("0.0.0.0:45123");

    fireEvent.click(within(nav).getByRole("button", { name: /profile/i }));
    const nameInput = within(popover).getByLabelText(/display name/i);
    fireEvent.change(nameInput, { target: { value: "Dr. Alice" } });
    fireEvent.click(within(popover).getByRole("button", { name: /save name/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_local_profile", {
        displayName: "Dr. Alice",
      });
    });

    fireEvent.click(within(nav).getByRole("button", { name: /review/i }));
    fireEvent.click(within(popover).getByRole("radio", { name: /silentmerge/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("set_study_mode", {
        mode: "SilentMerge",
      });
    });

    await waitFor(() => {
      expect(container.querySelector(".provenance-thread-pip")).toBeNull();
    });

    fireEvent.click(within(popover).getByRole("button", { name: /close settings/i }));
    expect(screen.queryByRole("dialog", { name: /settings/i })).not.toBeInTheDocument();
    expect(container.querySelector(".workspace-grid")).not.toHaveAttribute("inert");
    expect(within(header).queryByText(/silentmerge/i)).not.toBeInTheDocument();
  });

  it("manages WorkspaceSidebar documents, .weft dialog actions, ARIA DocumentTree navigation, and StudyMode provenance markers", async () => {
    const fixture = buildFixtureState({ studyMode: "Review" });
    openDialogMock.mockResolvedValue("C:/exports/field-notes.weft");
    saveDialogMock.mockResolvedValue("C:/exports/arch-spec.weft");

    const { container } = render(<App />);
    await openFromHome();

    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    expect(within(sidebar).getByText(/unreviewed/i)).toBeInTheDocument();

    const tree = within(sidebar).getByRole("tree", { name: /document outline/i });
    const overviewItem = within(tree).getByRole("treeitem", { name: /overview/i });
    expect(overviewItem).toHaveAttribute("aria-expanded", "false");
    const collapsedRollupPip = overviewItem.querySelector(
      `[data-node-provenance="${fixture.nodeRootA}"]`
    );
    expect(collapsedRollupPip).not.toBeNull();
    expect(collapsedRollupPip).toHaveAttribute("data-provenance-rollup", "true");
    expect(collapsedRollupPip?.querySelector(".provenance-seg--edit")).not.toBeNull();

    overviewItem.focus();
    fireEvent.keyDown(overviewItem, { key: "ArrowRight" });
    expect(overviewItem).toHaveAttribute("aria-expanded", "true");
    expect(
      overviewItem.querySelector(`[data-node-provenance="${fixture.nodeRootA}"]`)
    ).toBeNull();

    const childItem = within(tree).getByRole("treeitem", {
      name: /crdt semantics/i,
    });
    expect(
      childItem.querySelector(`[data-node-provenance="${fixture.nodeChildA1}"]`)
    ).not.toBeNull();

    fireEvent.keyDown(overviewItem, { key: "ArrowDown" });
    expect(document.activeElement).toBe(childItem);

    fireEvent.keyDown(childItem, { key: "Enter" });
    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("CRDT Semantics");
    });

    fireEvent.keyDown(childItem, { key: "ArrowLeft" });
    expect(document.activeElement).toBe(overviewItem);
    fireEvent.keyDown(overviewItem, { key: "ArrowLeft" });
    expect(overviewItem).toHaveAttribute("aria-expanded", "false");
    expect(
      overviewItem.querySelector(`[data-node-provenance="${fixture.nodeRootA}"]`)
    ).not.toBeNull();

    // Export lives in the document row's ⋯ menu and its right-click menu.
    const archRow = within(sidebar)
      .getByRole("button", { name: /architecture spec/i })
      .closest("li") as HTMLElement;
    const archOptions = within(archRow).getByRole("button", { name: /document options/i });
    expect(archOptions).toHaveAttribute("aria-haspopup", "menu");
    fireEvent.click(archOptions);
    const docMenu = await screen.findByRole("menu");
    expect(archOptions).toHaveAttribute("aria-expanded", "true");
    expect(within(docMenu).getByRole("menuitem", { name: /share over lan/i })).toBeInTheDocument();
    fireEvent.click(within(docMenu).getByRole("menuitem", { name: /^export \.weft/i }));
    await waitFor(() => {
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(saveDialogMock).toHaveBeenCalledTimes(1);
      expect(invokeMock).toHaveBeenCalledWith("export_weft_archive", {
        docId: fixture.doc1,
        path: "C:/exports/arch-spec.weft",
        includeLastSeen: false,
      });
    });

    fireEvent.contextMenu(within(archRow).getByRole("button", { name: /architecture spec/i }));
    fireEvent.click(
      await screen.findByRole("menuitem", { name: /export with my review frontier/i })
    );
    await waitFor(() => {
      expect(saveDialogMock).toHaveBeenCalledTimes(2);
      expect(invokeMock).toHaveBeenCalledWith("export_weft_archive", {
        docId: fixture.doc1,
        path: "C:/exports/arch-spec.weft",
        includeLastSeen: true,
      });
    });

    fireEvent.click(within(sidebar).getByRole("button", { name: /documents menu/i }));
    fireEvent.click(await screen.findByRole("menuitem", { name: /import \.weft/i }));
    await waitFor(() => {
      expect(openDialogMock).toHaveBeenCalledTimes(1);
      expect(invokeMock).toHaveBeenCalledWith("import_weft_archive", {
        path: "C:/exports/field-notes.weft",
      });
    });

    await createFromHome("Lab Protocol");
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("create_document", {
        title: "Lab Protocol",
      });
    });

    fireEvent.click(within(sidebar).getByRole("button", { name: /architecture spec/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("open_document", {
        docId: fixture.doc1,
      });
    });

    fireEvent.click(screen.getByRole("button", { name: /settings/i }));
    const popover = await screen.findByRole("dialog", { name: /settings/i });
    fireEvent.change(within(popover).getByRole("searchbox", { name: /search settings/i }), {
      target: { value: "study" },
    });
    fireEvent.click(within(popover).getByRole("radio", { name: /silentmerge/i }));

    await waitFor(() => {
      expect(within(sidebar).queryByText(/unreviewed/i)).not.toBeInTheDocument();
      expect(container.querySelector(".provenance-thread-pip")).toBeNull();
      expect(
        screen.queryByRole("complementary", { name: /review digest/i })
      ).not.toBeInTheDocument();
    });
  });

  it("supports NodeEditor authoring, structural operations, delete confirmation, and rationale checkpoint", async () => {
    const fixture = buildFixtureState({ studyMode: "Review" });
    render(<App />);
    await openFromHome();

    const titleInput = await screen.findByLabelText(/node title/i);
    expect(titleInput).toHaveValue("Overview");

    const bodyInput = screen.getByLabelText(/node content/i);
    setBodyText(bodyInput, "Updated body text.");
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("edit_node_body_blocks", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
        blocks: plainBlocks("Updated body text."),
        base: expect.any(Array),
      });
    });

    fireEvent.change(titleInput, { target: { value: "System Overview" } });
    fireEvent.click(screen.getByRole("button", { name: /save title/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("rename_node", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
        title: "System Overview",
      });
    });

    fireEvent.click(screen.getByRole("button", { name: /add child/i }));
    const addSectionInput = screen.getByLabelText(/new section title/i);
    fireEvent.change(addSectionInput, { target: { value: "Child Draft" } });
    fireEvent.click(screen.getByRole("button", { name: /add section/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("add_node", {
        docId: fixture.doc1,
        parentId: fixture.nodeRootA,
        title: "Child Draft",
        body: "",
        afterSibling: null,
      });
    });

    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("Child Draft");
    });

    const breadcrumb = screen.getByRole("navigation", { name: /section path/i });
    fireEvent.click(within(breadcrumb).getByRole("button", { name: "System Overview" }));

    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("System Overview");
    });

    fireEvent.click(screen.getByRole("button", { name: /move down/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("reorder_node", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
        prevSibling: fixture.nodeRootB,
        nextSibling: null,
      });
    });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /move up/i })).not.toBeDisabled();
    });
    fireEvent.click(screen.getByRole("button", { name: /move up/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("reorder_node", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
        prevSibling: null,
        nextSibling: fixture.nodeRootB,
      });
    });

    const editorMain = screen.getByRole("main", { name: /editor/i });
    fireEvent.click(within(editorMain).getByRole("button", { name: /^add root$/i }));
    fireEvent.change(screen.getByLabelText(/new section title/i), {
      target: { value: "Appendix" },
    });
    fireEvent.click(screen.getByRole("button", { name: /add section/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("add_node", {
        docId: fixture.doc1,
        parentId: null,
        title: "Appendix",
        body: "",
        afterSibling: null,
      });
    });

    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("Appendix");
    });

    const treeForReSelect = screen.getByRole("tree", { name: /document outline/i });
    fireEvent.click(within(treeForReSelect).getByRole("treeitem", { name: "System Overview" }));
    await waitFor(() => {
      expect(screen.getByLabelText(/node title/i)).toHaveValue("System Overview");
    });

    const parentPicker = screen.getByRole("combobox", { name: /parent/i });
    fireEvent.click(parentPicker);
    fireEvent.click(
      within(screen.getByRole("listbox", { name: /parent/i })).getByRole("option", {
        name: "Transport Protocol",
      })
    );
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("move_node", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
        newParent: fixture.nodeRootB,
        afterSibling: null,
      });
    });

    const rationaleInput = screen.getByLabelText(/rationale note/i);
    fireEvent.change(rationaleInput, {
      target: { value: "Clarified sync ordering under overview" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: /save rationale checkpoint/i })
    );
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("add_rationale_checkpoint", {
        docId: fixture.doc1,
        startHeads: ["head0001"],
        endHeads: null,
        note: "Clarified sync ordering under overview",
      });
    });

    fireEvent.click(screen.getByRole("button", { name: /delete subtree/i }));
    expect(invokeMock).not.toHaveBeenCalledWith(
      "delete_node_subtree",
      expect.anything()
    );
    const confirmDelete = screen.getByRole("button", {
      name: /confirm delete/i,
    });
    fireEvent.click(confirmDelete);
    expect(invokeMock).not.toHaveBeenCalledWith("delete_node_subtree", expect.anything());
    chargeAndPress(confirmDelete);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("delete_node_subtree", {
        docId: fixture.doc1,
        nodeId: fixture.nodeRootA,
      });
    });
  });

  it("runs cleanly in standalone browser preview when __TAURI_INTERNALS__ is absent", async () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    render(<App />);
    await openFromHome();

    expect(await screen.findByRole("navigation", { name: /section path/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/node content/i)).toBeInTheDocument();
  });

  it("supports ?expand=all in standalone preview mode while hiding all provenance pips in SilentMerge", async () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    const originalUrl = window.location.pathname + window.location.search + window.location.hash;
    const { resetPreviewMock } = await import("../api/previewMock");

    try {
      window.history.replaceState(null, "", "/?expand=all");
      resetPreviewMock();
      const reviewRender = render(<App />);
      await openFromHome();

      const tree = await screen.findByRole("tree", { name: /document outline/i });
      const archRoot = within(tree).getByRole("treeitem", {
        name: /1\. offline-first architecture/i,
      });
      await waitFor(() => {
        expect(archRoot).toHaveAttribute("aria-expanded", "true");
      });
      expect(
        within(tree).getByRole("treeitem", { name: /1\.2 direct lan websocket sync/i })
      ).toBeInTheDocument();
      expect(
        within(tree).getByRole("treeitem", { name: /2\.1 honest contributor attribution/i })
      ).toBeInTheDocument();
      expect(
        reviewRender.container.querySelectorAll(".provenance-thread-pip").length
      ).toBeGreaterThanOrEqual(3);
      reviewRender.unmount();

      window.history.replaceState(null, "", "/?mode=SilentMerge&expand=all");
      resetPreviewMock();
      const silentRender = render(<App />);
      await openFromHome();

      const silentTree = await screen.findByRole("tree", { name: /document outline/i });
      await waitFor(() => {
        expect(
          within(silentTree).getByRole("treeitem", { name: /1\.2 direct lan websocket sync/i })
        ).toBeInTheDocument();
      });
      expect(silentRender.container.querySelector(".provenance-thread-pip")).toBeNull();
      silentRender.unmount();
    } finally {
      window.history.replaceState(null, "", originalUrl);
      resetPreviewMock();
    }
  });

  it("prevents rapid edit_node_body_blocks clobbering, surfaces failed saves, and reconciles auto-commit status after 700ms", async () => {
    const fixture = buildFixtureState({ studyMode: "Review" });
    const baseImpl = invokeMock.getMockImplementation()!;
    const deferredBodyEdits: Array<{
      body: string;
      resolve: () => void;
      reject: (err: unknown) => void;
    }> = [];
    let uncommittedOps = false;
    let backendDebounceTimer: ReturnType<typeof setTimeout> | null = null;

    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "edit_node_body_blocks") {
        const body = plainText(args?.blocks as BodyBlock[]);
        return new Promise<void>((resolve, reject) => {
          deferredBodyEdits.push({
            body,
            resolve: () => {
              void baseImpl(cmd, args);
              uncommittedOps = true;
              if (backendDebounceTimer) clearTimeout(backendDebounceTimer);
              backendDebounceTimer = setTimeout(() => {
                uncommittedOps = false;
              }, 600);
              resolve();
            },
            reject,
          });
        });
      }
      if (cmd === "get_workspace_snapshot" || cmd === "get_document_view") {
        const view = (await baseImpl(cmd, args)) as WorkspaceSnapshot | DocumentView;
        if (view.projected_tree) {
          view.projected_tree.has_uncommitted_ops = uncommittedOps;
        }
        return view;
      }
      return baseImpl(cmd, args);
    });

    render(<App />);
    await openFromHome();

    const bodyInput = await screen.findByLabelText(/node content/i);
    expect(bodyText(bodyInput)).toBe("Initial architecture overview body.");

    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

    // (a) Rapid typing: type "A", then "AB" before "A"'s IPC resolves
    setBodyText(bodyInput, "A");
    expect(bodyText(bodyInput)).toBe("A");
    expect(screen.getByText("Saving edits…")).toBeInTheDocument();

    setBodyText(bodyInput, "AB");
    expect(bodyText(bodyInput)).toBe("AB");

    expect(deferredBodyEdits.length).toBeGreaterThanOrEqual(1);
    expect(deferredBodyEdits[0].body).toBe("A");

    // Resolve "A" while "AB" is newer: the editor MUST stay "AB" and NOT clobber back to "A"
    await act(async () => {
      deferredBodyEdits[0].resolve();
      await Promise.resolve();
    });

    expect(bodyText(bodyInput)).toBe("AB");
    expect(screen.queryByText("Saved locally")).not.toBeInTheDocument();
    expect(screen.queryByText("Synced to local store")).not.toBeInTheDocument();

    // Resolve the latest "AB" edit
    const latestEdit = deferredBodyEdits[deferredBodyEdits.length - 1];
    expect(latestEdit.body).toBe("AB");
    await act(async () => {
      latestEdit.resolve();
      await Promise.resolve();
    });

    expect(bodyText(bodyInput)).toBe("AB");
    expect(screen.getByText("Auto-commit pending")).toBeInTheDocument();

    // (c) After 600ms backend commit + 700ms frontend reconciliation timer, clears to "Saved locally"
    await act(async () => {
      await vi.advanceTimersByTimeAsync(750);
    });

    expect(bodyText(bodyInput)).toBe("AB");
    expect(screen.queryByText("Auto-commit pending")).not.toBeInTheDocument();
    expect(screen.getByText("Saved locally")).toBeInTheDocument();
    expect(invokeMock).toHaveBeenCalledWith("edit_node_body_blocks", {
      docId: fixture.doc1,
      nodeId: fixture.nodeRootA,
      blocks: plainBlocks("AB"),
      base: expect.any(Array),
    });

    // (b) Rejecting edit_node_body_blocks preserves draftBody and does NOT fall back to "Synced to local store"
    const countBeforeReject = deferredBodyEdits.length;
    setBodyText(bodyInput, "ABC");
    expect(bodyText(bodyInput)).toBe("ABC");
    expect(deferredBodyEdits.length).toBe(countBeforeReject + 1);

    await act(async () => {
      deferredBodyEdits[countBeforeReject].reject({
        code: "PersistenceError",
        message: "Disk write failed",
        recoverable: true,
      });
      await Promise.resolve();
    });

    expect(bodyText(bodyInput)).toBe("ABC");
    expect(screen.queryByText("Synced to local store")).not.toBeInTheDocument();
    expect(screen.getByText(/unsaved/i)).toBeInTheDocument();

    // Clicking Retry recovers from the failed save and reconciles back to "Saved locally"
    const retryBtn = screen.getByRole("button", { name: /retry/i });
    fireEvent.click(retryBtn);
    expect(deferredBodyEdits.length).toBe(countBeforeReject + 2);
    expect(deferredBodyEdits[countBeforeReject + 1].body).toBe("ABC");
    await act(async () => {
      deferredBodyEdits[countBeforeReject + 1].resolve();
      await Promise.resolve();
    });
    expect(screen.getByText("Auto-commit pending")).toBeInTheDocument();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(750);
    });
    expect(screen.getByText("Saved locally")).toBeInTheDocument();
  });

  it("handles WorkspaceSidebar add-root rejections inline without unhandled rejections", async () => {
    buildFixtureState({ studyMode: "Review" });
    const baseImpl = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "add_node") {
        throw {
          code: "PersistenceError",
          message: "Could not persist root section",
          recoverable: true,
        };
      }
      return baseImpl(cmd, args);
    });

    render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const addRootTrigger = within(sidebar).getByRole("button", { name: /add root/i });
    await waitFor(() => expect(addRootTrigger).toBeEnabled());

    fireEvent.click(addRootTrigger);
    const rootInput = within(sidebar).getByLabelText(/root section title/i);
    fireEvent.change(rootInput, { target: { value: "Blocked Section" } });
    fireEvent.click(within(sidebar).getByRole("button", { name: /^add$/i }));

    const alert = await within(sidebar).findByRole("alert");
    expect(alert).toHaveTextContent("Could not persist root section");
    expect(rootInput).toHaveValue("Blocked Section");
    expect(within(sidebar).getByRole("button", { name: /^add$/i })).not.toBeDisabled();
  });

  it("guards window control rejections, applies inert and modal Escape/focus handling, and resets emptyAddingRoot on doc change", async () => {
    buildFixtureState({ localProfileNull: true, studyMode: "Review" });
    minimizeMock.mockRejectedValueOnce(new Error("Minimize unavailable"));
    toggleMaximizeMock.mockRejectedValueOnce(new Error("Maximize unavailable"));
    closeWindowMock.mockRejectedValueOnce(new Error("Close blocked"));

    const { container } = render(<App />);

    // First-run modal autofocuses display name input, sets inert on background panes, and ignores Escape
    const profileDialog = await screen.findByRole("dialog", { name: /display name/i });
    const displayNameInput = within(profileDialog).getByLabelText(/display name/i);
    expect(document.activeElement).toBe(displayNameInput);
    expect(container.querySelector(".workspace-grid")).toHaveAttribute("inert");

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("dialog", { name: /display name/i })).toBeInTheDocument();

    fireEvent.change(displayNameInput, { target: { value: "Elena Vance" } });
    fireEvent.click(within(profileDialog).getByRole("button", { name: /continue/i }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /display name/i })).not.toBeInTheDocument();
    });
    expect(container.querySelector(".workspace-grid")).not.toHaveAttribute("inert");

    // Window controls absorb rejections safely
    const titlebar = screen.getByRole("banner");
    fireEvent.click(within(titlebar).getByRole("button", { name: /minimize window/i }));
    fireEvent.click(within(titlebar).getByRole("button", { name: /maximize window/i }));
    fireEvent.click(within(titlebar).getByRole("button", { name: /close window/i }));
    await waitFor(() => {
      expect(minimizeMock).toHaveBeenCalledTimes(1);
      expect(toggleMaximizeMock).toHaveBeenCalledTimes(1);
      expect(closeWindowMock).toHaveBeenCalledTimes(1);
    });
    expect(screen.getByRole("alert")).toHaveTextContent(/close blocked/i);
    fireEvent.click(screen.getByRole("button", { name: /dismiss alert/i }));

    // LAN Sync modal marks background inert, focuses Close, and closes on Escape
    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    const lanDialog = await screen.findByRole("dialog", { name: /lan sync/i });
    expect(container.querySelector(".workspace-grid")).toHaveAttribute("inert");
    expect(document.activeElement).toBe(
      within(lanDialog).getByRole("button", { name: /close/i })
    );
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /lan sync/i })).not.toBeInTheDocument();
    });
    expect(container.querySelector(".workspace-grid")).not.toHaveAttribute("inert");

    // Switching doc resets NodeEditor emptyAddingRoot state
    const sidebar = screen.getByRole("complementary", { name: /workspace/i });
    fireEvent.click(within(sidebar).getByRole("button", { name: /field notes/i }));

    const addRootBtn = await screen.findByRole("button", {
      name: /add root section/i,
    });
    fireEvent.click(addRootBtn);
    const emptyTitleInput = screen.getByLabelText(/new section title/i);
    fireEvent.change(emptyTitleInput, { target: { value: "Stale Draft" } });

    await createFromHome("Scratchpad");

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Scratchpad" })).toBeInTheDocument();
    });
    expect(screen.queryByLabelText(/new section title/i)).not.toBeInTheDocument();
    expect(
      within(screen.getByRole("main", { name: /editor/i })).getByRole("button", {
        name: /add root section/i,
      })
    ).toBeInTheDocument();
  });

  it("opens Settings as a centred dialog with search, fonts, accessibility and zoom by keyboard or Ctrl + scroll", async () => {
    buildFixtureState({ studyMode: "Review" });
    const { container } = render(<App />);
    await openFromHome();
    await screen.findByRole("banner");
    const trigger = screen.getByRole("button", { name: /settings/i });
    await waitFor(() => expect(setZoomMock).toHaveBeenCalledWith(1));

    // Ctrl + , opens Settings with focus in the search box.
    trigger.focus();
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: /settings/i });
    const search = within(dialog).getByRole("searchbox", { name: /search settings/i });
    expect(search).toHaveFocus();

    // Search filters rows across every section.
    fireEvent.change(search, { target: { value: "dyslexia" } });
    expect(
      within(dialog).getByRole("switch", { name: /dyslexia-friendly reading/i })
    ).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: /^interface font/i })).toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: /^zoom/i })).not.toBeInTheDocument();
    fireEvent.change(search, { target: { value: "qwertyuiop" } });
    expect(within(dialog).getByText(/no settings match/i)).toBeInTheDocument();
    // Escape in a filled search box clears it before it closes anything.
    fireEvent.keyDown(search, { key: "Escape" });
    expect(search).toHaveValue("");
    expect(screen.getByRole("dialog", { name: /settings/i })).toBeInTheDocument();

    // Interface and document fonts are separate choices.
    const nav = within(dialog).getByRole("navigation", { name: /settings sections/i });
    fireEvent.click(within(nav).getByRole("button", { name: /appearance/i }));
    fireEvent.click(within(dialog).getByRole("button", { name: /^interface font/i }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /opendyslexic/i }));
    await waitFor(() =>
      expect(document.documentElement.dataset.interfaceFont).toBe("opendyslexic")
    );
    fireEvent.click(within(dialog).getByRole("button", { name: /^document font/i }));
    const literata = await screen.findByRole("menuitemradio", { name: /literata/i });
    expect(literata).toHaveAttribute("aria-checked", "false");
    fireEvent.click(literata);
    await waitFor(() => expect(document.documentElement.dataset.documentFont).toBe("literata"));
    fireEvent.click(within(dialog).getByRole("button", { name: /^document text size/i }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /18 px/i }));
    await waitFor(() =>
      expect(document.documentElement.style.getPropertyValue("--document-font-size")).toBe(
        "18px"
      )
    );

    // Accessibility.
    fireEvent.click(within(nav).getByRole("button", { name: /accessibility/i }));
    fireEvent.click(within(dialog).getByRole("button", { name: /^motion/i }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /reduced/i }));
    await waitFor(() => expect(document.documentElement.dataset.motion).toBe("reduce"));
    fireEvent.click(within(dialog).getByRole("button", { name: /^contrast/i }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /increased/i }));
    await waitFor(() => expect(document.documentElement.dataset.contrast).toBe("more"));
    const spacing = within(dialog).getByRole("switch", { name: /relaxed reading spacing/i });
    fireEvent.click(spacing);
    expect(spacing).toHaveAttribute("aria-checked", "true");
    expect(document.documentElement.dataset.readingSpacing).toBe("relaxed");
    fireEvent.click(within(dialog).getByRole("switch", { name: /always show row actions/i }));
    expect(document.documentElement.dataset.rowActions).toBe("always");

    await waitFor(() =>
      expect(JSON.parse(localStorage.getItem("weft.displayPreferences") ?? "{}")).toMatchObject({
        interfaceFont: "opendyslexic",
        documentFont: "literata",
        documentTextSize: 18,
        motion: "reduce",
        contrast: "more",
        relaxedSpacing: true,
        rowActions: "always",
      })
    );

    // Escape closes Settings and hands focus back to its trigger.
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: /settings/i })).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
    expect(container.querySelector(".workspace-grid")).not.toHaveAttribute("inert");

    // Zoom by keyboard.
    setZoomMock.mockClear();
    fireEvent.keyDown(window, { key: "=", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1.1));
    expect(screen.getByText("110%")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "-", ctrlKey: true });
    fireEvent.keyDown(window, { key: "-", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(0.9));
    fireEvent.keyDown(window, { key: "0", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1));

    // Ctrl + scroll zooms and keeps the page from scrolling; plain scroll does not zoom.
    setZoomMock.mockClear();
    expect(fireEvent.wheel(window, { deltaY: 40 })).toBe(true);
    expect(fireEvent.wheel(window, { deltaY: -100, ctrlKey: true })).toBe(false);
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1.1));
    expect(setZoomMock).toHaveBeenCalledTimes(1);
    fireEvent.wheel(window, { deltaY: 100, ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1));
    fireEvent.wheel(window, { deltaY: 100, ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(0.9));
    fireEvent.click(screen.getByRole("button", { name: /^reset zoom$/i }));
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1));
    expect(JSON.parse(localStorage.getItem("weft.displayPreferences") ?? "{}").zoom).toBe(1);

    // LAN Sync from Settings replaces the dialog rather than stacking on it.
    fireEvent.click(trigger);
    const reopened = await screen.findByRole("dialog", { name: /settings/i });
    fireEvent.change(within(reopened).getByRole("searchbox", { name: /search settings/i }), {
      target: { value: "lan" },
    });
    fireEvent.click(within(reopened).getByRole("button", { name: /open lan sync/i }));
    expect(await screen.findByRole("dialog", { name: /lan sync/i })).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: /settings/i })).not.toBeInTheDocument();
  });

  it("keeps one zoom indicator through a run of steps and counter-scales it once the webview zoom lands", async () => {
    buildFixtureState({ studyMode: "Review" });
    const { container } = render(<App />);
    await openFromHome();
    await screen.findByRole("banner");
    await waitFor(() => expect(setZoomMock).toHaveBeenCalledWith(1));
    const layer = container.querySelector<HTMLElement>(".zoom-hud-layer");
    const pill = container.querySelector<HTMLElement>(".zoom-hud");
    if (!layer || !pill) throw new Error("zoom indicator missing");
    expect(layer).toHaveAttribute("data-state", "closed");
    expect(pill).toHaveAttribute("inert");

    fireEvent.keyDown(window, { key: "=", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1.1));
    expect(layer).toHaveAttribute("data-state", "open");
    expect(pill).not.toHaveAttribute("inert");
    expect(screen.getByText("Zoom 110%")).toHaveAttribute("role", "status");

    // The webview reports its new zoom with a resize; only then does the pill
    // counter-scale, so it never shows at the wrong size for a frame.
    expect(Number(pill.style.zoom)).toBeCloseTo(1);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    expect(Number(pill.style.zoom)).toBeCloseTo(1 / 1.1);
    expect(layer.style.getPropertyValue("--zoom-applied")).toBe("1.1");

    // The next step updates the same element in place: no remount, no re-pop.
    fireEvent.keyDown(window, { key: "=", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1.25));
    expect(container.querySelector(".zoom-hud")).toBe(pill);
    expect(pill).toHaveTextContent("125%");

    // At 100% Reset stays in place, dimmed, so the pill keeps its width.
    fireEvent.keyDown(window, { key: "0", ctrlKey: true });
    await waitFor(() => expect(setZoomMock).toHaveBeenLastCalledWith(1));
    expect(within(pill).getByRole("button", { name: /reset zoom/i })).toBeDisabled();

    // It eases out once zooming stops.
    await waitFor(() => expect(layer).toHaveAttribute("data-state", "closed"), {
      timeout: 2500,
    });
    expect(pill).toHaveAttribute("inert");
  });

  it("plays exit animations for dialogs, menus and the review drawer, handing focus back as closing starts", async () => {
    // jsdom runs no animations: a closing surface reports one exit animation
    // that the test ends, so the in-between state can be checked.
    let finishExit: () => void = () => {};
    const finishedExit = () =>
      new Promise<void>((resolve) => {
        finishExit = resolve;
      });
    let exitPromise = finishedExit();
    type Animated = Element & { getAnimations?: Element["getAnimations"] };
    (Element.prototype as Animated).getAnimations = function (this: Element) {
      return this.matches('[data-presence="closing"], [data-closing="true"]')
        ? ([{ animationName: "weft-modal-out", finished: exitPromise }] as unknown as Animation[])
        : [];
    };
    const endExit = async () => {
      await act(async () => {
        finishExit();
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      exitPromise = finishedExit();
    };

    try {
      buildFixtureState({ studyMode: "Review" });
      const { container } = render(<App />);
      await openFromHome();
      await screen.findByRole("banner");
      const grid = container.querySelector(".workspace-grid");

      // Settings: Escape gives focus back and frees the workspace at once,
      // while the dialog fades out over it.
      const trigger = screen.getByRole("button", { name: /settings/i });
      trigger.focus();
      fireEvent.keyDown(window, { key: ",", ctrlKey: true });
      const dialog = await screen.findByRole("dialog", { name: /settings/i });
      expect(dialog.closest(".presence")).toHaveAttribute("data-presence", "open");
      fireEvent.keyDown(window, { key: "Escape" });
      expect(dialog).toBeInTheDocument();
      expect(dialog.closest(".presence")).toHaveAttribute("data-presence", "closing");
      expect(dialog.closest(".presence")).toHaveAttribute("inert");
      expect(trigger).toHaveFocus();
      expect(grid).not.toHaveAttribute("inert");
      await endExit();
      expect(screen.queryByRole("dialog", { name: /settings/i })).toBeNull();

      // App menus shrink away; focus returns to the row that opened them.
      const sidebar = screen.getByRole("complementary", { name: /workspace/i });
      const archButton = within(sidebar).getByRole("button", { name: /architecture spec/i });
      archButton.focus();
      fireEvent.keyDown(archButton, { key: "F10", shiftKey: true });
      const menu = await screen.findByRole("menu");
      fireEvent.keyDown(menu, { key: "Escape" });
      expect(menu).toBeInTheDocument();
      expect(menu.closest(".presence")).toHaveAttribute("data-presence", "closing");
      expect(archButton).toHaveFocus();
      await endExit();
      expect(screen.queryByRole("menu")).toBeNull();

      // The review digest slides out before the editor takes its room; its
      // switch stays put in the pane header, so focus never has to move.
      const toggle = screen.getByRole("button", { name: /collapse review digest/i });
      const drawer = screen.getByRole("complementary", { name: /review digest/i });
      toggle.focus();
      fireEvent.click(toggle);
      expect(drawer.closest(".presence")).toHaveAttribute("data-presence", "closing");
      expect(toggle).toHaveAttribute("aria-expanded", "false");
      expect(toggle).toHaveAccessibleName("Expand review digest");
      await endExit();
      expect(screen.queryByRole("complementary", { name: /review digest/i })).toBeNull();
      expect(toggle).toHaveFocus();
      fireEvent.click(toggle);
      expect(screen.getByRole("complementary", { name: /review digest/i })).toBeInTheDocument();
    } finally {
      Reflect.deleteProperty(Element.prototype, "getAnimations");
    }
  });

  it("resizes the left sidebar by drag or keyboard, keeps the width, and resets on double-click", async () => {
    buildFixtureState({ studyMode: "Review" });
    localStorage.setItem("weft.sidebarWidth", "320");
    const first = render(<App />);
    await openFromHome();
    const handle = await screen.findByRole("separator", { name: /resize sidebar/i });
    const grid = first.container.querySelector<HTMLElement>(".workspace-grid");
    if (!grid) throw new Error("workspace grid missing");
    expect(handle).toHaveAttribute("aria-orientation", "vertical");
    expect(handle).toHaveAttribute("aria-controls", "workspace-sidebar");
    expect(document.getElementById("workspace-sidebar")).toHaveAttribute("aria-label", "Workspace");
    expect(handle).toHaveAttribute("aria-valuemin", "200");
    expect(handle).toHaveAttribute("aria-valuemax", "480");
    expect(handle).toHaveAttribute("aria-valuenow", "320");
    expect(handle).toHaveAttribute("tabindex", "0");
    expect(grid.style.getPropertyValue("--sidebar-width")).toBe("320px");

    // Keyboard: 16px steps, 64px with Shift, Home and End for the bounds.
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(handle).toHaveAttribute("aria-valuenow", "336");
    fireEvent.keyDown(handle, { key: "ArrowLeft", shiftKey: true });
    expect(handle).toHaveAttribute("aria-valuenow", "272");
    fireEvent.keyDown(handle, { key: "End" });
    expect(handle).toHaveAttribute("aria-valuenow", "480");
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(handle).toHaveAttribute("aria-valuenow", "480");
    fireEvent.keyDown(handle, { key: "Home" });
    expect(handle).toHaveAttribute("aria-valuenow", "200");
    expect(grid.style.getPropertyValue("--sidebar-width")).toBe("200px");
    expect(localStorage.getItem("weft.sidebarWidth")).toBe("200");

    // Drag: the grid follows the pointer at once; the width is kept on release.
    fireEvent.pointerDown(handle, { pointerId: 1, button: 0, clientX: 200 });
    expect(document.documentElement).toHaveAttribute("data-panel-resizing");
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 300 });
    expect(grid.style.getPropertyValue("--sidebar-width")).toBe("300px");
    expect(localStorage.getItem("weft.sidebarWidth")).toBe("200");
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 900 });
    expect(grid.style.getPropertyValue("--sidebar-width")).toBe("480px");
    fireEvent.pointerUp(handle, { pointerId: 1, clientX: 900 });
    expect(document.documentElement).not.toHaveAttribute("data-panel-resizing");
    expect(handle).toHaveAttribute("aria-valuenow", "480");
    expect(localStorage.getItem("weft.sidebarWidth")).toBe("480");

    // A press that doesn't move leaves the width alone.
    fireEvent.pointerDown(handle, { pointerId: 2, button: 0, clientX: 480 });
    fireEvent.pointerUp(handle, { pointerId: 2, clientX: 480 });
    expect(grid.style.getPropertyValue("--sidebar-width")).toBe("480px");

    // The width is kept for the next launch.
    first.unmount();
    const second = render(<App />);
    await openFromHome();
    const again = await screen.findByRole("separator", { name: /resize sidebar/i });
    expect(again).toHaveAttribute("aria-valuenow", "480");

    // Double-click puts the layout's default back and forgets the stored width.
    fireEvent.doubleClick(again);
    expect(localStorage.getItem("weft.sidebarWidth")).toBeNull();
    expect(again).toHaveAttribute("aria-valuenow", "264");
    expect(
      second.container.querySelector<HTMLElement>(".workspace-grid")?.style.getPropertyValue("--sidebar-width")
    ).toBe("");

    // A stored value outside the range is clamped; one that isn't a number is ignored.
    second.unmount();
    localStorage.setItem("weft.sidebarWidth", "9999");
    const third = render(<App />);
    await openFromHome();
    expect(await screen.findByRole("separator", { name: /resize sidebar/i })).toHaveAttribute(
      "aria-valuenow",
      "480"
    );
    third.unmount();
    localStorage.setItem("weft.sidebarWidth", "wide");
    render(<App />);
    await openFromHome();
    expect(await screen.findByRole("separator", { name: /resize sidebar/i })).toHaveAttribute(
      "aria-valuenow",
      "264"
    );
  });

  it("shows a cut-off document or section title in a pill beside its row instead of a native tooltip", async () => {
    buildFixtureState({ studyMode: "Review" });
    render(<App />);
    await openFromHome();

    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const archButton = await within(sidebar).findByRole("button", { name: /architecture spec/i });
    expect(archButton).not.toHaveAttribute("title");
    const tip = document.querySelector<HTMLElement>(".truncation-tooltip");
    if (!tip) throw new Error("tooltip missing");
    expect(tip).toHaveAttribute("aria-hidden", "true");

    const stubTruncated = (el: HTMLElement) => {
      Object.defineProperty(el, "clientWidth", { configurable: true, get: () => 120 });
      Object.defineProperty(el, "scrollWidth", { configurable: true, get: () => 240 });
    };

    // A document row: the pill carries the whole title.
    const docTitle = archButton.querySelector<HTMLElement>("[data-truncate]");
    if (!docTitle) throw new Error("document title is not marked for truncation");
    expect(archButton.closest("li")).toHaveAttribute("data-truncate-anchor");
    stubTruncated(docTitle);
    fireEvent.pointerOver(docTitle);
    await waitFor(() => expect(tip).toHaveAttribute("data-state", "open"));
    expect(tip).toHaveTextContent("Architecture Spec");

    // An outline row, reached by keyboard focus on its tree item.
    fireEvent.pointerDown(window);
    await waitFor(() => expect(tip).toHaveAttribute("data-state", "closed"));
    const tree = within(sidebar).getByRole("tree", { name: /document outline/i });
    const transport = within(tree).getByRole("treeitem", { name: /transport protocol/i });
    const nodeTitle = transport.querySelector<HTMLElement>("[data-truncate]");
    if (!nodeTitle) throw new Error("section title is not marked for truncation");
    stubTruncated(nodeTitle);
    act(() => transport.focus());
    await waitFor(() => expect(tip).toHaveTextContent("Transport Protocol"));
    expect(tip).toHaveAttribute("data-state", "open");

    // Inline titles (the path in the pane header) open below the text.
    const path = screen.getByRole("navigation", { name: /section path/i });
    expect(path.firstElementChild).toHaveAttribute(
      "data-truncate-placement",
      "bottom"
    );
  });

  it("finds text in section titles and bodies with Ctrl+F, steps through matches, and hands focus back on Escape", async () => {
    buildFixtureState();
    render(<App />);
    await openFromHome();
    const tree = await screen.findByRole("tree", { name: /document outline/i });
    const overview = within(tree).getByRole("treeitem", { name: "Overview" });
    expect(overview).toHaveAttribute("aria-expanded", "false");
    act(() => overview.focus());

    fireEvent.keyDown(overview, { key: "f", ctrlKey: true });
    const dialog = await screen.findByRole("dialog", { name: /find in document/i });
    const input = within(dialog).getByRole("textbox", { name: /find in document/i });
    expect(input).toHaveFocus();
    expect(input).toHaveAttribute("aria-keyshortcuts", "Control+F");
    // Non-modal: the outline and editor stay usable behind it.
    expect(document.querySelector(".workspace-grid")).not.toHaveAttribute("inert");

    // "ti": the Overview body, then the CRDT Semantics title and body, in outline order.
    fireEvent.change(input, { target: { value: "TI" } });
    const count = within(dialog).getByRole("status");
    expect(count).toHaveTextContent("1 of 3");
    expect(input).toHaveAccessibleDescription("1 of 3");
    await waitFor(() => expect(screen.getByLabelText(/node title/i)).toHaveValue("Overview"));
    // The body tints its matches in place, as editor decorations.
    const body = screen.getByLabelText(/node content/i);
    await waitFor(() =>
      expect(body.querySelector(".find-hit[data-current]")).toHaveTextContent("ti")
    );

    fireEvent.keyDown(input, { key: "Enter" });
    expect(count).toHaveTextContent("2 of 3");
    await waitFor(() =>
      expect(screen.getByLabelText(/node title/i)).toHaveValue("CRDT Semantics")
    );
    // The outline opens down to the match.
    expect(within(tree).getByRole("treeitem", { name: "Overview" })).toHaveAttribute(
      "aria-expanded",
      "true"
    );
    expect(
      document.querySelector(".find-mirror--title mark[data-current]")
    ).toHaveTextContent("ti");

    fireEvent.keyDown(input, { key: "F3" });
    expect(count).toHaveTextContent("3 of 3");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(count).toHaveTextContent("1 of 3");
    fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    expect(count).toHaveTextContent("3 of 3");
    fireEvent.click(within(dialog).getByRole("button", { name: /previous match/i }));
    expect(count).toHaveTextContent("2 of 3");

    fireEvent.change(input, { target: { value: "zzz" } });
    expect(count).toHaveTextContent("No results");
    expect(within(dialog).getByRole("button", { name: /next match/i })).toBeDisabled();
    expect(document.querySelector(".find-hit")).toBeNull();

    // Escape closes it and returns focus to the row it was opened from.
    fireEvent.keyDown(input, { key: "Escape" });
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: /find in document/i })).not.toBeInTheDocument()
    );
    expect(within(tree).getByRole("treeitem", { name: "Overview" })).toHaveFocus();
    expect(document.querySelector(".find-mirror")).toBeNull();
    expect(document.querySelector(".find-hit")).toBeNull();

    // A selected word in the body becomes the query.
    const overviewBody = screen.getByLabelText(/node content/i);
    selectBodyText(overviewBody, 0, 6);
    fireEvent.keyDown(overviewBody, { key: "F", ctrlKey: true });
    const reopened = await screen.findByRole("textbox", { name: /find in document/i });
    expect(reopened).toHaveValue(bodyText(overviewBody).slice(0, 6));
    expect(reopened).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: /close find/i }));
    await waitFor(() => expect(overviewBody).toHaveFocus());
  });

  it("picks a section's parent from a listbox by keyboard, closing on Escape without moving it", async () => {
    const fixture = buildFixtureState();
    render(<App />);
    await openFromHome();
    const tree = await screen.findByRole("tree", { name: /document outline/i });
    fireEvent.click(within(tree).getByRole("treeitem", { name: "Transport Protocol" }));
    const picker = await screen.findByRole("combobox", { name: "Parent" });
    expect(picker.tagName).toBe("BUTTON");
    expect(picker).toHaveAttribute("aria-haspopup", "listbox");
    expect(picker).toHaveAttribute("aria-expanded", "false");
    expect(picker).toHaveTextContent("Top level");
    act(() => picker.focus());

    fireEvent.keyDown(picker, { key: "ArrowDown" });
    const listbox = screen.getByRole("listbox", { name: "Parent" });
    expect(picker).toHaveAttribute("aria-expanded", "true");
    expect(picker).toHaveAttribute("aria-controls", listbox.id);
    const options = within(listbox).getAllByRole("option");
    // The section itself and its subtree are not offered; nesting is indented.
    expect(options.map((option) => option.textContent)).toEqual([
      "Top level",
      "Overview",
      "CRDT Semantics",
    ]);
    expect(options[2]).toHaveAccessibleName("Overview / CRDT Semantics");
    expect(options[2].style.getPropertyValue("--depth")).toBe("1");
    expect(options[0]).toHaveAttribute("aria-selected", "true");
    expect(picker).toHaveAttribute("aria-activedescendant", options[0].id);
    expect(picker).toHaveFocus();

    fireEvent.keyDown(picker, { key: "End" });
    expect(picker).toHaveAttribute("aria-activedescendant", options[2].id);
    fireEvent.keyDown(picker, { key: "ArrowDown" });
    expect(picker).toHaveAttribute("aria-activedescendant", options[2].id);
    fireEvent.keyDown(picker, { key: "Home" });
    expect(picker).toHaveAttribute("aria-activedescendant", options[0].id);

    fireEvent.keyDown(picker, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("listbox")).not.toBeInTheDocument());
    expect(picker).toHaveAttribute("aria-expanded", "false");
    expect(picker).not.toHaveAttribute("aria-activedescendant");
    expect(invokeMock).not.toHaveBeenCalledWith("move_node", expect.anything());

    // Typing opens it on the first title with those letters.
    fireEvent.keyDown(picker, { key: "c" });
    const reopened = within(screen.getByRole("listbox", { name: "Parent" })).getAllByRole("option");
    expect(picker).toHaveAttribute("aria-activedescendant", reopened[2].id);
    fireEvent.keyDown(picker, { key: "ArrowUp" });
    fireEvent.keyDown(picker, { key: "Enter" });
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith(
        "move_node",
        expect.objectContaining({ nodeId: fixture.nodeRootB, newParent: fixture.nodeRootA })
      )
    );
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(picker).toHaveFocus();
    await waitFor(() => expect(picker).toHaveTextContent("Overview"));
  });

  it("defaults the theme to the system and follows it until a theme is picked", async () => {
    const listeners = new Set<(event: MediaQueryListEvent) => void>();
    let systemDark = true;
    const matchMediaMock = vi.fn().mockImplementation((query: string) => ({
      get matches() {
        return query.includes("dark") ? systemDark : false;
      },
      media: query,
      addEventListener: (_: string, cb: (event: MediaQueryListEvent) => void) =>
        listeners.add(cb),
      removeEventListener: (_: string, cb: (event: MediaQueryListEvent) => void) =>
        listeners.delete(cb),
    }));
    const originalMatchMedia = window.matchMedia;
    Object.defineProperty(window, "matchMedia", {
      value: matchMediaMock,
      configurable: true,
      writable: true,
    });

    try {
      // A theme the old build saved on every launch must not pin the new default.
      localStorage.setItem("weft.theme", "light");
      buildFixtureState({ studyMode: "Review" });
      render(<App />);
      await openFromHome();
      await screen.findByRole("banner");
      await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
      expect(localStorage.getItem("weft.theme")).toBeNull();

      systemDark = false;
      act(() => {
        listeners.forEach((cb) => cb({ matches: false } as MediaQueryListEvent));
      });
      await waitFor(() => expect(document.documentElement.dataset.theme).toBe("light"));

      fireEvent.click(screen.getByRole("button", { name: /settings/i }));
      const popover = await screen.findByRole("dialog", { name: /settings/i });
      fireEvent.click(within(popover).getByRole("button", { name: "Appearance" }));
      expect(within(popover).getByRole("button", { name: /system theme/i })).toHaveAttribute(
        "aria-pressed",
        "true"
      );

      fireEvent.click(within(popover).getByRole("button", { name: /dark theme/i }));
      expect(document.documentElement.dataset.theme).toBe("dark");
      expect(localStorage.getItem("weft.themePreference")).toBe("dark");

      // An explicit choice stops following the system.
      act(() => {
        listeners.forEach((cb) => cb({ matches: false } as MediaQueryListEvent));
      });
      expect(document.documentElement.dataset.theme).toBe("dark");
    } finally {
      Object.defineProperty(window, "matchMedia", {
        value: originalMatchMedia,
        configurable: true,
        writable: true,
      });
    }
  });

  it("replaces the native context menu with app menus that depend on where the user right-clicks", async () => {
    const fixture = buildFixtureState({ studyMode: "Review" });
    const { container } = render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    await screen.findByLabelText(/node title/i);

    // Chrome with nothing to act on: the native menu is suppressed, no menu opens.
    const footer = container.querySelector(".sidebar-footer") as HTMLElement;
    expect(fireEvent.contextMenu(footer)).toBe(false);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    // The body editor gets an Edit menu with the usual clipboard commands.
    const body = screen.getByLabelText(/node content/i);
    selectBodyText(body, 0, 7);
    expect(fireEvent.contextMenu(body)).toBe(false);
    const editMenu = await screen.findByRole("menu", { name: /^edit$/i });
    expect(within(editMenu).getByRole("menuitem", { name: "Cut" })).not.toHaveAttribute(
      "aria-disabled"
    );
    expect(within(editMenu).getByRole("menuitem", { name: "Paste" })).toBeInTheDocument();
    fireEvent.click(within(editMenu).getByRole("menuitem", { name: "Copy" }));
    await waitFor(() => {
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("Initial");
    });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    // Outline rows: right-click opens the section menu; Escape closes it and
    // returns focus to the row.
    const tree = within(sidebar).getByRole("tree");
    const transportItem = within(tree).getByRole("treeitem", { name: /transport protocol/i });
    const transportRow = transportItem.querySelector(".doc-tree-row") as HTMLElement;
    expect(fireEvent.contextMenu(transportRow)).toBe(false);
    let sectionMenu = await screen.findByRole("menu");
    expect(transportItem).toHaveAttribute("data-menu-open", "true");
    expect(within(sectionMenu).getByRole("menuitem", { name: /^open$/i })).toBeInTheDocument();
    expect(within(sectionMenu).getByRole("menuitem", { name: /move down/i })).toHaveAttribute(
      "aria-disabled",
      "true"
    );
    expect(within(sectionMenu).getByRole("menuitem", { name: /move to top level/i })).toHaveAttribute(
      "aria-disabled",
      "true"
    );
    fireEvent.keyDown(sectionMenu, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(transportItem).toHaveFocus();

    // The row's ⋯ button opens the same menu; Rename selects that section and
    // focuses its title.
    fireEvent.click(within(transportItem).getByRole("button", { name: /section options/i }));
    sectionMenu = await screen.findByRole("menu");
    fireEvent.click(within(sectionMenu).getByRole("menuitem", { name: /^rename$/i }));
    await waitFor(() => {
      const title = screen.getByLabelText(/node title/i);
      expect(title).toHaveValue("Transport Protocol");
      expect(title).toHaveFocus();
    });

    // Keyboard: Shift+F10 on a tree item opens its menu; Delete… asks first.
    const overviewItem = within(tree).getByRole("treeitem", { name: /overview/i });
    overviewItem.focus();
    fireEvent.keyDown(overviewItem, { key: "F10", shiftKey: true });
    sectionMenu = await screen.findByRole("menu");
    expect(
      within(sectionMenu).getByRole("menuitem", { name: /collapse all inside/i })
    ).toBeInTheDocument();
    fireEvent.click(within(sectionMenu).getByRole("menuitem", { name: /delete/i }));
    const confirm = await screen.findByRole("alertdialog", { name: /confirm delete/i });
    expect(within(confirm).getByText(/overview/i)).toBeInTheDocument();
    await waitFor(() => {
      expect(within(confirm).getByRole("button", { name: /^cancel$/i })).toHaveFocus();
    });
    expect(invokeMock).not.toHaveBeenCalledWith("delete_node_subtree", expect.anything());
    fireEvent.click(within(confirm).getByRole("button", { name: /^cancel$/i }));

    // Empty editor canvas: the selected section's menu.
    const editor = screen.getByRole("main", { name: /editor/i });
    const toolbar = within(editor).getByRole("toolbar", { name: /node structure controls/i });
    expect(fireEvent.contextMenu(toolbar)).toBe(false);
    sectionMenu = await screen.findByRole("menu");
    fireEvent.click(within(sectionMenu).getByRole("menuitem", { name: /add section below/i }));
    const newTitle = await screen.findByLabelText(/new section title/i);
    expect(screen.getByText(/new section below/i)).toBeInTheDocument();
    fireEvent.change(newTitle, { target: { value: "Sibling Draft" } });
    fireEvent.click(screen.getByRole("button", { name: /add section/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("add_node", {
        docId: fixture.doc1,
        parentId: null,
        title: "Sibling Draft",
        body: "",
        afterSibling: fixture.nodeRootA,
      });
    });

    // The outline header ⋯ offers whole-outline actions.
    fireEvent.click(within(sidebar).getByRole("button", { name: /outline menu/i }));
    const outlineMenu = await screen.findByRole("menu");
    expect(within(outlineMenu).getByRole("menuitem", { name: /expand all/i })).toBeInTheDocument();
    fireEvent.click(within(outlineMenu).getByRole("menuitem", { name: /collapse all/i }));
    await waitFor(() => {
      expect(within(tree).queryByRole("treeitem", { name: /crdt semantics/i })).toBeNull();
    });
  });

  it("renames a document inline from its menus or F2, refusing blank titles", async () => {
    const fixture = buildFixtureState();
    render(<App />);
    await openFromHome();

    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const archButton = await within(sidebar).findByRole("button", { name: /architecture spec/i });
    const archRow = archButton.closest("li") as HTMLElement;

    // Both menus carry Rename… and Delete…, with their keys shown and announced.
    fireEvent.click(within(archRow).getByRole("button", { name: /document options/i }));
    let docMenu = await screen.findByRole("menu");
    const labels = within(docMenu)
      .getAllByRole("menuitem")
      .map((item) => item.textContent);
    expect(labels).toEqual([
      "Open in Split View",
      "Pin to top",
      "Rename…F2",
      "Share over LAN…",
      "Go live…",
      "Export .weft…",
      "Export with my review frontier…",
      "Delete…Delete",
    ]);
    expect(within(docMenu).getByRole("menuitem", { name: /rename/i })).toHaveAttribute(
      "aria-keyshortcuts",
      "F2"
    );
    const deleteItem = within(docMenu).getByRole("menuitem", { name: /delete/i });
    expect(deleteItem).toHaveAttribute("aria-keyshortcuts", "Delete");
    expect(deleteItem.className).toContain("context-menu-item--danger");
    fireEvent.click(within(docMenu).getByRole("menuitem", { name: /rename/i }));

    let field = await screen.findByRole("textbox", { name: /rename document/i });
    await waitFor(() => expect(field).toHaveFocus());
    expect(field).toHaveValue("Architecture Spec");

    // Blank is refused with a clear message and no IPC call.
    fireEvent.change(field, { target: { value: "   " } });
    fireEvent.submit(field.closest("form") as HTMLFormElement);
    expect(await within(sidebar).findByRole("alert")).toHaveTextContent(
      "Document title cannot be blank."
    );
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(invokeMock).not.toHaveBeenCalledWith("rename_document", expect.anything());

    // Escape cancels and returns focus to the row.
    fireEvent.keyDown(field, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("textbox", { name: /rename document/i })).toBeNull();
      expect(within(sidebar).getByRole("button", { name: /architecture spec/i })).toHaveFocus();
    });

    // F2 on the focused row opens the same field; Enter (form submit) saves.
    fireEvent.keyDown(within(sidebar).getByRole("button", { name: /architecture spec/i }), {
      key: "F2",
    });
    field = await screen.findByRole("textbox", { name: /rename document/i });
    fireEvent.change(field, { target: { value: "  System Design  " } });
    fireEvent.submit(field.closest("form") as HTMLFormElement);
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("rename_document", {
        docId: fixture.doc1,
        title: "System Design",
      });
    });

    // The new title shows in the row, the pane header and the LAN Sync list.
    const renamedRow = await within(sidebar).findByRole("button", { name: /system design/i });
    await waitFor(() => expect(renamedRow).toHaveFocus());
    expect(within(screen.getByRole("navigation", { name: /section path/i })).getByText("System Design")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /lan sync/i }));
    const lanDialog = await screen.findByRole("dialog", { name: /lan/i });
    expect(within(lanDialog).getAllByText("System Design").length).toBeGreaterThan(0);
    expect(within(lanDialog).queryByText("Architecture Spec")).toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });

    // An unchanged title closes the field without a write.
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /lan/i })).toBeNull());
    fireEvent.contextMenu(within(sidebar).getByRole("button", { name: /system design/i }));
    docMenu = await screen.findByRole("menu");
    fireEvent.click(within(docMenu).getByRole("menuitem", { name: /rename/i }));
    field = await screen.findByRole("textbox", { name: /rename document/i });
    const renameCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "rename_document").length;
    fireEvent.submit(field.closest("form") as HTMLFormElement);
    await waitFor(() =>
      expect(screen.queryByRole("textbox", { name: /rename document/i })).toBeNull()
    );
    expect(invokeMock.mock.calls.filter(([cmd]) => cmd === "rename_document")).toHaveLength(
      renameCalls
    );
  });

  it("confirms deleting a document, offers an export first, and lands on the next document", async () => {
    const fixture = buildFixtureState();
    saveDialogMock.mockResolvedValue("C:/exports/arch-spec.weft");
    render(<App />);
    await openFromHome();

    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const archButton = await within(sidebar).findByRole("button", { name: /architecture spec/i });

    // The Delete key opens the confirmation with Cancel focused; Escape returns to the row.
    archButton.focus();
    fireEvent.keyDown(archButton, { key: "Delete" });
    let dialog = await screen.findByRole("alertdialog", {
      name: /delete “architecture spec” from this computer\?/i,
    });
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveAccessibleDescription(/removed from this computer only/i);
    expect(dialog).toHaveTextContent(/peers who already have a copy keep theirs/i);
    expect(dialog).toHaveTextContent(/can’t be undone/i);
    expect(dialog).toHaveTextContent(/weft stops sharing it first/i);
    expect(within(dialog).getByRole("button", { name: /^cancel$/i })).toHaveFocus();
    expect(within(sidebar).getByRole("list", { name: /document list/i }).closest("[inert]")).not.toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(archButton).toHaveFocus();
    });
    expect(invokeMock).not.toHaveBeenCalledWith("delete_document", expect.anything());

    // From the ⋯ menu: export a copy first, then delete the open document.
    const archRow = archButton.closest("li") as HTMLElement;
    fireEvent.click(within(archRow).getByRole("button", { name: /document options/i }));
    fireEvent.click(await screen.findByRole("menuitem", { name: /delete/i }));
    dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Export to .weft" }));
    expect(await within(dialog).findByRole("status")).toHaveTextContent("Saved a .weft copy.");
    expect(invokeMock).toHaveBeenCalledWith("export_weft_archive", {
      docId: fixture.doc1,
      path: "C:/exports/arch-spec.weft",
      includeLastSeen: false,
    });

    chargeAndPress(within(dialog).getByRole("button", { name: /delete from this computer/i }));
    await waitFor(() => {
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(invokeMock).toHaveBeenCalledWith("delete_document", { docId: fixture.doc1 });
      expect(invokeMock).toHaveBeenCalledWith("open_document", { docId: fixture.doc2 });
    });
    const notesButton = await within(sidebar).findByRole("button", { name: /field notes/i });
    await waitFor(() => expect(notesButton).toHaveFocus());
    expect(within(sidebar).queryByRole("button", { name: /architecture spec/i })).toBeNull();
    expect(within(screen.getByRole("navigation", { name: /section path/i })).getByText("Field Notes")).toBeInTheDocument();

    // Deleting the last document leaves the home page and focuses New document.
    const openCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "open_document").length;
    fireEvent.keyDown(notesButton, { key: "Delete" });
    dialog = await screen.findByRole("alertdialog", { name: /field notes/i });
    expect(dialog).not.toHaveTextContent(/stops sharing/i);
    chargeAndPress(within(dialog).getByRole("button", { name: /delete from this computer/i }));
    expect(await within(sidebar).findByText("No documents yet")).toBeInTheDocument();
    expect(within(sidebar).getByRole("button", { name: "Join a live document" })).toBeEnabled();
    expect(within(screen.getByRole("navigation", { name: /section path/i })).getByText("Home")).toBeInTheDocument();
    await waitFor(() =>
      expect(within(sidebar).getByRole("button", { name: /^new document$/i })).toHaveFocus()
    );
    expect(invokeMock.mock.calls.filter(([cmd]) => cmd === "open_document")).toHaveLength(
      openCalls
    );
  });

  it("lands on the document above when the open last document is deleted, and keeps the open one otherwise", async () => {
    const fixture = buildFixtureState();
    render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });

    // Deleting a document that is not open leaves the open one in place.
    invokeMock.mockClear();
    const notesButton = await within(sidebar).findByRole("button", { name: /field notes/i });
    fireEvent.keyDown(notesButton, { key: "Delete" });
    let dialog = await screen.findByRole("alertdialog", { name: /field notes/i });
    chargeAndPress(within(dialog).getByRole("button", { name: /delete from this computer/i }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("delete_document", { docId: fixture.doc2 })
    );
    const archButton = await within(sidebar).findByRole("button", { name: /architecture spec/i });
    await waitFor(() => expect(archButton).toHaveFocus());
    expect(invokeMock).not.toHaveBeenCalledWith("open_document", expect.anything());
    expect(archButton).toHaveAttribute("aria-current", "true");

    // A failed delete keeps the dialog open with the error and the document listed.
    invokeMock.mockImplementationOnce(async () => {
      throw { code: "PersistenceError", message: "Local persistence operation 'delete_document' failed.", recoverable: true };
    });
    fireEvent.keyDown(archButton, { key: "Delete" });
    dialog = await screen.findByRole("alertdialog");
    chargeAndPress(within(dialog).getByRole("button", { name: /delete from this computer/i }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(/delete_document/);
    expect(within(sidebar).getByRole("button", { name: /architecture spec/i })).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: /^cancel$/i }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  });

  it("shows a peer's document rename as its own row in the review digest", async () => {
    buildFixtureState({ documentRename: true });
    render(<App />);
    await openFromHome();

    const digestPanel = await screen.findByRole("complementary", { name: /review digest/i });
    const card = await waitFor(() => {
      const found = digestPanel.querySelector('[data-digest-document="true"]');
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    const head = within(card).getByRole("button", { name: /document title/i });
    expect(head).toHaveTextContent(/renamed\s*by bob/i);
    fireEvent.click(head);
    expect(head).toHaveAttribute("aria-expanded", "true");
    expect(within(card).getByText("Architecture Draft")).toBeInTheDocument();
    expect(within(card).getByText("Architecture Spec")).toBeInTheDocument();
    expect(within(card).getByText("Bob")).toBeInTheDocument();
    expect(within(card).getByText("No rationale note provided")).toBeInTheDocument();
    expect(within(digestPanel).getByText(/2 unreviewed changes/i)).toBeInTheDocument();

    // The Rename filter keeps the document card; Edit hides it.
    fireEvent.click(within(digestPanel).getByRole("button", { name: /^rename/i }));
    expect(digestPanel.querySelector('[data-digest-document="true"]')).not.toBeNull();
    fireEvent.click(within(digestPanel).getByRole("button", { name: /^edit/i }));
    expect(digestPanel.querySelector('[data-digest-document="true"]')).toBeNull();
    expect(within(digestPanel).getByRole("button", { name: /mark reviewed/i })).toBeEnabled();
  });

  it("collapses the sidebar to a rail that still names and reaches everything, and remembers it", async () => {
    const fixture = buildFixtureState();
    const first = render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    await within(sidebar).findByRole("tree");
    const toggle = within(sidebar).getByRole("button", { name: "Collapse sidebar" });
    toggle.focus();
    fireEvent.click(toggle);

    // The same button, still focused, now opens it again.
    expect(toggle).toHaveAccessibleName("Expand sidebar");
    expect(toggle).toHaveFocus();
    expect(within(sidebar).queryByRole("tree")).toBeNull();
    expect(screen.queryByRole("separator", { name: /resize sidebar/i })).toBeNull();
    for (const name of ["New document", "Join a live document", "LAN Sync", "Documents", "Outline"]) {
      const button = within(sidebar).getByRole("button", { name });
      expect(button).toHaveAttribute("data-tooltip", name);
      expect(button).toHaveAttribute("data-tooltip-side", "right");
    }
    expect(within(sidebar).getByRole("button", { name: /settings/i })).toBeInTheDocument();

    // Documents can be switched from the rail.
    fireEvent.click(within(sidebar).getByRole("button", { name: "Documents" }));
    const current = await screen.findByRole("menuitemradio", { name: /architecture spec/i });
    expect(current).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("menuitemradio", { name: /field notes/i }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("open_document", { docId: fixture.doc2 })
    );

    // Kept for the next launch; New document leaves it as it is.
    first.unmount();
    render(<App />);
    await openFromHome();
    const again = await screen.findByRole("complementary", { name: /workspace/i });
    expect(within(again).getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();
    fireEvent.click(within(again).getByRole("button", { name: "New document" }));
    await waitFor(() => expect(screen.getByLabelText("Document title")).toHaveFocus());
    expect(within(again).getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();

    // Ctrl+Shift+L does the same from anywhere.
    fireEvent.keyDown(window, { key: "L", ctrlKey: true, shiftKey: true });
    expect(within(again).getByRole("button", { name: "Collapse sidebar" })).toBeInTheDocument();
    await waitFor(() => expect(localStorage.getItem("weft.sidebarCollapsed")).toBeNull());
  });

  it("goes back and forward through visited sections by button or Alt+arrows, across documents", async () => {
    buildFixtureState();
    render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const tree = await within(sidebar).findByRole("tree");
    const back = within(sidebar).getByRole("button", { name: "Back" });
    const forward = within(sidebar).getByRole("button", { name: "Forward" });
    expect(back).toBeDisabled();
    expect(forward).toBeDisabled();

    const title = () => screen.queryByLabelText(/node title/i);
    expect(title()).toHaveValue("Overview");
    fireEvent.click(within(tree).getByRole("treeitem", { name: /transport protocol/i }));
    expect(title()).toHaveValue("Transport Protocol");
    fireEvent.click(back);
    expect(title()).toHaveValue("Overview");
    expect(back).toBeDisabled();
    fireEvent.keyDown(window, { key: "ArrowRight", altKey: true });
    expect(title()).toHaveValue("Transport Protocol");

    // Another document and back again lands on the section that was open.
    fireEvent.click(within(sidebar).getByRole("button", { name: /field notes/i }));
    await waitFor(() => expect(title()).toBeNull());
    fireEvent.keyDown(window, { key: "ArrowLeft", altKey: true });
    await waitFor(() => expect(title()).toHaveValue("Transport Protocol"));
    expect(forward).toBeEnabled();
  });

  it("resizes the review digest from its left edge by drag or keyboard and keeps the width", async () => {
    buildFixtureState({ studyMode: "Review" });
    localStorage.setItem("weft.drawerWidth", "400");
    const first = render(<App />);
    await openFromHome();
    const handle = await screen.findByRole("separator", { name: /resize review digest/i });
    const grid = first.container.querySelector<HTMLElement>(".workspace-grid");
    if (!grid) throw new Error("workspace grid missing");
    expect(document.getElementById(handle.getAttribute("aria-controls") ?? "")).toHaveAttribute(
      "aria-label",
      "Review digest"
    );
    expect(handle).toHaveAttribute("aria-valuemin", "280");
    expect(handle).toHaveAttribute("aria-valuemax", "560");
    expect(handle).toHaveAttribute("aria-valuenow", "400");
    expect(grid.style.getPropertyValue("--drawer-width")).toBe("400px");

    // The handle is on the drawer's left edge: ← widens it, → narrows it.
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(handle).toHaveAttribute("aria-valuenow", "416");
    fireEvent.keyDown(handle, { key: "ArrowRight", shiftKey: true });
    expect(handle).toHaveAttribute("aria-valuenow", "352");
    fireEvent.keyDown(handle, { key: "Home" });
    expect(handle).toHaveAttribute("aria-valuenow", "280");
    fireEvent.keyDown(handle, { key: "End" });
    expect(handle).toHaveAttribute("aria-valuenow", "560");
    expect(localStorage.getItem("weft.drawerWidth")).toBe("560");

    // Dragging left widens it; the width is kept on release.
    fireEvent.keyDown(handle, { key: "Home" });
    fireEvent.pointerDown(handle, { pointerId: 1, button: 0, clientX: 900 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 800 });
    expect(grid.style.getPropertyValue("--drawer-width")).toBe("380px");
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 100 });
    expect(grid.style.getPropertyValue("--drawer-width")).toBe("560px");
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 860 });
    fireEvent.pointerUp(handle, { pointerId: 1, clientX: 860 });
    expect(handle).toHaveAttribute("aria-valuenow", "320");
    expect(localStorage.getItem("weft.drawerWidth")).toBe("320");

    // The sidebar keeps its own width and handle.
    expect(screen.getByRole("separator", { name: /resize sidebar/i })).toHaveAttribute(
      "aria-valuenow",
      "264"
    );

    // Hiding the digest removes its handle; the next launch keeps it hidden, and its width.
    fireEvent.click(screen.getByRole("button", { name: /collapse review digest/i }));
    await waitFor(() =>
      expect(screen.queryByRole("separator", { name: /resize review digest/i })).toBeNull()
    );
    first.unmount();
    render(<App />);
    await openFromHome();
    fireEvent.click(await screen.findByRole("button", { name: /expand review digest/i }));
    expect(
      await screen.findByRole("separator", { name: /resize review digest/i })
    ).toHaveAttribute("aria-valuenow", "320");

    // Double-click puts the default back.
    fireEvent.doubleClick(screen.getByRole("separator", { name: /resize review digest/i }));
    expect(localStorage.getItem("weft.drawerWidth")).toBeNull();
  });

  it("pins documents into their own group at the top, keeps pins, and unpins a deleted document", async () => {
    const fixture = buildFixtureState();
    const first = render(<App />);
    await openFromHome();
    const sidebar = await screen.findByRole("complementary", { name: /workspace/i });
    const fieldButton = await within(sidebar).findByRole("button", { name: /field notes/i });
    expect(within(sidebar).getByRole("list", { name: /document list/i })).toBeInTheDocument();
    expect(within(sidebar).queryByRole("list", { name: /pinned/i })).toBeNull();

    // Pin from the row's ⋯ menu.
    fireEvent.click(
      within(fieldButton.closest("li") as HTMLElement).getByRole("button", {
        name: /document options/i,
      })
    );
    fireEvent.click(await screen.findByRole("menuitem", { name: /pin to top/i }));
    const pinned = await within(sidebar).findByRole("list", { name: /pinned/i });
    const others = within(sidebar).getByRole("list", { name: /other documents/i });
    expect(within(pinned).getByRole("button", { name: /field notes/i })).toBeInTheDocument();
    expect(within(others).getByRole("button", { name: /architecture spec/i })).toBeInTheDocument();
    expect(within(others).queryByRole("button", { name: /field notes/i })).toBeNull();
    expect(
      pinned.compareDocumentPosition(others) & Node.DOCUMENT_POSITION_FOLLOWING
    ).toBeTruthy();
    // Saved after the row has moved.
    await waitFor(() =>
      expect(JSON.parse(localStorage.getItem("weft.pinnedDocuments") ?? "[]")).toEqual([
        fixture.doc2,
      ])
    );

    // Pins are kept for the next launch; the menu now offers Unpin.
    first.unmount();
    render(<App />);
    await openFromHome();
    const sidebarAgain = await screen.findByRole("complementary", { name: /workspace/i });
    const pinnedAgain = await within(sidebarAgain).findByRole("list", { name: /pinned/i });
    const fieldAgain = within(pinnedAgain).getByRole("button", { name: /field notes/i });
    fireEvent.contextMenu(fieldAgain);
    fireEvent.click(await screen.findByRole("menuitem", { name: /^unpin$/i }));
    await waitFor(() =>
      expect(within(sidebarAgain).queryByRole("list", { name: /pinned/i })).toBeNull()
    );
    // The pin list is written in an effect after the render that hides it.
    await waitFor(() => expect(localStorage.getItem("weft.pinnedDocuments")).toBeNull());

    // Deleting a pinned document forgets its pin.
    const archButton = within(sidebarAgain).getByRole("button", { name: /architecture spec/i });
    fireEvent.contextMenu(archButton);
    fireEvent.click(await screen.findByRole("menuitem", { name: /pin to top/i }));
    const pinnedArch = await within(sidebarAgain).findByRole("list", { name: /pinned/i });
    const archPinned = within(pinnedArch).getByRole("button", { name: /architecture spec/i });
    archPinned.focus();
    fireEvent.keyDown(archPinned, { key: "Delete" });
    const dialog = await screen.findByRole("alertdialog");
    chargeAndPress(within(dialog).getByRole("button", { name: /delete from this computer/i }));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("delete_document", { docId: fixture.doc1 });
      expect(within(sidebarAgain).queryByRole("list", { name: /pinned/i })).toBeNull();
    });
    await waitFor(() => expect(localStorage.getItem("weft.pinnedDocuments")).toBeNull());
  });

  it("confirms a saved checkpoint, then lets the confirmation fade after a few seconds", async () => {
    buildFixtureState();
    render(<App />);
    await openFromHome();
    const rationaleInput = await screen.findByLabelText(/rationale note/i);
    const status = document.querySelector(".rationale-status");
    expect(status).toHaveAttribute("role", "status");
    expect(status).toBeEmptyDOMElement();

    fireEvent.change(rationaleInput, { target: { value: "Explained the overview split" } });
    fireEvent.click(screen.getByRole("button", { name: /save rationale checkpoint/i }));
    await waitFor(() => expect(status).toHaveTextContent("Checkpoint saved"));
    expect(rationaleInput.closest("form")).toHaveAttribute("data-saved", "true");

    await waitFor(() => expect(status).toBeEmptyDOMElement(), { timeout: 4000 });
    expect(rationaleInput.closest("form")).not.toHaveAttribute("data-saved");
  });
});
