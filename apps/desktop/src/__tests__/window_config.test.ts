import { describe, expect, it } from "vitest";
import shared from "../../src-tauri/tauri.conf.json";
import linux from "../../src-tauri/tauri.linux.conf.json";
import macos from "../../src-tauri/tauri.macos.conf.json";
import windows from "../../src-tauri/tauri.windows.conf.json";

/**
 * TEST-081: a system's own file replaces the shared list of windows as a whole, so what holds for
 * one must be in both.
 */
type Window = Record<string, unknown>;
const windowsOf = (config: object) =>
  (config as { app?: { windows?: Window[] } }).app?.windows ?? shared.app.windows;

describe("window configuration", () => {
  it.each([
    ["Windows", windows],
    ["macOS", macos],
    ["Linux", linux],
  ])("leaves the one window of %s to Weft, which says why when it cannot be opened", (_, config) => {
    expect(windowsOf(config)).toEqual([expect.objectContaining({ label: "main", create: false })]);
  });

  it("gives macOS the same window, apart from its frame", () => {
    const frame = ["decorations", "titleBarStyle", "hiddenTitle", "trafficLightPosition"];
    const plain = (window: Window) =>
      Object.fromEntries(Object.entries(window).filter(([key]) => !frame.includes(key)));
    expect(windowsOf(macos).map(plain)).toEqual(windowsOf(shared).map(plain));
  });
});
