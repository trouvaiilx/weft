import { describe, expect, it } from "vitest";
import { layoutRects, paneIds } from "../panes/layout";
import {
  changeExpanded,
  closeOtherPanes,
  closePane,
  focusPane,
  focusedPane,
  initialWorkspace,
  keepDocuments,
  lastClosed,
  movePane,
  openDocuments,
  paneShowing,
  parsePanes,
  placeOf,
  reopenPane,
  resizeSplit,
  selectSection,
  serializePanes,
  setDigestOpen,
  settleDocument,
  showDocument,
  splitPane,
} from "../panes/workspace";
import type { ProjectedTree } from "../types/ipc";

const DOC = "doc-a";
const OTHER = "doc-b";

function treeOf(parents: Record<string, string | null>): ProjectedTree {
  const ids = Object.keys(parents);
  return {
    heads: [],
    has_uncommitted_ops: false,
    roots: ids.filter((id) => parents[id] === null),
    nodes: Object.fromEntries(
      ids.map((id) => [
        id,
        {
          id,
          parent_id: parents[id],
          raw_parent_id: parents[id],
          order_key: "a0",
          title: id,
          body: "",
          children: ids.filter((child) => parents[child] === id),
          rescued: false,
          cycle_broken: false,
        },
      ])
    ),
    tombstones: {},
    anomalies: [],
  };
}

const tree = treeOf({ one: null, two: null, inside: "two", deep: "inside" });
const start = showDocument(initialWorkspace(), "1", { docId: DOC, nodeId: "one" });
const split = splitPane(start, "1", "right", { docId: DOC, nodeId: "one" });

describe("pane workspace", () => {
  it("splits from how the pane shows the document, then keeps the two apart", () => {
    const opened = splitPane(
      changeExpanded(setDigestOpen(start, "1", false), "1", (expanded) => expanded.add("two")),
      "1",
      "right",
      { docId: DOC, nodeId: "two" }
    );
    expect(opened.focused).toBe("2");
    expect(placeOf(opened.panes["2"])).toEqual({ selected: "two", expanded: new Set(["two"]) });
    expect(opened.panes["2"].digestOpen).toBe(false);
    expect(placeOf(opened.panes["1"]).selected).toBe("one");

    // Same document, two panes: nothing one does shows in the other.
    const changed = setDigestOpen(
      changeExpanded(selectSection(opened, "2", "inside", tree), "2", (expanded) =>
        expanded.delete("two")
      ),
      "2",
      true
    );
    expect(changed.panes["1"]).toBe(opened.panes["1"]);
    expect(changed.panes["1"].history).not.toBe(changed.panes["2"].history);
  });

  it("opens at most four panes", () => {
    let ws = split;
    for (let i = 0; i < 5; i += 1) ws = splitPane(ws, ws.focused, "bottom", { docId: DOC, nodeId: null });
    expect(paneIds(ws.layout)).toHaveLength(4);
    expect(splitPane(ws, "1", "left", { docId: DOC, nodeId: null })).toBe(ws);
  });

  it("finds a document's place again after showing another in the same pane", () => {
    const away = showDocument(selectSection(start, "1", "deep", tree), "1", {
      docId: OTHER,
      nodeId: null,
    });
    expect(placeOf(away.panes["1"]).selected).toBeNull();
    const back = showDocument(away, "1", { docId: DOC, nodeId: null });
    expect(placeOf(back.panes["1"])).toEqual({
      selected: "deep",
      expanded: new Set(["inside", "two"]),
    });
  });

  it("moves every pane off a section that is gone, and only those", () => {
    const ws = selectSection(split, "2", "two");
    const settled = settleDocument(ws, DOC, treeOf({ one: null }));
    expect(placeOf(settled.panes["2"]).selected).toBe("one");
    expect(settled.panes["1"]).toBe(ws.panes["1"]);
    expect(settleDocument(ws, DOC, tree)).toBe(ws);
    expect(placeOf(settleDocument(ws, DOC, treeOf({})).panes["1"]).selected).toBeNull();
  });

  it("closes a pane, gives its neighbour the focus, and brings it back as it was", () => {
    const ws = selectSection(split, "2", "deep", tree);
    const closed = closePane(ws, "2");
    expect(paneIds(closed.layout)).toEqual(["1"]);
    expect(closed.focused).toBe("1");
    expect(lastClosed(closed)).toEqual({ docId: DOC, nodeId: "deep" });

    const reopened = reopenPane(closed);
    expect(paneIds(reopened.layout)).toEqual(["1", "2"]);
    expect(reopened.focused).toBe("2");
    expect(reopened.panes["2"]).toBe(ws.panes["2"]);
    expect(lastClosed(reopened)).toBeNull();
    // The last pane stays.
    expect(closePane(closed, "1")).toBe(closed);
  });

  it("goes back to one pane, whichever it is", () => {
    const three = splitPane(split, "1", "bottom", { docId: OTHER, nodeId: null });
    const alone = closeOtherPanes(three, "2");
    expect(paneIds(alone.layout)).toEqual(["2"]);
    expect(alone.focused).toBe("2");
    expect(Object.keys(alone.panes)).toEqual(["2"]);
  });

  it("moves a pane to a side of another, or swaps the two, keeping what they show", () => {
    const below = movePane(split, "1", "2", "bottom");
    expect(paneIds(below.layout)).toEqual(["2", "1"]);
    expect(layoutRects(below.layout).panes.get("1")).toEqual({ x: 0, y: 0.5, width: 1, height: 0.5 });
    expect(below.panes).toBe(split.panes);
    expect(below.focused).toBe("1");
    expect(paneIds(movePane(split, "1", "2", "center").layout)).toEqual(["2", "1"]);
    expect(movePane(split, "1", "1", "left")).toBe(split);
  });

  it("closes the panes of a deleted document, or shows the next one in the last pane", () => {
    const mixed = splitPane(start, "1", "right", { docId: OTHER, nodeId: null });
    const without = keepDocuments(mixed, (id) => id !== OTHER, "doc-c");
    expect(paneIds(without.layout)).toEqual(["1"]);
    expect(focusedPane(without).docId).toBe(DOC);
    // Nothing of a deleted document can be reopened.
    expect(lastClosed(keepDocuments(closePane(mixed, "2"), (id) => id !== OTHER))).toBeNull();

    const last = keepDocuments(split, (id) => id !== DOC, OTHER);
    expect(paneIds(last.layout)).toHaveLength(1);
    expect(focusedPane(last).docId).toBe(OTHER);
    expect(focusedPane(keepDocuments(start, () => false)).docId).toBeNull();
  });

  it("knows which documents are on screen and where", () => {
    const mixed = splitPane(split, "2", "bottom", { docId: OTHER, nodeId: null });
    expect(openDocuments(mixed)).toEqual([DOC, OTHER]);
    expect(paneShowing(mixed, DOC)).toBe("1");
    expect(paneShowing(focusPane(mixed, "2"), DOC)).toBe("2");
    expect(paneShowing(mixed, "doc-c")).toBeNull();
  });

  it("comes back the same after a restart", () => {
    const ws = resizeSplit(
      setDigestOpen(selectSection(split, "2", "deep", tree), "1", false),
      "s2",
      0.3
    );
    const restored = parsePanes(serializePanes(ws));
    expect(restored).not.toBeNull();
    expect(layoutRects(restored!.layout).panes).toEqual(layoutRects(ws.layout).panes);
    expect(restored!.focused).toBe("2");
    expect(placeOf(restored!.panes["2"])).toEqual(placeOf(ws.panes["2"]));
    expect(restored!.panes["1"].digestOpen).toBe(false);
    // New panes get ids of their own.
    expect(paneIds(splitPane(restored!, "1", "left", { docId: DOC, nodeId: null }).layout)).toEqual([
      "3",
      "1",
      "2",
    ]);
  });

  it("ignores stored panes it cannot trust", () => {
    const pane = (id: string) => ({ kind: "pane", id });
    const row = (first: unknown, second: unknown) => ({
      kind: "split",
      id: "s",
      direction: "row",
      ratio: null,
      first,
      second,
    });
    const stored = (layout: unknown) => JSON.stringify({ version: 1, layout, panes: [], focused: "1" });
    expect(parsePanes(null)).toBeNull();
    expect(parsePanes("{")).toBeNull();
    expect(parsePanes("[]")).toBeNull();
    expect(parsePanes(stored(row(pane("1"), pane("1"))))).toBeNull();
    expect(parsePanes(stored(row(pane("1"), null)))).toBeNull();
    expect(parsePanes(stored(pane('"]')))).toBeNull();
    const five = ["2", "3", "4", "5"].reduce<unknown>((rest, id) => row(rest, pane(id)), pane("1"));
    expect(parsePanes(stored(five))).toBeNull();
    // Panes with nothing in them are not worth restoring.
    expect(paneIds(parsePanes(stored(row(pane("1"), pane("2"))))!.layout)).toHaveLength(1);
  });
});
