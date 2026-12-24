import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { resetPreviewMock } from "../api/previewMock";
import { weftClient } from "../api/weftClient";
import { App } from "../App";
import { EditDetails } from "../components/DigestEdit";
import { bodyEditorFor } from "../bodyEditorRegistry";
import { describeFormatChange, rangeKinds, sectionChanges } from "../sectionChanges";
import { openFromHome } from "../test/home";
import type { DiffEntry, FormatChange, ProjectedNode, SemanticFacet } from "../types/ipc";

/** What changed in a section: in words in the digest, and marked in its text (FR-036, FR-048). */

const digest = () => screen.getByRole("complementary", { name: /review digest/i });
const row = (name: RegExp) => within(digest()).getByRole("button", { name });
const bar = () => screen.queryByRole("group", { name: "Changes since your last review" });
const marks = (kind: string) =>
  [...document.querySelectorAll(`.editor-body-prose .change-mark--${kind}`)].map(
    (mark) => mark.textContent
  );

/** Opens a digest row and presses its "Go to section". */
function goTo(name: RegExp) {
  const head = row(name);
  if (head.getAttribute("aria-expanded") === "false") fireEvent.click(head);
  fireEvent.click(
    within(head.closest("li") as HTMLElement).getByRole("button", { name: "Go to section" })
  );
}

beforeEach(async () => {
  localStorage.clear();
  resetPreviewMock();
  render(<App />);
  await openFromHome(/^Architecture Specification/);
});
afterEach(cleanup);

describe("Go to section", () => {
  it("opens the section and marks its new text, formatting and title, with a key", async () => {
    goTo(/^1\.2 Direct/);
    await waitFor(() =>
      expect(screen.getByLabelText("Node title")).toHaveValue("1.2 Direct LAN WebSocket Sync")
    );
    expect(marks("text")).toEqual([
      "session-shared document catalogs and multi-round Automerge",
      "local TCP/WebSocket connections",
      "645",
    ]);
    expect(marks("format").join("")).toBe("Interrupted transfers retain partial sync state safely.");
    expect(document.querySelector(".editor-title-field")).toHaveAttribute("data-changed", "rename");

    const key = bar() as HTMLElement;
    expect(within(key).getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "Renamed from “1.2 LAN Sync Framing”",
      "New text",
      "Formatting",
    ]);
    fireEvent.click(within(key).getByRole("button", { name: "Hide changes" }));
    expect(bar()).toBeNull();
    expect(marks("text")).toEqual([]);
    expect(document.querySelector(".editor-title-field")).not.toHaveAttribute("data-changed");
  });

  it("marks a new section whole, and one that moved at its Parent", async () => {
    goTo(/^2\.1 Honest/);
    await waitFor(() => expect(bar()).toHaveTextContent("New section"));
    expect(marks("text").join("")).toBe(document.querySelector(".editor-body-prose")?.textContent);

    goTo(/^2\.2 Snapshot/);
    await waitFor(() => expect(bar()).toHaveTextContent("Rescued from deleted “Legacy Relay"));
    expect(marks("text")).toEqual([]);
    expect(document.querySelector(".editor-parent-control")).toHaveAttribute("data-changed", "true");
  });

  it("puts the marks away with Escape, on leaving the section, and once the user writes", async () => {
    goTo(/^1\.2 Direct/);
    await waitFor(() => expect(marks("text")).toHaveLength(3));
    fireEvent.keyDown(screen.getByLabelText("Node content"), { key: "Escape" });
    expect(bar()).toBeNull();

    goTo(/^1\.2 Direct/);
    expect(bar()).not.toBeNull();
    const outline = screen.getByRole("tree", { name: "Document outline" });
    fireEvent.click(within(outline).getByRole("treeitem", { name: /^1\.1/ }));
    expect(bar()).toBeNull();
    fireEvent.click(within(outline).getByRole("treeitem", { name: /^1\.2/ }));
    expect(bar()).toBeNull();

    goTo(/^1\.2 Direct/);
    await waitFor(() => expect(marks("text")).toHaveLength(3));
    bodyEditorFor(screen.getByLabelText("Node content"))?.commands.insertContent("x");
    await waitFor(() => expect(bar()).toBeNull());
    expect(marks("text")).toEqual([]);
  });

  it("drops the marks when the changes are marked reviewed", async () => {
    goTo(/^1\.2 Direct/);
    await waitFor(() => expect(bar()).not.toBeNull());
    fireEvent.click(within(digest()).getByRole("button", { name: "Mark reviewed" }));
    await waitFor(() => expect(bar()).toBeNull());
    expect(marks("text")).toEqual([]);
  });

  it("does not mark text with changes meant for another version of it", async () => {
    const view = await weftClient.getDocumentView("8f4b2a10-3e1c-4d2b-9a88-010203040501");
    const entry = view.review_digest?.entries[0] as DiffEntry;
    const node = view.projected_tree.nodes[entry.node_id];
    const changes = sectionChanges(entry, { ...node, body: `${node.body} And more.` }, null);
    expect(changes.bodyLength).toBe(node.body.length);
  });
});

describe("formatting in the digest", () => {
  const change = (part: Partial<FormatChange>): FormatChange => ({
    text: "words",
    added: {},
    removed: {},
    ...part,
  });

  it("is listed change by change, in words and in its new look", async () => {
    fireEvent.click(row(/^1\.2 Direct/));
    const list = within(digest()).getByRole("list", { name: "Formatting changes" });
    const items = within(list).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("Paragraph to Quote");
    expect(items[1]).toHaveTextContent("Bold added");
    expect(within(items[1]).getByText("partial sync state").closest("strong")).not.toBeNull();
    expect(row(/^1\.2 Direct/)).toHaveTextContent("Edited, formatted");
  });

  it("names what happened to the text", () => {
    const paragraph = { type: "paragraph", parents: [] } as const;
    const say = (part: Partial<FormatChange>) => describeFormatChange(change(part));
    expect(say({ added: { bold: true, italic: true } })).toBe("Bold and italic added");
    expect(say({ added: { code: true }, removed: { strike: true } })).toBe(
      "Inline code added, strikethrough removed"
    );
    expect(say({ added: { link: "https://b.example" }, removed: { link: "https://a.example" } })).toBe(
      "Link changed"
    );
    expect(
      say({ block: { from: { ...paragraph, parents: [] }, to: { type: "heading", level: 2, parents: [] } } })
    ).toEqual({ from: "Paragraph", to: "Heading 2" });
    expect(
      say({
        block: {
          from: { type: "unordered-list-item", parents: [] },
          to: { type: "unordered-list-item", parents: ["unordered-list-item"] },
        },
      })
    ).toBe("Indented");
  });

  it("shows the first few of many and the rest on request", () => {
    cleanup();
    const changes = Array.from({ length: 8 }, (_, n) =>
      change({ text: `word ${n}`, added: { bold: true } })
    );
    render(
      <EditDetails
        edit={{ before_excerpt: "a", after_excerpt: "a", formatting_changed: true, format_changes: changes }}
      />
    );
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
    fireEvent.click(screen.getByRole("button", { name: "Show 3 more formatting changes" }));
    expect(screen.getAllByRole("listitem")).toHaveLength(8);
  });

  it("fades an excerpt where it was cut, and keeps dots the author wrote", () => {
    cleanup();
    const { container } = render(
      <EditDetails
        edit={{
          before_excerpt: "Wait...",
          after_excerpt: "...the middle of a long sentence that goes on...",
          after_cut: { start: true, end: true },
        }}
      />
    );
    const [before, after] = container.querySelectorAll(".digest-excerpt-text");
    expect(before).toHaveTextContent("Wait...");
    expect(before.querySelector(".cut-end")).toBeNull();
    expect(after.textContent).not.toContain("...");
    expect(after.querySelector(".cut-start")).toHaveTextContent("the middle");
    expect(after.querySelector(".cut-end")).toHaveTextContent("goes on");
  });
});

describe("what an entry says about its section", () => {
  const node = { body: "Some text", title: "T" } as ProjectedNode;
  const entry = (...facets: SemanticFacet[]) => ({ facets }) as DiffEntry;
  const notes = (...facets: SemanticFacet[]) =>
    sectionChanges(entry(...facets), node, null).notes.map((note) => note.text);

  it("names moves, reorders and edits that cancelled out", () => {
    const move = { old_path: ["A", "B"], new_path: ["C"], old_parent: "b", new_parent: "c" };
    expect(notes({ Move: move })).toEqual(["Moved from “A / B”"]);
    expect(notes({ Move: { ...move, old_path: [], old_parent: null } })).toEqual([
      "Moved from the top level",
    ]);
    expect(notes({ Move: { ...move, old_parent: "c" } })).toEqual(["Reordered"]);
    expect(notes({ Edit: { before_excerpt: "a", after_excerpt: "a" } })).toEqual(["Edited"]);
  });

  it("lists the kinds of mark in one order", () => {
    expect(
      rangeKinds([
        { start: 3, end: 3, kind: "removed" },
        { start: 4, end: 6, kind: "text" },
        { start: 7, end: 9, kind: "text" },
      ])
    ).toEqual(["text", "removed"]);
  });
});
