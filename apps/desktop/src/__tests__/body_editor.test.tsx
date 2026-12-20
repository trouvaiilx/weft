import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Slice } from "@tiptap/pm/model";
import { BodyEditor, type BodyEditorProps } from "../components/BodyEditor";
import type { MenuEntry, MenuItemEntry } from "../components/ContextMenu";
import { buildBodyEditMenu } from "../components/textEditMenu";
import { docToPlain, plainOffsetToPos, plainToDoc } from "../plainBody";
import { bodyEditorOf, bodyText } from "../test/bodyEditor";

/** TEST-054: the section body editor (Stage 6e Phase A, ADR-0010). */

function renderBody(props: Partial<BodyEditorProps> = {}) {
  const onChange = vi.fn();
  const all: BodyEditorProps = {
    value: "",
    onChange,
    placeholder: "Write this section",
    find: null,
    ...props,
  };
  const utils = render(<BodyEditor {...all} />);
  const element = screen.getByRole("textbox", { name: "Node content" });
  const editor = bodyEditorOf(element);
  const rerender = (next: Partial<BodyEditorProps>) =>
    utils.rerender(<BodyEditor {...all} {...next} />);
  return { element, editor, onChange, rerender };
}

function menuItem(entries: MenuEntry[], id: string): MenuItemEntry {
  const entry = entries.find((candidate) => candidate.id === id);
  if (!entry || entry.kind === "separator" || entry.kind === "label") {
    throw new Error(`No menu item ${id}`);
  }
  return entry;
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("BodyEditor", () => {
  it("is a labelled multi-line text box with one paragraph per line", () => {
    const { element } = renderBody({ value: "First\n\nThird\n" });
    expect(element).toHaveAttribute("id", "node-body-editor");
    expect(element).toHaveAttribute("aria-multiline", "true");
    expect(element).toHaveAttribute("contenteditable", "true");
    expect(element.querySelectorAll("p")).toHaveLength(4);
    expect(bodyText(element)).toBe("First\n\nThird\n");
  });

  it("keeps every plain body through the round trip, with Windows line endings read as \\n", () => {
    const { editor } = renderBody();
    for (const body of ["", "\n", "a", "a\n", "\n\nb", "  x \n y  ", "tab\there", "emoji 🙂\nnext"]) {
      expect(docToPlain(plainToDoc(editor.schema, body))).toBe(body);
    }
    expect(docToPlain(plainToDoc(editor.schema, "a\r\nb\rc"))).toBe("a\nb\nc");
  });

  it("maps plain offsets to editor positions across lines", () => {
    const { editor } = renderBody();
    const doc = plainToDoc(editor.schema, "ab\n\ncd");
    // "ab" starts inside the first paragraph; the empty line and "cd" follow.
    expect(plainOffsetToPos(doc, 0)).toBe(1);
    expect(plainOffsetToPos(doc, 2)).toBe(3);
    expect(plainOffsetToPos(doc, 3)).toBe(5);
    expect(plainOffsetToPos(doc, 4)).toBe(7);
    expect(plainOffsetToPos(doc, 6)).toBe(9);
  });

  it("sends the whole plain body after a local edit", () => {
    const { editor, onChange } = renderBody({ value: "First\nSecond" });
    act(() => {
      editor.view.dispatch(editor.state.tr.insertText("!", 6));
    });
    expect(onChange).toHaveBeenLastCalledWith("First!\nSecond");
  });

  it("applies a change from outside as one step that keeps the caret and stays out of Undo", () => {
    const { editor, onChange, rerender } = renderBody({ value: "Hello world" });
    act(() => {
      editor.commands.setTextSelection(6); // after "Hello"
    });

    rerender({ value: "Hey, Hello world" });
    expect(docToPlain(editor.state.doc)).toBe("Hey, Hello world");
    expect(editor.state.selection.from).toBe(11);
    expect(onChange).not.toHaveBeenCalled();

    act(() => {
      editor.view.dispatch(editor.state.tr.insertText("!"));
    });
    expect(onChange).toHaveBeenLastCalledWith("Hey, Hello! world");

    // Undo takes back the user's "!" only; the peer's "Hey, " stays.
    act(() => {
      editor.commands.undo();
    });
    expect(docToPlain(editor.state.doc)).toBe("Hey, Hello world");
    expect(onChange).toHaveBeenLastCalledWith("Hey, Hello world");
    expect(editor.can().undo()).toBe(false);
  });

  it("keeps the caret in its line when another line changes", () => {
    const { editor, rerender } = renderBody({ value: "alpha\nbeta\ngamma" });
    const caret = plainOffsetToPos(editor.state.doc, 8); // inside "beta"
    act(() => {
      editor.commands.setTextSelection(caret);
    });
    rerender({ value: "alpha\nbeta\ngamma delta" });
    expect(editor.state.selection.from).toBe(caret);
    rerender({ value: "ALPHA!\nbeta\ngamma delta" });
    expect(editor.state.selection.from).toBe(caret + 1);
  });

  it("tints find matches as decorations, marks the current one, and clears them when find closes", () => {
    const { element, editor, rerender } = renderBody({ value: "one two\none" });
    rerender({ find: { query: "ONE", current: 1 } });
    const hits = element.querySelectorAll(".find-hit");
    expect(hits).toHaveLength(2);
    expect(hits[0]).not.toHaveAttribute("data-current");
    expect(hits[1]).toHaveAttribute("data-current", "true");
    expect(hits[1]).toHaveTextContent("one");

    // Decorations follow local edits.
    act(() => {
      editor.view.dispatch(editor.state.tr.insertText(" one", 8));
    });
    expect(element.querySelectorAll(".find-hit")).toHaveLength(3);

    rerender({ find: null });
    expect(element.querySelector(".find-hit")).toBeNull();
  });

  it("pastes plain text one paragraph per line, keeping blank lines", () => {
    const { editor, onChange } = renderBody({ value: "ab" });
    act(() => {
      editor.commands.setTextSelection(3);
    });
    const event = {
      clipboardData: { getData: (type: string) => (type === "text/plain" ? "x\n\ny" : "") },
    } as unknown as ClipboardEvent;
    act(() => {
      editor.view.someProp("handlePaste", (handle) => handle(editor.view, event, Slice.empty));
    });
    expect(onChange).toHaveBeenLastCalledWith("abx\n\ny");
  });

  it("copies lines as plain text with one line break between them", () => {
    const { editor } = renderBody({ value: "a\nb" });
    const slice = editor.state.doc.slice(1, editor.state.doc.content.size - 1);
    const text = editor.view.someProp("clipboardTextSerializer", (serialize) =>
      serialize(slice, editor.view)
    );
    expect(text).toBe("a\nb");
  });

  it("runs the Edit menu through the editor: Undo, Paste and Select all", async () => {
    const readText = vi.fn().mockResolvedValue("p\nq");
    Object.defineProperty(navigator, "clipboard", {
      value: { readText, writeText: vi.fn().mockResolvedValue(undefined) },
      configurable: true,
    });
    const { element, editor, onChange } = renderBody({ value: "start" });

    expect(menuItem(buildBodyEditMenu(editor), "undo").disabled).toBe(true);
    expect(menuItem(buildBodyEditMenu(editor), "cut").disabled).toBe(true);

    act(() => {
      editor.view.dispatch(editor.state.tr.insertText("!", 6));
    });
    const undo = menuItem(buildBodyEditMenu(editor), "undo");
    expect(undo.disabled).toBe(false);
    act(() => {
      void undo.onSelect();
    });
    expect(bodyText(element)).toBe("start");

    act(() => {
      editor.commands.setTextSelection(6);
    });
    await act(async () => {
      await menuItem(buildBodyEditMenu(editor), "paste").onSelect();
    });
    expect(readText).toHaveBeenCalled();
    expect(onChange).toHaveBeenLastCalledWith("startp\nq");

    act(() => {
      void menuItem(buildBodyEditMenu(editor), "select-all").onSelect();
    });
    expect(editor.state.selection.empty).toBe(false);
    expect(menuItem(buildBodyEditMenu(editor), "copy").disabled).toBe(false);
  });
});
