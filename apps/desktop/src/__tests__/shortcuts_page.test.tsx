import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import { SHORTCUT_GROUPS, describePress, searchShortcuts, shortcutsFor } from "../shortcutList";
import { openFromHome } from "../test/home";

/** Settings, Keyboard shortcuts, and the shortcuts for moving about and importing (FR-051). */

const press = (key: string, init: KeyboardEventInit = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
const event = (key: string, init: KeyboardEventInit = {}) => new KeyboardEvent("keydown", { key, ...init });
const labels = (groups: ReturnType<typeof searchShortcuts>) =>
  groups.flatMap((group) => group.items.map((item) => item.label));
const settings = () => screen.getByRole("dialog", { name: "Settings" });
const rows = () => [...settings().querySelectorAll("dt")].map((term) => term.textContent);
const title = () => screen.getByLabelText<HTMLInputElement>("Node title");

beforeEach(async () => {
  localStorage.clear();
  resetPreviewMock();
  render(<App />);
  await openFromHome(/^Architecture Specification/);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the list of shortcuts", () => {
  it("names each shortcut once, and gives no two the same keys", () => {
    const items = SHORTCUT_GROUPS.flatMap((group) => group.items);
    expect(new Set(items.map((item) => item.id)).size).toBe(items.length);
    const keys = items.flatMap((item) => [...item.keys, ...(item.alsoKeys ?? [])]);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it("is searched by what they do and by whole keys", () => {
    expect(labels(searchShortcuts("split"))).toEqual(["Split right", "Split down"]);
    expect(labels(searchShortcuts("ctrl g"))).toEqual(["Next match", "Previous match"]);
    expect(labels(searchShortcuts("Ctrl+G"))).toEqual(["Next match"]);
    expect(labels(searchShortcuts("f11"))).toEqual(["Full screen"]);
    expect(labels(searchShortcuts("f1"))).toEqual([]);
  });

  it("is searched by pressing the keys, those in the middle of a range too", () => {
    expect(labels(shortcutsFor(event("n", { ctrlKey: true })))).toEqual(["New document"]);
    expect(labels(shortcutsFor(event("3", { ctrlKey: true })))).toEqual(["Go to a pane"]);
    expect(labels(shortcutsFor(event("Escape")))).toEqual(["Close a menu or dialog"]);
    expect(labels(shortcutsFor(event("q", { ctrlKey: true })))).toEqual([]);
    expect(describePress(event("Shift", { shiftKey: true }))).toBeNull();
    expect(describePress(event("*", { ctrlKey: true, shiftKey: true, code: "Digit8" }))).toBe("mod+shift+8");
    expect(describePress(event("ArrowUp", { altKey: true }))).toBe("alt+↑");
  });
});

describe("the Keyboard shortcuts page", () => {
  it("opens with Ctrl+/, in its own search field, and again over another page", async () => {
    press("/", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Settings" });
    const search = within(settings()).getByRole("searchbox", { name: "Search shortcuts" });
    expect(search).toHaveFocus();
    expect(rows().slice(0, 2)).toEqual(["New document", "Find in document"]);
    // Every key in a cap of its own, and "or" between two ways.
    const next = [...settings().querySelectorAll(".shortcut-row")].find((row) =>
      row.textContent?.startsWith("Next match")
    );
    expect([...next!.querySelectorAll("kbd")].map((cap) => cap.textContent)).toEqual(["Ctrl", "G", "F3"]);
    expect(next).toHaveTextContent("Ctrl GorF3");

    fireEvent.click(within(settings()).getByRole("button", { name: "Profile" }));
    expect(rows()).toEqual([]);
    press("/", { ctrlKey: true });
    await waitFor(() => expect(rows().length).toBeGreaterThan(20));
  });

  it("filters by name, folds the full list away, and says when nothing matches", async () => {
    press("/", { ctrlKey: true });
    const search = await screen.findByRole("searchbox", { name: "Search shortcuts" });
    const all = within(settings()).getByRole("button", { name: "All shortcuts" });
    fireEvent.click(all);
    expect(all).toHaveAttribute("aria-expanded", "false");
    expect(within(settings()).queryByRole("region", { name: "Panes" })).toBeNull();

    fireEvent.change(search, { target: { value: "pane" } });
    expect(rows()).toContain("Close pane");
    expect(rows()).not.toContain("New document");
    fireEvent.change(search, { target: { value: "qwerty" } });
    expect(settings()).toHaveTextContent("No shortcuts match “qwerty”");
    // Escape clears the field before it closes Settings.
    press("Escape");
    expect(search).toHaveValue("");
    expect(settings()).toBeInTheDocument();
    press("Escape");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull());
  });

  it("looks a shortcut up by its keys without running it", async () => {
    const toggle = vi.spyOn(weftClient, "toggleFullScreen").mockResolvedValue(true);
    press("/", { ctrlKey: true });
    await screen.findByRole("searchbox", { name: "Search shortcuts" });
    const button = within(settings()).getByRole("button", { name: "Search by pressing keys" });
    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-pressed", "true");
    const field = within(settings()).getByRole("searchbox", { name: "Press the keys to look for" });
    expect(field).toHaveFocus();

    expect(press("F11")).toBe(false);
    expect(rows()).toEqual(["Full screen"]);
    expect(field).toHaveValue("F11");
    expect(toggle).not.toHaveBeenCalled();
    press(",", { ctrlKey: true });
    expect(rows()).toEqual(["Open settings"]);
    press("q", { ctrlKey: true });
    expect(settings()).toHaveTextContent("Nothing uses Ctrl Q");
    // Tab still leaves the field, and Escape stops listening first.
    expect(press("Tab")).toBe(true);
    press("Escape");
    expect(button).toHaveAttribute("aria-pressed", "false");
    expect(settings()).toBeInTheDocument();
  });

  it("is found from the search of all settings", async () => {
    press(",", { ctrlKey: true });
    const search = await screen.findByRole("searchbox", { name: "Search settings" });
    fireEvent.change(search, { target: { value: "zoom" } });
    expect(within(settings()).getByRole("button", { name: /^zoom/i })).toBeInTheDocument();
    expect(rows()).toEqual(["Zoom in", "Zoom out", "Reset zoom", "Zoom with the mouse"]);
  });
});

describe("the new shortcuts", () => {
  it("walk the sections in outline order, and stop at the ends", async () => {
    fireEvent.click(screen.getAllByRole("treeitem")[0]);
    await waitFor(() => expect(title().value).toMatch(/^1\. /));
    expect(press("ArrowUp", { altKey: true })).toBe(false);
    expect(title().value).toMatch(/^1\. /);
    expect(document.querySelector("[data-announcer]")).toHaveTextContent("This is the first section.");
    // From the outline row too, whose own arrows only move the focus.
    screen.getAllByRole("treeitem")[0].focus();
    press("ArrowDown", { altKey: true });
    expect(title().value).toMatch(/^1\.1 /);
    press("ArrowDown", { altKey: true });
    expect(title().value).toMatch(/^1\.2 /);
    press("ArrowUp", { altKey: true });
    expect(title().value).toMatch(/^1\.1 /);
  });

  it("leave Alt+↓ to a list that opens with it", async () => {
    fireEvent.click(screen.getAllByRole("treeitem")[0]);
    await waitFor(() => expect(title().value).toMatch(/^1\. /));
    const picker = screen.getByRole("combobox", { name: "Parent" });
    picker.focus();
    press("ArrowDown", { altKey: true });
    expect(picker).toHaveAttribute("aria-expanded", "true");
    expect(title().value).toMatch(/^1\. /);
  });

  it("keep the keyboard in the text while walking", async () => {
    fireEvent.click(screen.getAllByRole("treeitem")[0]);
    await waitFor(() => expect(title().value).toMatch(/^1\. /));
    screen.getByLabelText("Node content").focus();
    press("ArrowDown", { altKey: true });
    expect(title().value).toMatch(/^1\.1 /);
    expect(screen.getByLabelText("Node content")).toHaveFocus();
    title().focus();
    press("ArrowDown", { altKey: true });
    expect(title()).toHaveFocus();
    expect(title().value).toMatch(/^1\.2 /);
  });

  it("add a section below the open one", async () => {
    fireEvent.click(screen.getAllByRole("treeitem")[0]);
    await waitFor(() => expect(title().value).toMatch(/^1\. /));
    // From the text, whose editor claims every Enter.
    const text = screen.getByLabelText("Node content");
    const before = text.innerHTML;
    text.focus();
    press("Enter", { ctrlKey: true, shiftKey: true, keyCode: 13 });
    expect(text.innerHTML).toBe(before);
    expect(await screen.findByLabelText("New section title")).toHaveFocus();
    expect(screen.getByText(/new section below/i)).toBeInTheDocument();
  });

  it("import a .weft file, but not while a dialog is open", async () => {
    const pick = vi.spyOn(weftClient, "pickImportPath").mockResolvedValue(null);
    press("o", { ctrlKey: true });
    expect(pick).toHaveBeenCalledOnce();
    press(",", { ctrlKey: true });
    await screen.findByRole("dialog", { name: "Settings" });
    expect(press("o", { ctrlKey: true })).toBe(false);
    expect(pick).toHaveBeenCalledOnce();
  });
});
