import { describe, expect, it } from "vitest";
import { dropSpotAt } from "../panes/dropRegions";
import { insertBeside, layoutRects, leaf } from "../panes/layout";

const pair = layoutRects(insertBeside(leaf("1"), "1", "right", "2", "s")).panes;

describe("drop regions", () => {
  it("finds the pane and the nearest side, with the middle for the pane itself", () => {
    expect(dropSpotAt(pair, 0.03, 0.5, null)).toEqual({ paneId: "1", region: "left" });
    expect(dropSpotAt(pair, 0.47, 0.5, null)).toEqual({ paneId: "1", region: "right" });
    expect(dropSpotAt(pair, 0.75, 0.05, null)).toEqual({ paneId: "2", region: "top" });
    expect(dropSpotAt(pair, 0.75, 0.95, null)).toEqual({ paneId: "2", region: "bottom" });
    expect(dropSpotAt(pair, 0.75, 0.5, null)).toEqual({ paneId: "2", region: "center" });
  });

  it("is nowhere outside the editor area", () => {
    expect(dropSpotAt(pair, -0.01, 0.5, null)).toBeNull();
    expect(dropSpotAt(pair, 0.5, 1.2, null)).toBeNull();
  });

  it("holds on to a region at its border, so it does not flicker", () => {
    const one = layoutRects(leaf("1")).panes;
    // Just past the diagonal between left and top.
    expect(dropSpotAt(one, 0.2, 0.19, null)?.region).toBe("top");
    expect(dropSpotAt(one, 0.2, 0.19, { paneId: "1", region: "left" })?.region).toBe("left");
    expect(dropSpotAt(one, 0.2, 0.1, { paneId: "1", region: "left" })?.region).toBe("top");
    // Just outside the middle.
    expect(dropSpotAt(one, 0.3, 0.5, null)?.region).toBe("left");
    expect(dropSpotAt(one, 0.3, 0.5, { paneId: "1", region: "center" })?.region).toBe("center");
    // Only within the same pane.
    expect(dropSpotAt(one, 0.2, 0.19, { paneId: "9", region: "left" })?.region).toBe("top");
  });
});
