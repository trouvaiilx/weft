import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import { greetingFor } from "../home/greeting";
import { recentDocuments, timeAgo } from "../home/recentDocuments";
import { STARTERS } from "../home/starters";
import { createFromHome, openFromHome } from "../test/home";
import type { DocumentSummary } from "../types/ipc";

/**
 * The home page, through the whole app over the preview's two documents. What a
 * test creates stays for the tests after it.
 */

const SPEC = "Architecture Specification";
const STUDY = "Usability Study Protocol";

const sidebar = () => screen.getByRole("complementary", { name: "Workspace" });
const newDocument = () => within(sidebar()).getByRole("button", { name: "New document" });
const titleField = () => screen.getByLabelText("Document title");
const recentRows = () =>
  within(screen.getByRole("region", { name: "Recent" }))
    .getAllByRole("button")
    .map((row) => row.querySelector("[data-truncate]")?.textContent);

beforeEach(() => localStorage.clear());
afterEach(async () => {
  cleanup();
  await weftClient.setStudyMode("Review");
});

describe("home page", () => {
  it("is where the app starts, ready to name a document", async () => {
    render(<App />);
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent(/\S/);
    expect(titleField()).toHaveFocus();
    expect(recentRows()).toEqual([SPEC, STUDY]);
    // The backend has a document open; the app does not show it unasked.
    expect(screen.queryByRole("tree", { name: "Document outline" })).toBeNull();
  });

  it("marks New document as the current page only while home is showing", async () => {
    render(<App />);
    await screen.findByRole("heading", { level: 1 });
    expect(newDocument()).toHaveAttribute("aria-current", "page");
    await openFromHome(new RegExp(`^${SPEC}`));
    expect(newDocument()).not.toHaveAttribute("aria-current");
    fireEvent.click(newDocument());
    expect(newDocument()).toHaveAttribute("aria-current", "page");
  });

  it("comes with New document and Ctrl+N, and Back returns to the same section", async () => {
    render(<App />);
    await openFromHome(new RegExp(`^${SPEC}`));
    const section = screen.getByLabelText<HTMLInputElement>("Node title").value;

    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await waitFor(() => expect(titleField()).toHaveFocus());
    expect(screen.getByRole("button", { name: "Forward" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    await waitFor(() => expect(screen.getByLabelText("Node title")).toHaveValue(section));
  });

  it("creates a document with a starter's sections in order, and refuses one with no name", async () => {
    render(<App />);
    await screen.findByRole("heading", { level: 1 });
    const create = screen.getByRole("button", { name: "Create document" });
    expect(create).toHaveTextContent(/^Create$/);
    fireEvent.click(create);
    expect(screen.getByRole("alert")).toHaveTextContent("Give the document a name first.");
    expect(titleField()).toHaveFocus();

    fireEvent.change(titleField(), { target: { value: "  Weekly sync " } });
    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Start with: Blank" }));
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /^Meeting notes/ }));
    const starter = await screen.findByRole("button", { name: "Start with: Meeting notes" });
    expect(starter).toHaveAccessibleDescription("Agenda, Discussion, Decisions, Next steps");
    fireEvent.click(screen.getByRole("button", { name: "Create document" }));

    const outline = await screen.findByRole("tree", { name: "Document outline" });
    expect(within(outline).getAllByRole("treeitem").map((item) => item.textContent)).toEqual(
      STARTERS.find(({ id }) => id === "meeting")?.sections
    );
    expect(within(sidebar()).getByRole("button", { name: /^Weekly sync/ })).toHaveAttribute(
      "aria-current",
      "true"
    );
    await waitFor(() => expect(screen.getByLabelText("Node content")).toHaveFocus());
  });

  it("lists what was open last first, and keeps only ids and times", async () => {
    render(<App />);
    await openFromHome(new RegExp(`^${STUDY}`));
    fireEvent.click(newDocument());
    expect(recentRows().slice(0, 2)).toEqual([STUDY, SPEC]);
    expect(screen.getByRole("button", { name: /^Usability.*Just now$/ })).toBeInTheDocument();

    await createFromHome("Scratch");
    const id = () => localStorage.getItem("weft.recentDocuments") ?? "";
    await waitFor(() => expect(JSON.parse(id())).toHaveLength(2));
    expect(id()).not.toMatch(/Scratch|Usability/);
  });

  it("is the same in SilentMerge but for the unreviewed count", async () => {
    render(<App />);
    const recent = await screen.findByRole("region", { name: "Recent" });
    expect(within(recent).getByText("5")).toBeInTheDocument();
    const rows = recentRows();
    cleanup();

    await weftClient.setStudyMode("SilentMerge");
    render(<App />);
    const silent = await screen.findByRole("region", { name: "Recent" });
    expect(recentRows()).toEqual(rows);
    expect(within(silent).queryByText("5")).toBeNull();
    expect(silent).not.toHaveTextContent(/unreviewed/i);
  });

  it("keeps the last session until something is open", async () => {
    const first = render(<App />);
    await openFromHome(new RegExp(`^${STUDY}`));
    const kept = localStorage.getItem("weft.panes");
    expect(kept).not.toBeNull();
    first.unmount();
    render(<App />);
    await screen.findByRole("heading", { level: 1 });
    expect(localStorage.getItem("weft.panes")).toBe(kept);
    // One pane is no split to bring back; the document is in the list.
    expect(screen.queryByRole("button", { name: /reopen last split/i })).toBeNull();
  });
});

describe("greeting", () => {
  // 2026-12-22 is a Tuesday, a day with no greeting of its own.
  const at = (hour: number, day = 22) => new Date(2026, 11, day, hour, 30);
  const all = (now: Date, name: string | null = "Elena Vance") =>
    [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.999].map((pick) => greetingFor(name, now, pick));

  it("goes by the clock and the day", () => {
    expect(greetingFor("Elena Vance", at(9), 0)).toBe("Good morning, Elena");
    expect(greetingFor("Elena Vance", at(14), 0)).toBe("Good afternoon, Elena");
    expect(greetingFor("Elena Vance", at(19), 0)).toBe("Good evening, Elena");
    expect(greetingFor("Elena Vance", at(2), 0)).toBe(greetingFor("Elena Vance", at(23), 0));
    expect(all(at(9))).not.toContain("Good evening, Elena");
    expect(all(at(9, 25))).toContain("Happy Friday, Elena");
    expect(all(at(9))).not.toContain("Happy Friday, Elena");
    // Past midnight it is Friday, but still Thursday's evening.
    expect(all(at(1, 25))).not.toContain("Happy Friday, Elena");
  });

  it("keeps its line for one visit, varies between them, and works without a name", () => {
    expect(greetingFor("Elena", at(9), 0.4)).toBe(greetingFor("Elena", at(11), 0.4));
    expect(new Set(all(at(9))).size).toBeGreaterThan(4);
    for (const line of [...all(at(9), null), ...all(at(23), "  ")]) {
      expect(line).not.toMatch(/\{name\}|, ?\??$|undefined|Someone/);
    }
    expect(greetingFor("Elena", at(9), 0.4, true)).toBe("Welcome to Weft, Elena");
    expect(greetingFor("$& $1", at(9), 0)).toBe("Good morning, $&");
  });
});

describe("recent documents", () => {
  const doc = (id: string) => ({ doc_id: id }) as DocumentSummary;

  it("puts opened ones first, fills up with the rest, and skips what is gone", () => {
    const visits = [
      { docId: "c", atMs: 3 },
      { docId: "gone", atMs: 2 },
      { docId: "a", atMs: 1 },
    ];
    const list = recentDocuments([doc("a"), doc("b"), doc("c"), doc("d")], visits, 3);
    expect(list.map((r) => [r.doc.doc_id, r.atMs])).toEqual([
      ["c", 3],
      ["a", 1],
      ["b", null],
    ]);
  });

  it("says how long ago in the fewest words", () => {
    const now = new Date(2026, 11, 22, 15, 0).getTime();
    const ago = (...date: [number, number, number, number, number]) =>
      timeAgo(new Date(...date).getTime(), now);
    expect(timeAgo(now + 5000, now)).toBe("Just now");
    expect(ago(2026, 11, 22, 14, 48)).toBe("12 min ago");
    expect(ago(2026, 11, 22, 1, 0)).toBe("14 hr ago");
    expect(ago(2026, 11, 21, 23, 50)).toBe("Yesterday");
    expect(ago(2026, 11, 18, 9, 0)).toBe(
      new Date(2026, 11, 18).toLocaleDateString(undefined, { weekday: "long" })
    );
    expect(ago(2026, 10, 3, 9, 0)).not.toMatch(/2026|ago/);
    expect(ago(2025, 10, 3, 9, 0)).toMatch(/2025/);
  });
});
