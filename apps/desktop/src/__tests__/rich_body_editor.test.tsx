import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BodyEditor, type BodyEditorProps } from "../components/BodyEditor";
import { plainOffsetToPos } from "../plainBody";
import { blocksEqual, plainBlocks, plainText } from "../richText";
import { bodyEditorOf, bodyText } from "../test/bodyEditor";
import type { BodyBlock } from "../types/ipc";

/** TEST-058: formatting in the section body editor (Stage 6e, FR-035, UC-040, AC-048). */

const FORMATTED: BodyBlock[] = [
  { type: "heading", level: 2, parents: [], spans: [{ text: "Plan", marks: {} }] },
  {
    type: "paragraph",
    parents: [],
    spans: [
      { text: "Use ", marks: {} },
      { text: "bold", marks: { bold: true } },
      { text: " and ", marks: {} },
      { text: "code", marks: { code: true } },
    ],
  },
  { type: "unordered-list-item", parents: [], spans: [{ text: "one", marks: {} }] },
  { type: "ordered-list-item", parents: ["unordered-list-item"], spans: [{ text: "one a", marks: {} }] },
  { type: "paragraph", parents: ["blockquote"], spans: [{ text: "quoted", marks: { italic: true } }] },
];

function renderRich(value: BodyBlock[]) {
  const onChange = vi.fn<(blocks: BodyBlock[]) => void>();
  const props: BodyEditorProps = { value, onChange, placeholder: "Write this section", find: null };
  const utils = render(<BodyEditor {...props} />);
  const element = screen.getByRole("textbox", { name: "Node content" });
  const editor = bodyEditorOf(element);
  const toolbar = screen.getByRole("toolbar", { name: "Formatting" });
  const rerender = (next: BodyBlock[]) => utils.rerender(<BodyEditor {...props} value={next} />);
  const last = () => onChange.mock.calls[onChange.mock.calls.length - 1]?.[0];
  const button = (name: string) => within(toolbar).getByRole("button", { name });
  /** Selects [start, end) of the plain text and focuses the editor. */
  const select = (start: number, end = start) =>
    act(() => {
      editor.commands.setTextSelection({
        from: plainOffsetToPos(editor.state.doc, start),
        to: plainOffsetToPos(editor.state.doc, end),
      });
      editor.view.focus();
    });
  return { element, editor, toolbar, onChange, rerender, last, button, select };
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("rich section body", () => {
  it("shows headings, marks, nested lists and quotes, with the plain text unchanged", () => {
    const { element } = renderRich(FORMATTED);
    expect(element.querySelector("h2")).toHaveTextContent("Plan");
    expect(element.querySelector("strong")).toHaveTextContent("bold");
    expect(element.querySelector("code")).toHaveTextContent("code");
    expect(element.querySelector("ul > li > ol > li")).toHaveTextContent("one a");
    expect(element.querySelector("blockquote em")).toHaveTextContent("quoted");
    expect(bodyText(element)).toBe(plainText(FORMATTED));
  });

  it("formats the selection from the toolbar and reports it with aria-pressed", () => {
    const { button, select, last } = renderRich(plainBlocks("make this bold"));
    select(10, 14);
    expect(button("Bold")).toHaveAttribute("aria-pressed", "false");
    fireEvent.mouseDown(button("Bold"));
    expect(last()).toEqual([
      {
        type: "paragraph",
        parents: [],
        spans: [
          { text: "make this ", marks: {} },
          { text: "bold", marks: { bold: true } },
        ],
      },
    ]);
    expect(button("Bold")).toHaveAttribute("aria-pressed", "true");

    // Keyboard activation (Enter or Space on a focused button) runs it too.
    fireEvent.click(button("Italic"));
    expect(last()?.[0].spans[1]).toEqual({ text: "bold", marks: { bold: true, italic: true } });
  });

  it("applies formats with the standard shortcuts", () => {
    const { element, select, last } = renderRich(plainBlocks("abc"));
    select(0, 3);
    fireEvent.keyDown(element, { key: "e", ctrlKey: true });
    expect(last()?.[0].spans).toEqual([{ text: "abc", marks: { code: true } }]);
    fireEvent.keyDown(element, { key: "2", code: "Digit2", ctrlKey: true, altKey: true });
    expect(last()?.[0]).toMatchObject({ type: "heading", level: 2 });
  });

  it("sets the block style, and makes and nests lists", () => {
    const { button, select, last } = renderRich(plainBlocks("Title\nfirst\nsecond"));
    select(0);
    fireEvent.mouseDown(button("Heading 1"));
    expect(last()?.[0]).toMatchObject({ type: "heading", level: 1 });
    expect(button("Heading 1")).toHaveAttribute("aria-pressed", "true");

    select(6, 18);
    fireEvent.mouseDown(button("Bulleted list"));
    expect(last()?.slice(1).map((b) => b.type)).toEqual(["unordered-list-item", "unordered-list-item"]);
    expect(button("Outdent")).not.toBeDisabled();

    // Indent the second item under the first, then number it.
    select(12);
    expect(button("Indent")).not.toBeDisabled();
    fireEvent.mouseDown(button("Indent"));
    expect(last()?.[2]).toMatchObject({ type: "unordered-list-item", parents: ["unordered-list-item"] });
    fireEvent.mouseDown(button("Numbered list"));
    expect(last()?.[2]).toMatchObject({ type: "ordered-list-item", parents: ["unordered-list-item"] });
    expect(plainText(last()!)).toBe("Title\nfirst\nsecond");

    // A quote cannot wrap the first line of a list item; a heading it can.
    expect(button("Quote")).toBeDisabled();
    select(0);
    fireEvent.mouseDown(button("Quote"));
    expect(last()?.[0]).toMatchObject({ type: "heading", parents: ["blockquote"] });
    expect(plainText(last()!)).toBe("Title\nfirst\nsecond");
  });

  it("keeps one tab stop and moves between enabled buttons with the arrow keys", () => {
    const { toolbar, button } = renderRich(plainBlocks("text"));
    const focusable = within(toolbar)
      .getAllByRole("button")
      .filter((b) => b.tabIndex === 0);
    expect(focusable).toHaveLength(1);
    // Not in a list: Indent and Outdent are disabled and skipped.
    expect(button("Indent")).toBeDisabled();
    act(() => focusable[0].focus());
    fireEvent.keyDown(toolbar, { key: "End" });
    expect(button("Insert table")).toHaveFocus();
    fireEvent.keyDown(toolbar, { key: "ArrowRight" });
    expect(button("Paragraph")).toHaveFocus();
    fireEvent.keyDown(toolbar, { key: "ArrowLeft" });
    expect(button("Insert table")).toHaveFocus();
    expect(button("Bold")).toHaveAttribute("data-tooltip", "Bold");
    expect(button("Bold")).toHaveAttribute("data-tooltip-keys", "Ctrl+B");
    expect(button("Bold")).toHaveAttribute("aria-keyshortcuts", "Control+B");
  });

  it("applies a peer's formatting change in place: caret kept, nothing echoed, out of Undo", () => {
    const start = plainBlocks("Hello world");
    const { editor, rerender, onChange, select, last } = renderRich(start);
    select(8);
    const caret = editor.state.selection.from;

    const peer: BodyBlock[] = [
      {
        type: "paragraph",
        parents: [],
        spans: [
          { text: "Hello ", marks: {} },
          { text: "world", marks: { bold: true } },
        ],
      },
    ];
    rerender(peer);
    expect(editor.state.selection.from).toBe(caret);
    expect(onChange).not.toHaveBeenCalled();
    expect(editor.can().undo()).toBe(false);

    act(() => {
      editor.view.dispatch(editor.state.tr.insertText("!"));
    });
    expect(plainText(last()!)).toBe("Hello wo!rld");
    expect(last()?.[0].spans[1].marks).toEqual({ bold: true });
  });

  it("applies a peer's structure change without rebuilding unchanged blocks", () => {
    const { editor, rerender, select } = renderRich(FORMATTED);
    select(1); // inside "Plan"
    const caret = editor.state.selection.from;
    const next = FORMATTED.map((block, i) =>
      i === 2 ? { ...block, type: "ordered-list-item" as const } : block
    );
    rerender(next);
    expect(editor.state.selection.from).toBe(caret);
    expect(editor.state.doc.child(2).type.name).toBe("orderedList");
    // The same value again changes nothing.
    const before = editor.state.doc;
    rerender(next.map((b) => ({ ...b })));
    expect(editor.state.doc).toBe(before);
  });

  it("sends blocks that weft-core stores unchanged", () => {
    const { editor, last } = renderRich(FORMATTED);
    act(() => {
      editor.view.dispatch(editor.state.tr.insertText("!", plainOffsetToPos(editor.state.doc, 4)));
    });
    const sent = last()!;
    expect(plainText(sent)).toBe(plainText(FORMATTED).replace("Plan", "Plan!"));
    expect(blocksEqual(sent.slice(1), FORMATTED.slice(1))).toBe(true);
  });

  it("inserts a table and updates row and column controls when inside one", () => {
    const { button, last, select } = renderRich(plainBlocks("text"));
    select(0);
    fireEvent.mouseDown(button("Insert table"));
    const blocks = last();
    expect(blocks).toBeTruthy();
    expect(blocks!.some((b) => b.parents.includes("table"))).toBe(true);
    expect(blocks!.some((b) => b.parents.includes("table-header") && b.row_start && b.cell_start)).toBe(true);
    expect(blocks!.some((b) => b.parents.includes("table-cell") && b.row_start && b.cell_start)).toBe(true);
    expect(button("Add row below")).toBeInTheDocument();
    expect(button("Delete row")).toBeInTheDocument();
    expect(button("Add column after")).toBeInTheDocument();
    expect(button("Delete column")).toBeInTheDocument();
    expect(button("Delete table")).toBeInTheDocument();
  });
});
