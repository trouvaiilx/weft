import { describe, expect, it } from "vitest";
import { findOccurrences, firstMatchFrom, outlineOrder, searchOutline } from "../find";
import { ancestorsOf } from "../outline";
import type { ProjectedNode, ProjectedTree } from "../types/ipc";

function node(id: string, parent: string | null, title: string, body: string, children: string[] = []): ProjectedNode {
  return {
    id,
    parent_id: parent,
    raw_parent_id: parent,
    order_key: id,
    title,
    body,
    children,
    rescued: false,
    cycle_broken: false,
  };
}

// a ─┬─ a1 ── a1x
//    └─ a2
// b
const tree: ProjectedTree = {
  heads: [],
  has_uncommitted_ops: false,
  roots: ["a", "b"],
  nodes: {
    a: node("a", null, "Alpha plan", "Plan the alpha.", ["a1", "a2"]),
    a1: node("a1", "a", "Plan A1", "", ["a1x"]),
    a1x: node("a1x", "a1", "Deep", "no match here, or a plan? PLAN!"),
    a2: node("a2", "a", "Second", "Nothing"),
    b: node("b", null, "Beta", "Last plan."),
  },
  tombstones: {},
  anomalies: [],
};

describe("find in document", () => {
  it("finds every occurrence ignoring case, treating the query as plain text", () => {
    expect(findOccurrences("Plan the plan, PLAN.", "plan")).toEqual([
      [0, 4],
      [9, 13],
      [15, 19],
    ]);
    expect(findOccurrences("a+b (a+b)", "(a+b)")).toEqual([[4, 9]]);
    expect(findOccurrences("aaaa", "aa")).toEqual([
      [0, 2],
      [2, 4],
    ]);
    expect(findOccurrences("anything", "")).toEqual([]);
  });

  it("walks the outline depth-first and survives a cycle", () => {
    expect(outlineOrder(tree)).toEqual(["a", "a1", "a1x", "a2", "b"]);
    const cyclic: ProjectedTree = {
      ...tree,
      roots: ["x"],
      nodes: { x: node("x", null, "X", "", ["y"]), y: node("y", "x", "Y", "", ["x"]) },
    };
    expect(outlineOrder(cyclic)).toEqual(["x", "y"]);
  });

  it("orders matches by outline, title before body, numbering each field's occurrences", () => {
    const matches = searchOutline(tree, "plan");
    expect(matches.map((m) => `${m.nodeId}:${m.field}:${m.occurrence}`)).toEqual([
      "a:title:0",
      "a:body:0",
      "a1:title:0",
      "a1x:body:0",
      "a1x:body:1",
      "b:body:0",
    ]);
    expect(matches[1]).toMatchObject({ start: 0, end: 4 });
    expect(searchOutline(tree, "")).toEqual([]);
  });

  it("starts a new search at the selected section, wrapping round to the first match", () => {
    const matches = searchOutline(tree, "plan");
    expect(firstMatchFrom(matches, tree, null)).toBe(0);
    expect(firstMatchFrom(matches, tree, "a1")).toBe(2);
    // a2 has no match: the next one after it in outline order.
    expect(firstMatchFrom(matches, tree, "a2")).toBe(5);
    expect(firstMatchFrom(searchOutline(tree, "alpha"), tree, "b")).toBe(0);
    expect(firstMatchFrom([], tree, "a")).toBe(-1);
  });

  it("lists a section's ancestors nearest first", () => {
    expect(ancestorsOf(tree, "a1x")).toEqual(["a1", "a"]);
    expect(ancestorsOf(tree, "b")).toEqual([]);
  });
});
