import "@testing-library/jest-dom/vitest";
import { act, cleanup, createEvent, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import { isBrowserShortcut } from "../browserKeys";
import { matchesShortcut } from "../shortcuts";
import { openFromHome } from "../test/home";

/** F11, find next, and the browser shortcuts an app window must not have (FR-049, FR-050). */

const press = (key: string, init: KeyboardEventInit = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
const event = (key: string, init: KeyboardEventInit = {}) => new KeyboardEvent("keydown", { key, ...init });
const title = () => screen.getByLabelText<HTMLInputElement>("Node title").value;
const findBar = () => screen.queryByRole("dialog", { name: "Find in document" });

beforeEach(() => {
  localStorage.clear();
  resetPreviewMock();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the browser's own shortcuts", () => {
  const ctrl = { ctrlKey: true };
  const ctrlShift = { ctrlKey: true, shiftKey: true };

  it("are kept from the app: downloads, printing, find, reloading and developer tools", () => {
    for (const key of ["j", "J", "p", "s", "u", "o", "d", "h", "f", "g", "r"]) {
      expect(isBrowserShortcut(event(key, ctrl), true), `Ctrl+${key}`).toBe(true);
    }
    for (const key of ["I", "J", "C", "G", "R"]) {
      expect(isBrowserShortcut(event(key, ctrlShift), true), `Ctrl+Shift+${key}`).toBe(true);
    }
    for (const key of ["F3", "F5", "F7", "F12"]) {
      expect(isBrowserShortcut(event(key), true), key).toBe(true);
    }
  });

  it("leave typing, editing and Weft's other keys alone", () => {
    for (const key of ["a", "c", "v", "x", "z", "y", "b", "i", "k", "e"]) {
      expect(isBrowserShortcut(event(key, ctrl), true), `Ctrl+${key}`).toBe(false);
    }
    expect(isBrowserShortcut(event("j"), true)).toBe(false);
    expect(isBrowserShortcut(event("F2"), true)).toBe(false);
    // AltGr, which types characters.
    expect(isBrowserShortcut(event("j", { ctrlKey: true, altKey: true }), true)).toBe(false);
  });

  it("are found by the letter, not the place, except where the layout has no such letter", () => {
    expect(isBrowserShortcut(event("о", { ...ctrl, code: "KeyJ" }), true)).toBe(true);
    // Dvorak: this is Copy, on the key that says I.
    expect(isBrowserShortcut(event("c", { ...ctrl, code: "KeyI" }), true)).toBe(false);
  });

  it("keep reloading and developer tools in the browser preview", async () => {
    expect(isBrowserShortcut(event("I", ctrlShift), false)).toBe(false);
    expect(isBrowserShortcut(event("F12"), false)).toBe(false);
    expect(isBrowserShortcut(event("r", ctrl), false)).toBe(false);
    render(<App />);
    await openFromHome();
    expect(press("j", ctrl)).toBe(false);
    expect(press("F12")).toBe(true);
    // Also with a dialog open, where Weft's own shortcuts rest.
    press(",", ctrl);
    await screen.findByRole("dialog", { name: "Settings" });
    expect(press("j", ctrl)).toBe(false);
    expect(press("g", ctrl)).toBe(false);
  });
});

describe("full screen", () => {
  it("fills the screen with F11, without window buttons, and says how to leave", async () => {
    let full = false;
    const toggle = vi.spyOn(weftClient, "toggleFullScreen").mockImplementation(async () => (full = !full));
    vi.spyOn(weftClient, "isWindowFullScreen").mockImplementation(async () => full);
    render(<App />);
    await openFromHome();
    const header = () => document.querySelector(".pane-header") as HTMLElement;
    expect(screen.getByRole("group", { name: "Window controls" })).toBeInTheDocument();
    expect(header()).toHaveAttribute("data-tauri-drag-region");

    expect(press("F11")).toBe(false);
    await waitFor(() =>
      expect(screen.queryByRole("group", { name: "Window controls" })).not.toBeInTheDocument()
    );
    expect(document.querySelector(".app-shell")).toHaveAttribute("data-full-screen");
    expect(document.querySelector("[data-announcer]")).toHaveTextContent("Press F11 to leave full screen.");
    // It has nowhere to be dragged to.
    expect(document.querySelector("[data-tauri-drag-region]")).toBeNull();
    // Held down, the key counts once.
    press("F11", { repeat: true });
    expect(toggle).toHaveBeenCalledOnce();

    fireEvent.contextMenu(header());
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: /maximize/i })).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(within(menu).getByRole("menuitem", { name: /exit full screen/i }));
    expect(await screen.findByRole("group", { name: "Window controls" })).toBeInTheDocument();
  });

  it("follows the window when something else fills or leaves the screen", async () => {
    let resized = () => {};
    let full = false;
    vi.spyOn(weftClient, "isWindowFullScreen").mockImplementation(async () => full);
    vi.spyOn(weftClient, "onWindowResized").mockImplementation(async (callback) => {
      resized = callback;
      return () => {};
    });
    render(<App />);
    await openFromHome();
    full = true;
    act(() => resized());
    await waitFor(() => expect(document.querySelector(".app-shell")).toHaveAttribute("data-full-screen"));
  });

  it("works over a dialog", async () => {
    const toggle = vi.spyOn(weftClient, "toggleFullScreen").mockResolvedValue(true);
    render(<App />);
    await openFromHome();
    press(",", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Settings" });
    press("F11");
    await waitFor(() => expect(toggle).toHaveBeenCalledOnce());
  });
});

describe("find next", () => {
  const search = (text: string) => {
    press("f", { ctrlKey: true });
    fireEvent.change(screen.getByRole("textbox", { name: "Find in document" }), { target: { value: text } });
  };
  const count = () => within(findBar() as HTMLElement).getByRole("status").textContent;

  beforeEach(async () => {
    render(<App />);
    await openFromHome(/^Architecture Specification/);
  });

  it("opens an empty find bar when nothing was searched for yet", async () => {
    expect(press("g", { ctrlKey: true })).toBe(false);
    expect(await screen.findByRole("textbox", { name: "Find in document" })).toHaveValue("");
  });

  it("goes on with the last search once the bar is closed, both ways", async () => {
    search("sync");
    const total = Number(count()?.split(" of ")[1]);
    expect(total).toBeGreaterThan(3);
    const first = Number(count()?.split(" of ")[0]);
    press("Escape");
    await waitFor(() => expect(findBar()).toBeNull());

    press("g", { ctrlKey: true });
    await waitFor(() => expect(findBar()).not.toBeNull());
    expect(screen.getByRole("textbox", { name: "Find in document" })).toHaveValue("sync");
    expect(count()).toBe(`${first + 1} of ${total}`);
    press("G", { ctrlKey: true, shiftKey: true });
    expect(count()).toBe(`${first} of ${total}`);
    press("F3");
    press("F3");
    expect(count()).toBe(`${first + 2} of ${total}`);
    press("F3", { shiftKey: true });
    expect(count()).toBe(`${first + 1} of ${total}`);
  });

  it("starts from the open section when that is not where the search was", async () => {
    search("contributor");
    await waitFor(() => expect(title()).not.toMatch(/^1\. /));
    press("Escape");
    await waitFor(() => expect(findBar()).toBeNull());
    fireEvent.click(screen.getByRole("treeitem", { name: /^1\. Offline/ }));
    await waitFor(() => expect(title()).toMatch(/^1\. /));
    press("g", { ctrlKey: true });
    await waitFor(() => expect(count()).toMatch(/^1 of /));
  });

  it("searches another pane for the same words", async () => {
    search("review");
    press("Escape");
    await waitFor(() => expect(findBar()).toBeNull());
    press("\\", { ctrlKey: true });
    await waitFor(() => expect(document.querySelectorAll(".pane")).toHaveLength(2));
    press("g", { ctrlKey: true });
    const field = await screen.findByRole("textbox", { name: "Find in document" });
    expect(field).toHaveValue("review");
    expect(field.closest(".pane")).toHaveAttribute("data-focused", "true");
  });
});

describe("matching a shortcut", () => {
  it("reads named keys, whatever their case, and refuses extra modifiers", () => {
    expect(matchesShortcut(event("F11"), "F11")).toBe(true);
    expect(matchesShortcut(event("F11", { shiftKey: true }), "F11")).toBe(false);
    expect(matchesShortcut(event("F3", { shiftKey: true }), "shift+F3")).toBe(true);
    expect(matchesShortcut(createEvent.keyDown(document.body, { key: "g", ctrlKey: true, metaKey: true }) as KeyboardEvent, "mod+g")).toBe(false);
  });
});
