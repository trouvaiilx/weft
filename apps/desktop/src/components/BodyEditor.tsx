import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Extension } from "@tiptap/core";
import { EditorContent, useEditor } from "@tiptap/react";
import { Placeholder } from "@tiptap/extensions";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";
import { bodyExtensions } from "../bodySchema";
import { registerBodyEditor } from "../bodyEditorRegistry";
import { findOccurrences } from "../find";
import { openLink } from "../links";
import { docToPlain, leafText, minimalReplace, plainOffsetToPos, plainSlice } from "../plainBody";
import { blocksToJSON, docToBlocks } from "../richText";
import type { BodyBlock } from "../types/ipc";
import { FormatToolbar } from "./FormatToolbar";
import { LinkEditor } from "./LinkEditor";

/**
 * The section body editor (Stage 6e, ADR-0010): TipTap on ProseMirror with
 * headings, lists, quotes, inline formats and links, above a formatting
 * toolbar.
 *
 * The body is a list of blocks (`richText.ts`; a plain body reads as one
 * paragraph per line). Local edits go out through `onChange` as the whole
 * block list. A new `value` from outside (a peer's merged edit, a refresh)
 * is applied as one minimal replace step kept out of the undo history, so
 * the caret stays where it was and Undo only undoes the user's own typing.
 */

/** Marks a transaction that applies `value` from outside, so it is not echoed back. */
const EXTERNAL = "weftExternalBody";

interface FindState {
  query: string;
  current: number | null;
  decorations: DecorationSet;
}

const findKey = new PluginKey<FindState>("weftFind");

function findDecorations(doc: PMNode, query: string, current: number | null): DecorationSet {
  if (!query) return DecorationSet.empty;
  const ranges = findOccurrences(docToPlain(doc), query);
  return DecorationSet.create(
    doc,
    ranges.map(([start, end], index) =>
      Decoration.inline(plainOffsetToPos(doc, start), plainOffsetToPos(doc, end), {
        class: "find-hit find-hit--inline",
        ...(index === current ? { "data-current": "true" } : {}),
      })
    )
  );
}

/** Find matches as decorations: they tint the text without changing the document. */
const FindHighlightsExtension = Extension.create({
  name: "weftFindHighlights",
  addProseMirrorPlugins() {
    return [
      new Plugin<FindState>({
        key: findKey,
        state: {
          init: () => ({ query: "", current: null, decorations: DecorationSet.empty }),
          apply(tr, previous, _oldState, newState: EditorState) {
            const next = tr.getMeta(findKey) as { query: string; current: number | null } | undefined;
            if (next) {
              return { ...next, decorations: findDecorations(newState.doc, next.query, next.current) };
            }
            if (!tr.docChanged) return previous;
            return {
              ...previous,
              decorations: findDecorations(newState.doc, previous.query, previous.current),
            };
          },
        },
        props: {
          decorations: (state) => findKey.getState(state)?.decorations ?? DecorationSet.empty,
        },
      }),
    ];
  },
});

/** `Mod+K` opens the link editor; the handler is set by the component. */
const LinkShortcut = Extension.create<{ open: { current: () => void } }>({
  name: "weftLinkShortcut",
  addOptions() {
    return { open: { current: () => {} } };
  },
  addKeyboardShortcuts() {
    return {
      "Mod-k": () => {
        this.options.open.current();
        return true;
      },
    };
  },
});

export interface BodyEditorProps {
  /** The body as blocks, as the app holds it (the draft while an edit is saving). */
  value: BodyBlock[];
  /** Called with the whole body, as blocks, after each local edit. */
  onChange: (blocks: BodyBlock[]) => void;
  placeholder: string;
  /** Find-in-document matches to tint, with the current one (an index into the matches), or null. */
  find: { query: string; current: number | null } | null;
}

export function BodyEditor({ value, onChange, placeholder, find }: BodyEditorProps) {
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const [linkEditorOpen, setLinkEditorOpen] = useState(false);
  const openLinkEditorRef = useRef<() => void>(() => {});
  openLinkEditorRef.current = () => setLinkEditorOpen(true);

  const editor = useEditor({
    injectCSS: false,
    extensions: [
      ...bodyExtensions(),
      Placeholder.configure({ placeholder }),
      FindHighlightsExtension,
      LinkShortcut.configure({ open: openLinkEditorRef }),
    ],
    content: blocksToJSON(value),
    editorProps: {
      attributes: {
        id: "node-body-editor",
        class: "editor-body-prose",
        role: "textbox",
        "aria-multiline": "true",
        "aria-label": "Node content",
        spellcheck: "true",
      },
      // Formatted text pasted from a section keeps what this schema can hold; plain text
      // arrives one paragraph per line, blank lines kept.
      clipboardTextParser: (text, $context) => plainSlice($context.doc.type.schema, text),
      clipboardTextSerializer: (slice) =>
        slice.content.textBetween(0, slice.content.size, "\n", leafText),
      handleDOMEvents: {
        // A link never navigates the app window. A plain click places the caret;
        // Ctrl+click (Cmd+click on macOS) opens it in the system browser.
        click(_view, event) {
          const anchor = (event.target as HTMLElement | null)?.closest?.("a[href]");
          if (!anchor) return false;
          event.preventDefault();
          if (event.ctrlKey || event.metaKey) {
            void openLink(anchor.getAttribute("href") ?? "");
            return true;
          }
          return false;
        },
        auxclick(_view, event) {
          if ((event.target as HTMLElement | null)?.closest?.("a[href]")) event.preventDefault();
          return false;
        },
      },
    },
    onUpdate({ editor: current, transaction }) {
      if (transaction.getMeta(EXTERNAL)) return;
      onChangeRef.current(docToBlocks(current.state.doc));
    },
  });

  // Find and the Edit menu reach the editor through its DOM element.
  useEffect(() => {
    let unregister: (() => void) | null = null;
    const register = () => {
      unregister?.();
      unregister = registerBodyEditor(editor);
    };
    try {
      if (editor.view.dom) register();
    } catch {
      // Not mounted yet: "mount" registers it.
    }
    editor.on("mount", register);
    return () => {
      editor.off("mount", register);
      unregister?.();
    };
  }, [editor]);

  // A body that changed outside the editor replaces only the part that differs.
  useEffect(() => {
    if (editor.isDestroyed) return;
    const next = editor.schema.nodeFromJSON(blocksToJSON(value));
    if (next.eq(editor.state.doc)) return;
    const tr = minimalReplace(editor.state, next);
    if (!tr) return;
    editor.view.dispatch(tr.setMeta("addToHistory", false).setMeta(EXTERNAL, true));
  }, [editor, value]);

  const closeLinkEditor = useCallback(() => setLinkEditorOpen(false), []);

  const query = find?.query ?? "";
  const current = find?.current ?? null;
  useLayoutEffect(() => {
    if (editor.isDestroyed) return;
    editor.view.dispatch(
      editor.state.tr.setMeta(findKey, { query, current }).setMeta("addToHistory", false)
    );
    if (current === null) return;
    try {
      editor.view.dom
        .querySelector<HTMLElement>(".find-hit[data-current]")
        ?.scrollIntoView?.({ block: "center", inline: "nearest" });
    } catch {
      // Not mounted yet.
    }
  }, [editor, query, current]);

  return (
    <>
      <div className="format-toolbar-wrap">
        <FormatToolbar
          editor={editor}
          linkEditorOpen={linkEditorOpen}
          onEditLink={() => setLinkEditorOpen(true)}
        />
        {linkEditorOpen && <LinkEditor editor={editor} onClose={closeLinkEditor} />}
      </div>
      <EditorContent editor={editor} className="editor-body-content" />
    </>
  );
}
