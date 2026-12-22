import { describe, expect, it } from "vitest";
import { EMPTY_HISTORY, step, visit } from "../panes/history";

const at = (docId: string, nodeId: string | null) => ({ docId, nodeId });
const anywhere = () => true;

describe("pane history", () => {
  it("goes back and forward, and a new visit drops what was ahead", () => {
    let history = [at("a", "1"), at("a", "2"), at("b", "3")].reduce(visit, EMPTY_HISTORY);
    expect(step(history, 1, anywhere)).toBeNull();

    const back = step(history, -1, anywhere)!;
    expect(back.place).toEqual(at("a", "2"));
    // Arriving where Back led is not a new visit.
    history = visit(back.history, back.place);
    expect(history).toBe(back.history);
    expect(step(history, 1, anywhere)?.place).toEqual(at("b", "3"));

    history = visit(history, at("a", "9"));
    expect(step(history, 1, anywhere)).toBeNull();
    expect(step(history, -1, anywhere)?.place).toEqual(at("a", "2"));
  });

  it("counts opening a document and landing on its first section as one visit", () => {
    const history = [at("a", "1"), at("b", null), at("b", "3")].reduce(visit, EMPTY_HISTORY);
    expect(history.entries).toEqual([at("a", "1"), at("b", "3")]);
  });

  it("skips places that are gone", () => {
    const history = [at("a", "1"), at("gone", "2"), at("b", "3")].reduce(visit, EMPTY_HISTORY);
    expect(step(history, -1, (place) => place.docId !== "gone")?.place).toEqual(at("a", "1"));
    expect(step(history, -1, () => false)).toBeNull();
  });
});
