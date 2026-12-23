import { describe, expect, it } from "vitest";
import {
  clampShare,
  fits,
  insertBeside,
  layoutRects,
  leaf,
  neighbourOf,
  paneIds,
  removePane,
  setRatio,
  swapPanes,
  type PaneLayout,
} from "../panes/layout";

/** Rectangles as whole percentages: [left, top, width, height]. */
function percent(layout: PaneLayout): Record<string, number[]> {
  return Object.fromEntries(
    [...layoutRects(layout).panes].map(([id, r]) => [
      id,
      [r.x, r.y, r.width, r.height].map((value) => Math.round(value * 100)),
    ])
  );
}

const pair = insertBeside(leaf("1"), "1", "right", "2", "s1");
const row = insertBeside(pair, "2", "right", "3", "s2");
const grid = insertBeside(insertBeside(pair, "1", "bottom", "3", "s2"), "2", "bottom", "4", "s3");

describe("pane layout", () => {
  it("places a new pane on the side it was dropped", () => {
    expect(percent(insertBeside(leaf("1"), "1", "left", "2", "s"))).toEqual({
      "2": [0, 0, 50, 100],
      "1": [50, 0, 50, 100],
    });
    expect(percent(insertBeside(leaf("1"), "1", "top", "2", "s"))).toEqual({
      "2": [0, 0, 100, 50],
      "1": [0, 50, 100, 50],
    });
    expect(paneIds(insertBeside(leaf("1"), "1", "bottom", "2", "s"))).toEqual(["1", "2"]);
  });

  it("shares a row evenly however it is nested, until a divider is moved", () => {
    expect(percent(row)).toEqual({
      "1": [0, 0, 33, 100],
      "2": [33, 0, 33, 100],
      "3": [67, 0, 33, 100],
    });
    const moved = setRatio(row, "s1", 0.6);
    expect(percent(moved)["1"]).toEqual([0, 0, 60, 100]);
    expect(percent(moved)["2"]).toEqual([60, 0, 20, 100]);
    expect(percent(setRatio(moved, "s1", null))).toEqual(percent(row));
  });

  it("nests rows and columns, with a divider for each split", () => {
    expect(percent(grid)).toEqual({
      "1": [0, 0, 50, 50],
      "3": [0, 50, 50, 50],
      "2": [50, 0, 50, 50],
      "4": [50, 50, 50, 50],
    });
    expect(layoutRects(grid).dividers.map((d) => [d.id, d.direction, d.first, d.second])).toEqual([
      ["s1", "row", ["1", "3"], ["2", "4"]],
      ["s2", "column", ["1"], ["3"]],
      ["s3", "column", ["2"], ["4"]],
    ]);
  });

  it("gives a closed pane's room to its neighbour", () => {
    expect(percent(removePane(grid, "3")!)).toEqual({
      "1": [0, 0, 50, 100],
      "2": [50, 0, 50, 50],
      "4": [50, 50, 50, 50],
    });
    expect(removePane(leaf("1"), "1")).toBeNull();
    expect(removePane(grid, "nobody")).toBe(grid);
  });

  it("swaps two panes and leaves the shape alone", () => {
    const swapped = swapPanes(grid, "1", "4");
    expect(percent(swapped)["4"]).toEqual(percent(grid)["1"]);
    expect(percent(swapped)["1"]).toEqual(percent(grid)["4"]);
    expect(percent(swapped)["2"]).toEqual(percent(grid)["2"]);
  });

  it("keeps both sides of a divider usable, counting the panes inside them", () => {
    const area = { width: 1400, height: 800 };
    expect(clampShare(pair, "s1", 0.05, area)).toBeCloseTo(280 / 1400);
    expect(clampShare(pair, "s1", 0.99, area)).toBeCloseTo(1 - 280 / 1400);
    expect(clampShare(pair, "s1", 0.4, area)).toBe(0.4);
    // The right side holds two panes, so it needs twice the room.
    expect(clampShare(row, "s1", 0.9, area)).toBeCloseTo(1 - 560 / 1400);
    // Too small for both: each gets its part of the shortage.
    expect(clampShare(pair, "s1", 0.9, { width: 400, height: 800 })).toBeCloseTo(0.5);
  });

  it("refuses a split that would leave a pane too small, but not for panes already squeezed", () => {
    expect(fits(pair, row, { width: 900, height: 800 })).toBe(true);
    expect(fits(pair, row, { width: 800, height: 800 })).toBe(false);
    const below = insertBeside(pair, "2", "bottom", "3", "s2");
    expect(fits(pair, below, { width: 500, height: 800 })).toBe(true);
    expect(fits(pair, below, { width: 500, height: 380 })).toBe(false);
    // Not measured yet (or a test without layout): nothing to refuse on.
    expect(fits(pair, row, { width: 0, height: 0 })).toBe(true);
  });

  it("finds the neighbour that shares most of an edge", () => {
    expect(neighbourOf(grid, "1", "right")).toBe("2");
    expect(neighbourOf(grid, "1", "bottom")).toBe("3");
    expect(neighbourOf(grid, "4", "left")).toBe("3");
    expect(neighbourOf(grid, "1", "left")).toBeNull();
    const uneven = setRatio(removePane(grid, "4")!, "s2", 0.3);
    expect(neighbourOf(uneven, "2", "left")).toBe("3");
  });
});
