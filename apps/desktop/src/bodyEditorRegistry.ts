import type { Editor } from "@tiptap/core";

/**
 * The open section body editor, found from its DOM element. Find (to seed the
 * query from a selection and to select a match on close) and the right-click
 * Edit menu work on plain fields through the DOM; for the body they need the
 * editor's own commands instead.
 */
const editors = new WeakMap<Element, Editor>();

export function registerBodyEditor(editor: Editor): () => void {
  const dom = editor.view.dom;
  editors.set(dom, editor);
  return () => {
    if (editors.get(dom) === editor) editors.delete(dom);
  };
}

/** The body editor that contains `element`, if any. */
export function bodyEditorFor(element: Element | null | undefined): Editor | null {
  const dom = element?.closest(".ProseMirror");
  if (!dom) return null;
  const editor = editors.get(dom);
  return editor && !editor.isDestroyed ? editor : null;
}
