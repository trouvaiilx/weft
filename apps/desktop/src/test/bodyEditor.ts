import type { Editor } from "@tiptap/core";
import { act } from "@testing-library/react";
import { bodyEditorFor } from "../bodyEditorRegistry";
import { docToPlain, minimalReplace, plainToDoc } from "../plainBody";

/** The TipTap editor behind the section body element. */
export function bodyEditorOf(element: Element): Editor {
  const editor = bodyEditorFor(element);
  if (!editor) throw new Error("No body editor is mounted on this element");
  return editor;
}

/** The body text the editor shows, as the plain body string. */
export function bodyText(element: Element): string {
  return docToPlain(bodyEditorOf(element).state.doc);
}

/** A local edit, as if typed: the body becomes `text` in one transaction. */
export function setBodyText(element: Element, text: string): void {
  const editor = bodyEditorOf(element);
  act(() => {
    const tr = minimalReplace(editor.state, plainToDoc(editor.schema, text));
    if (tr) editor.view.dispatch(tr);
  });
}

/** Focus the body and select `[start, end)` of its plain text (single-paragraph bodies). */
export function selectBodyText(element: Element, start: number, end: number): void {
  const editor = bodyEditorOf(element);
  act(() => {
    editor.commands.setTextSelection({ from: start + 1, to: end + 1 });
    // TipTap's focus command waits for the next frame; focus the view now.
    editor.view.focus();
  });
}
