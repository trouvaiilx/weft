import "@testing-library/jest-dom/vitest";
import { Editor } from "@tiptap/core";
import { EditorState } from "@tiptap/pm/state";
import { CellSelection } from "@tiptap/pm/tables";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { bodyExtensions } from "../bodySchema";
import { BodyEditor } from "../components/BodyEditor";
import { ContextMenuProvider } from "../components/ContextMenu";
import { buildBodyEditMenu } from "../components/textEditMenu";
import { docToPlain, minimalReplace, plainOffsetToPos, posToPlainOffset } from "../plainBody";
import { blocksToJSON, docToBlocks, normalizeBlocks, plainBlocks, plainText } from "../richText";
import { describeFormatChange } from "../sectionChanges";
import { insertTable } from "../tables";
import { bodyEditorOf } from "../test/bodyEditor";
import type { BodyBlock, BlockFormat, ParentKind } from "../types/ipc";

/** TEST-058: tables in the section body editor (FR-035, UC-040, ADR-0010 §2). */

const editors: Editor[] = [];

function open(content: BodyBlock[] | string): Editor {
  const editor = new Editor({
    element: document.createElement("div"),
    extensions: bodyExtensions(),
    content: typeof content === "string" ? content : blocksToJSON(content),
  });
  editors.push(editor);
  return editor;
}

afterEach(() => {
  cleanup();
  editors.splice(0).forEach((editor) => editor.destroy());
  vi.restoreAllMocks();
});

const text = (value: string): BodyBlock["spans"] => (value ? [{ text: value, marks: {} }] : []);

/** A table with one paragraph in each cell; the first row holds header cells. */
function table(...rows: string[][]): BodyBlock[] {
  return rows.flatMap((row, y) =>
    row.map((cell, x) => ({
      type: "paragraph" as const,
      parents: [y === 0 ? ("table-header" as const) : ("table-cell" as const)],
      starts: x > 0 ? ("cell" as const) : y > 0 ? ("row" as const) : ("table" as const),
      spans: text(cell),
    }))
  );
}

const para = (value: string): BodyBlock => ({ type: "paragraph", parents: [], spans: text(value) });

/** What the editor shows: each table as its rows of cell texts, every other block as its text. */
function shown(editor: Editor): (string | string[][])[] {
  editor.state.doc.check();
  const out: (string | string[][])[] = [];
  editor.state.doc.forEach((node) => {
    if (node.type.name !== "table") return out.push(node.textContent);
    const rows: string[][] = [];
    node.forEach((row) => {
      const cells: string[] = [];
      row.forEach((cell) => cells.push(cell.textContent));
      rows.push(cells);
    });
    return out.push(rows);
  });
  return out;
}

const body = (editor: Editor) => docToBlocks(editor.state.doc);
const caretAt = (editor: Editor, value: string) =>
  editor.commands.setTextSelection(plainOffsetToPos(editor.state.doc, docToPlain(editor.state.doc).indexOf(value)));

describe("tables between the stored blocks and the editor", () => {
  it("keeps two tables in a row apart", () => {
    const blocks = [...table(["a", "b"]), ...table(["c"])];
    const editor = open(blocks);
    expect(shown(editor)).toEqual([[["a", "b"]], [["c"]]]);
    expect(body(editor)).toEqual(blocks);
  });

  it("opens whatever is stored, without writing", () => {
    const cells: ParentKind[] = ["table-cell"];
    for (const blocks of [
      [{ ...para("x"), parents: cells }],
      [{ ...para("x"), parents: cells, starts: "cell" as const }],
      [para("a"), { ...para("x"), parents: cells, starts: "row" as const }, para("b")],
      [{ ...para("x"), parents: [...cells, "unordered-list-item" as const, "blockquote" as const] }],
    ]) {
      const update = vi.fn();
      const editor = open(blocks);
      editor.on("update", update);
      editor.commands.setTextSelection(1);
      expect(shown(editor).flat(2).join("")).toBe(plainText(blocks).replace(/\n/g, ""));
      expect(update).not.toHaveBeenCalled();
    }
  });

  it("evens out rows of different lengths, and writes only the cells someone uses", () => {
    // As after one person added a row while another added a column.
    const blocks = [...table(["Name", "Role", "Since"], ["Ada", "Lead", "2024"], ["Bo"]), para("after")];
    const editor = open(blocks);
    expect(shown(editor)).toEqual([[["Name", "Role", "Since"], ["Ada", "Lead", "2024"], ["Bo", "", ""]], "after"]);
    expect(body(editor)).toEqual(blocks);
    expect(docToPlain(editor.state.doc)).toBe(plainText(blocks));
    for (let offset = 0; offset <= plainText(blocks).length; offset += 1) {
      expect(posToPlainOffset(editor.state.doc, plainOffsetToPos(editor.state.doc, offset))).toBe(offset);
    }

    // Typing elsewhere leaves the empty cells out.
    caretAt(editor, "after");
    editor.commands.insertContent("X");
    expect(body(editor).slice(0, 7)).toEqual(blocks.slice(0, 7));

    // Typing in the last one takes the one before it along, which holds its place.
    caretAt(editor, "Bo");
    editor.commands.goToNextCell();
    editor.commands.goToNextCell();
    editor.commands.insertContent("2025");
    const written = [...table(["Name", "Role", "Since"], ["Ada", "Lead", "2024"], ["Bo", "", "2025"]), para("Xafter")];
    expect(body(editor)).toEqual(written);
    editor.commands.undo();
    expect(shown(editor)[0]).toEqual([["Name", "Role", "Since"], ["Ada", "Lead", "2024"], ["Bo", "", ""]]);
  });

  it("shows a table with absurdly uneven rows as its text", () => {
    const row = Array.from({ length: 2000 }, (_, i) => `c${i}`);
    const blocks = table(row, ...Array.from({ length: 2000 }, () => ["x"]));
    const json = blocksToJSON(blocks);
    expect(json.content).toHaveLength(4000);
    expect(json.content![0]).toEqual({ type: "paragraph", content: [{ type: "text", text: "c0" }] });
  });

  it("applies any outside edit exactly", () => {
    let seed = 11;
    const pick = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
    const random = () =>
      normalizeBlocks(
        Array.from({ length: 1 + pick(4) }, () => {
          if (pick(2)) return [para("ab".slice(pick(3)))];
          const rows = Array.from({ length: 1 + pick(3) }, () =>
            Array.from({ length: 1 + pick(3) }, () => "xy".slice(pick(3)))
          );
          const more = { ...para("m"), parents: ["table-cell" as const, ...(pick(2) ? ["blockquote" as const] : [])] };
          return pick(3) ? table(...rows) : [...table(...rows), more];
        }).flat()
      );
    // One editor for its schema and plugins: opening one for each round takes seconds.
    const { schema, state } = open([para("")]);
    const read = () => schema.nodeFromJSON(blocksToJSON(random()));
    for (let round = 0; round < 300; round += 1) {
      const before = EditorState.create({ doc: read(), plugins: state.plugins });
      const next = read();
      const tr = minimalReplace(before, next);
      const after = tr ? before.apply(tr).doc : before.doc;
      expect(after.toJSON()).toEqual(next.toJSON());
    }
  });
});

describe("writing in tables", () => {
  it("adds a table after the block with the caret, and a line after one at the end", () => {
    const empty = open([para("")]);
    insertTable(empty);
    const blank = [["", "", ""], ["", "", ""], ["", "", ""]];
    expect(shown(empty)).toEqual([blank, ""]);
    empty.commands.insertContent("first");
    expect(shown(empty)[0]).toEqual([["first", "", ""], blank[1], blank[2]]);
    expect(body(empty)[0].parents).toEqual(["table-header"]);

    // Text is never split, and a table does not go into a list.
    const list = open([
      { ...para("one"), type: "unordered-list-item" },
      { ...para("two"), type: "unordered-list-item" },
      para("after"),
    ]);
    caretAt(list, "ne");
    insertTable(list);
    expect(shown(list)).toEqual(["onetwo", blank, "after"]);

    // Nor into another table.
    const before = shown(list);
    insertTable(list);
    expect(shown(list)).toEqual(before);
  });

  it("goes through the cells with Tab, which still indents a list item", () => {
    const item = (value: string): BodyBlock => ({
      type: "unordered-list-item",
      parents: ["table-cell"],
      spans: text(value),
    });
    const editor = open([...table(["a", "b"], ["c"]), { ...item("one"), starts: "cell" }, item("two")]);
    const press = (key: "Tab" | "Shift-Tab") =>
      fireEvent.keyDown(editor.view.dom, { key: "Tab", shiftKey: key === "Shift-Tab" });
    caretAt(editor, "a");
    press("Tab");
    expect(editor.state.selection.$from.parent.textContent).toBe("b");
    press("Shift-Tab");
    expect(editor.state.selection.$from.parent.textContent).toBe("a");
    caretAt(editor, "two");
    press("Tab");
    expect(body(editor).at(-1)).toEqual({
      type: "unordered-list-item",
      parents: ["table-cell", "unordered-list-item"],
      spans: text("two"),
    });
    press("Shift-Tab");
    expect(body(editor).at(-1)).toEqual(item("two"));
  });

  it("keeps pasted cells in their columns when some were merged, and a table in a cell as its text", () => {
    const paste = (html: string) => {
      const editor = open([para("")]);
      editor.view.pasteHTML(html, new Event("paste") as ClipboardEvent);
      return shown(editor).filter((part) => part !== "");
    };
    expect(
      paste(
        "<table><tr><th colspan=2>AB</th><th>C</th></tr><tr><td rowspan=2>1</td><td>2</td><td>3</td></tr><tr><td>4</td><td>5</td></tr></table>"
      )
    ).toEqual([[["AB", "", "C"], ["1", "2", "3"], ["", "4", "5"]]]);
    const nested = paste("<table><tr><td>a<table><tr><td>in</td></tr></table></td><td>b</td></tr></table>");
    expect(nested.flat(2).join("")).toBe("ainb");
    const quoted = paste("<blockquote><p>q</p><table><tr><td>a</td></tr></table></blockquote>");
    expect(quoted.flat(2).join("")).toBe("qa");
    // Nothing the body cannot store stays on the cells.
    const editor = open("<table><tr><td align=right colwidth=200>a</td></tr></table>");
    expect(editor.state.doc.child(0).child(0).child(0).attrs).toEqual({
      colspan: 1,
      rowspan: 1,
      colwidth: null,
      filler: false,
    });
  });

  it("copies the selected cells from the edit menu, not what lies between them", async () => {
    const editor = open(table(["a", "b"], ["c", "d"]));
    const cellAt = (value: string) => {
      const $pos = editor.state.doc.resolve(plainOffsetToPos(editor.state.doc, "a\nb\nc\nd".indexOf(value)));
      return $pos.before($pos.depth - 1);
    };
    editor.view.dispatch(
      editor.state.tr.setSelection(CellSelection.create(editor.state.doc, cellAt("a"), cellAt("c")))
    );
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const menu = buildBodyEditMenu(editor);
    const copy = menu.find((entry) => entry.id === "copy");
    await (copy as { onSelect: () => Promise<void> }).onSelect();
    expect(writeText).toHaveBeenCalledWith("a\nc");
    expect(editor.state.selection).toBeInstanceOf(CellSelection);
    expect(menu.some((entry) => entry.id === "row-below")).toBe(true);
    expect(buildBodyEditMenu(open([para("x")])).some((entry) => entry.id === "row-below")).toBe(false);
  });
});

describe("the table button", () => {
  function renderBody(value: BodyBlock[]) {
    const onChange = vi.fn<(blocks: BodyBlock[]) => void>();
    render(
      <ContextMenuProvider>
        <BodyEditor value={value} onChange={onChange} placeholder="Write this section" find={null} />
      </ContextMenuProvider>
    );
    const editor = bodyEditorOf(screen.getByRole("textbox", { name: "Node content" }));
    const toolbar = screen.getByRole("toolbar", { name: "Formatting" });
    const button = (name: string) => within(toolbar).queryByRole("button", { name });
    const choose = async (name: string | RegExp) => {
      const calls = onChange.mock.calls.length;
      fireEvent.click(button("Table")!, { detail: 1 });
      const menu = await screen.findByRole("menu", { name: "Table" });
      fireEvent.click(within(menu).getByRole(/header/i.test(String(name)) ? "menuitemcheckbox" : "menuitem", { name }));
      await waitFor(() => expect(onChange.mock.calls.length).toBeGreaterThan(calls));
    };
    return { editor, button, choose, onChange, count: () => within(toolbar).getAllByRole("button").length };
  }

  it("inserts a table, then opens what can be done to it, without moving the other buttons", async () => {
    const { editor, button, choose, count } = renderBody(plainBlocks("text"));
    act(() => void editor.view.focus());
    const buttons = count();
    fireEvent.mouseDown(button("Insert table")!);
    expect(count()).toBe(buttons);
    expect(button("Insert table")).toBeNull();
    expect(button("Table")).toHaveAttribute("aria-haspopup", "menu");

    act(() => void editor.commands.insertContent("Name"));
    const size = () => {
      const rows = shown(editor)[1] as string[][];
      return [rows.length, rows[0].length];
    };
    expect(size()).toEqual([3, 3]);
    await choose("Insert row below");
    await choose("Insert column left");
    expect(size()).toEqual([4, 4]);
    expect((shown(editor)[1] as string[][])[0]).toEqual(["", "Name", "", ""]);
    await choose("Delete row");
    expect(size()).toEqual([3, 4]);
    await choose("Delete column");
    expect(size()).toEqual([3, 3]);
    await choose("Delete table");
    expect(shown(editor)).toEqual(["text", ""]);
    expect(button("Insert table")).toBeInTheDocument();
  });

  it("turns the header row on and off", async () => {
    const { editor, button, choose } = renderBody([...table(["a", "b"], ["c", "d"]), para("")]);
    act(() => void caretAt(editor, "c"));
    await choose("Header row");
    expect(body(editor).map((block) => block.parents[0])).toEqual([
      "table-cell",
      "table-cell",
      "table-cell",
      "table-cell",
      undefined,
    ]);
    fireEvent.click(button("Table")!, { detail: 1 });
    const item = await screen.findByRole("menuitemcheckbox", { name: "Header row" });
    expect(item).toHaveAttribute("aria-checked", "false");
  });

  it("changes the row the caret was in after something else had the focus", async () => {
    const { editor, choose } = renderBody([...table(["a"], ["b"], ["c"]), para("")]);
    act(() => void editor.view.focus());
    act(() => void caretAt(editor, "b"));
    act(() => {
      const field = document.body.appendChild(document.createElement("input"));
      field.focus();
      document.getSelection()?.removeAllRanges();
    });
    await choose("Delete row");
    expect((shown(editor)[0] as string[][]).flat()).toEqual(["a", "c"]);
    document.body.querySelector("input")?.remove();
  });

  it("leaves an empty line when the only table is deleted", async () => {
    const { editor, choose } = renderBody(table(["a"]));
    act(() => void editor.commands.setTextSelection(4));
    await choose("Delete table");
    expect(shown(editor)).toEqual([""]);
    expect(body(editor)).toEqual([para("")]);
  });
});

describe("tables in the review digest", () => {
  it("names what a cell was and became", () => {
    const words = (from: BlockFormat, to: BlockFormat) =>
      describeFormatChange({ text: "x", cut: false, added: {}, removed: {}, block: { from, to } });
    const cell: BlockFormat = { type: "paragraph", parents: ["table-cell"] };
    expect(words(cell, { type: "paragraph", parents: ["table-header"] })).toEqual({
      from: "Table cell",
      to: "Table header",
    });
    expect(words(cell, { type: "unordered-list-item", parents: ["table-cell"] })).toEqual({
      from: "Table cell",
      to: "Bulleted list in a table cell",
    });
    expect(words(cell, { type: "paragraph", parents: ["table-cell", "blockquote"] })).toEqual({
      from: "Table cell",
      to: "Quote in a table cell",
    });
  });
});
