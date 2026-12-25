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
import { IDLE_AFTER_MS, firstName, isIdle, peerHue } from "../live/identity";
import {
  docToPlain,
  leafText,
  minimalReplace,
  plainOffsetToPos,
  plainPositions,
  plainSlice,
  posToPlainOffset,
} from "../plainBody";
import { usePaneDomId } from "../panes/paneDom";
import { blocksToJSON, docToBlocks } from "../richText";
import type { BodyBlock, ChangedRange, PeerPresence } from "../types/ipc";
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
  const posOf = plainPositions(doc);
  return DecorationSet.create(
    doc,
    ranges.map(([start, end], index) =>
      Decoration.inline(posOf(start), posOf(end), {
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

const changesKey = new PluginKey<DecorationSet>("weftChanges");

function changeDecorations(doc: PMNode, ranges: ChangedRange[]): DecorationSet {
  if (ranges.length === 0) return DecorationSet.empty;
  const posOf = plainPositions(doc);
  return DecorationSet.create(
    doc,
    ranges.map(({ start, end, kind }) => {
      if (kind !== "removed") {
        return Decoration.inline(posOf(start), posOf(end), {
          class: `change-mark change-mark--${kind}`,
        });
      }
      const gap = document.createElement("span");
      gap.className = "change-gap";
      gap.dataset.tooltip = "Text removed here";
      return Decoration.widget(posOf(start), gap, {
        key: `gap:${start}`,
        side: -1,
        ignoreSelection: true,
      });
    })
  );
}

/** What changed since the last review, as decorations (`FR-048`). */
const ChangeMarksExtension = Extension.create({
  name: "weftChangeMarks",
  addProseMirrorPlugins() {
    return [
      new Plugin<DecorationSet>({
        key: changesKey,
        state: {
          init: () => DecorationSet.empty,
          apply(tr, previous) {
            const ranges = tr.getMeta(changesKey) as ChangedRange[] | undefined;
            if (ranges) return changeDecorations(tr.doc, ranges);
            return tr.docChanged ? previous.map(tr.mapping, tr.doc) : previous;
          },
        },
        props: {
          decorations: (state) => changesKey.getState(state) ?? DecorationSet.empty,
        },
      }),
    ];
  },
});

/** A collaborator's caret and selection, in plain-body offsets (Stage 6f, `FR-040`). */
interface CaretSpec {
  peerId: string;
  name: string;
  hue: number;
  anchor: number | null;
  head: number | null;
  typing: boolean;
  idle: boolean;
}

interface CaretsState {
  carets: CaretSpec[];
  decorations: DecorationSet;
}

const caretsKey = new PluginKey<CaretsState>("weftRemoteCarets");

function caretDecorations(
  doc: PMNode,
  carets: CaretSpec[],
  elementFor: (caret: CaretSpec) => HTMLElement
): DecorationSet {
  const decorations: Decoration[] = [];
  for (const caret of carets) {
    if (caret.head === null) continue;
    const head = plainOffsetToPos(doc, caret.head);
    if (caret.anchor !== null && caret.anchor !== caret.head) {
      const anchor = plainOffsetToPos(doc, caret.anchor);
      const from = Math.min(anchor, head);
      const to = Math.max(anchor, head);
      if (to > from) {
        decorations.push(
          Decoration.inline(from, to, {
            class: caret.idle ? "remote-selection is-idle" : "remote-selection",
            style: `--peer-hue: ${caret.hue}`,
          })
        );
      }
    }
    // The element is updated now, not when drawn: a widget whose key and place are
    // unchanged is not redrawn, so its idle and typing state must already be on it.
    const element = elementFor(caret);
    decorations.push(
      Decoration.widget(head, element, {
        key: `caret:${caret.peerId}`,
        side: 10,
        ignoreSelection: true,
      })
    );
  }
  return DecorationSet.create(doc, decorations);
}

/**
 * Collaborators' carets as decorations: they never touch the document or the
 * undo history, and they follow local typing until the next update arrives.
 * Each person's caret element is reused, so going idle is a CSS transition.
 */
const RemoteCaretsExtension = Extension.create<{
  elementFor: { current: (caret: CaretSpec) => HTMLElement };
}>({
  name: "weftRemoteCarets",
  addOptions() {
    return { elementFor: { current: () => document.createElement("span") } };
  },
  addProseMirrorPlugins() {
    const elementFor = this.options.elementFor;
    return [
      new Plugin<CaretsState>({
        key: caretsKey,
        state: {
          init: () => ({ carets: [], decorations: DecorationSet.empty }),
          apply(tr, previous, _oldState, newState: EditorState) {
            const carets = tr.getMeta(caretsKey) as CaretSpec[] | undefined;
            if (carets) {
              return {
                carets,
                decorations: caretDecorations(newState.doc, carets, elementFor.current),
              };
            }
            if (!tr.docChanged) return previous;
            return { ...previous, decorations: previous.decorations.map(tr.mapping, tr.doc) };
          },
        },
        props: {
          decorations: (state) => caretsKey.getState(state)?.decorations ?? DecorationSet.empty,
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
  /** Changes to mark in the text. A new `nonce` brings the first one into view if `scroll` is set. */
  changes?: {
    ranges: ChangedRange[];
    bodyLength: number;
    nonce: number;
    scroll: boolean;
  } | null;
  /** Collaborators with a caret in this body (Stage 6f). */
  remoteCarets?: PeerPresence[];
  /** The collaborator being followed: their caret is kept in view. */
  followPeerId?: string | null;
  /** The local caret or selection moved, in plain-body offsets. */
  onCaret?: (anchor: number, head: number) => void;
  /** The user typed (not a change applied from outside). */
  onTyped?: () => void;
  /** Focus left the body. */
  onLeave?: () => void;
}

const NO_CARETS: PeerPresence[] = [];

export function BodyEditor({
  value,
  onChange,
  placeholder,
  find,
  changes = null,
  remoteCarets = NO_CARETS,
  followPeerId = null,
  onCaret,
  onTyped,
  onLeave,
}: BodyEditorProps) {
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  /** The bodies this editor has handed out. */
  const ownRef = useRef(new WeakSet<BodyBlock[]>());
  const callbacksRef = useRef({ onCaret, onTyped, onLeave });
  callbacksRef.current = { onCaret, onTyped, onLeave };
  const caretElements = useRef(new Map<string, HTMLElement>());
  const elementForRef = useRef((caret: CaretSpec): HTMLElement => {
    let element = caretElements.current.get(caret.peerId);
    if (!element) {
      element = document.createElement("span");
      element.className = "remote-caret";
      element.setAttribute("aria-hidden", "true");
      element.dataset.peer = caret.peerId;
      const label = document.createElement("span");
      label.className = "remote-caret-label";
      element.append(label);
      caretElements.current.set(caret.peerId, element);
    }
    element.style.setProperty("--peer-hue", String(caret.hue));
    element.dataset.typing = caret.typing ? "true" : "false";
    element.classList.toggle("is-idle", caret.idle);
    const label = element.firstElementChild as HTMLElement;
    if (label.textContent !== caret.name) label.textContent = caret.name;
    return element;
  });
  const [linkEditorOpen, setLinkEditorOpen] = useState(false);
  const openLinkEditorRef = useRef<() => void>(() => {});
  openLinkEditorRef.current = () => setLinkEditorOpen(true);

  const editorId = usePaneDomId()("node-body-editor");
  const editor = useEditor({
    injectCSS: false,
    extensions: [
      ...bodyExtensions(),
      Placeholder.configure({ placeholder }),
      FindHighlightsExtension,
      ChangeMarksExtension,
      RemoteCaretsExtension.configure({ elementFor: elementForRef }),
      LinkShortcut.configure({ open: openLinkEditorRef }),
    ],
    content: blocksToJSON(value),
    editorProps: {
      attributes: {
        id: editorId,
        class: "editor-body-prose",
        role: "textbox",
        "aria-multiline": "true",
        "aria-label": "Node content",
        "data-section-field": "",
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
      const blocks = docToBlocks(current.state.doc);
      ownRef.current.add(blocks);
      onChangeRef.current(blocks);
      callbacksRef.current.onTyped?.();
    },
    onSelectionUpdate({ editor: current }) {
      if (!current.isFocused) return;
      const { doc, selection } = current.state;
      callbacksRef.current.onCaret?.(
        posToPlainOffset(doc, selection.anchor),
        posToPlainOffset(doc, selection.head)
      );
    },
    onFocus({ editor: current }) {
      const { doc, selection } = current.state;
      callbacksRef.current.onCaret?.(
        posToPlainOffset(doc, selection.anchor),
        posToPlainOffset(doc, selection.head)
      );
    },
    onBlur() {
      callbacksRef.current.onLeave?.();
    },
  });

  // Collaborators' carets: redrawn when they move, and once more when each goes idle.
  const [idleTick, setIdleTick] = useState(0);
  useEffect(() => {
    if (editor.isDestroyed) return;
    const now = Date.now();
    const carets: CaretSpec[] = remoteCarets.map((peer) => ({
      peerId: peer.peer_id,
      name: firstName(peer.name),
      hue: peerHue(peer.actor_hex),
      anchor: peer.anchor,
      head: peer.head,
      typing: peer.typing,
      idle: isIdle(peer.active_at_ms, now),
    }));
    for (const peerId of [...caretElements.current.keys()]) {
      if (!carets.some((c) => c.peerId === peerId)) caretElements.current.delete(peerId);
    }
    editor.view.dispatch(editor.state.tr.setMeta(caretsKey, carets).setMeta("addToHistory", false));
    if (followPeerId) {
      try {
        caretElements.current.get(followPeerId)?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
      } catch {
        // Not mounted yet.
      }
    }
    const nextIdle = Math.min(
      ...remoteCarets
        .map((peer) => peer.active_at_ms + IDLE_AFTER_MS)
        .filter((at) => at > now)
    );
    if (!Number.isFinite(nextIdle)) return;
    const timer = window.setTimeout(() => setIdleTick((t) => t + 1), nextIdle - now + 20);
    return () => window.clearTimeout(timer);
  }, [editor, remoteCarets, followPeerId, idleTick]);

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

  // A body that changed outside the editor replaces only the part that differs. One that came
  // from here is not news, and may be older than what was typed since.
  useLayoutEffect(() => {
    if (editor.isDestroyed || ownRef.current.has(value)) return;
    const next = editor.schema.nodeFromJSON(blocksToJSON(value));
    if (next.eq(editor.state.doc)) return;
    const tr = minimalReplace(editor.state, next);
    if (!tr) return;
    editor.view.dispatch(tr.setMeta("addToHistory", false).setMeta(EXTERNAL, true));
  }, [editor, value]);

  // After the effect above, so the marks land in the body they are for. While the
  // text is ahead of the digest (live edits reach it first), those already there
  // move with it.
  const scrolledFor = useRef<number | null>(null);
  const hasMarks = useRef(false);
  useEffect(() => {
    if (editor.isDestroyed) return;
    const ranges = changes?.ranges ?? [];
    if (ranges.length === 0 && !hasMarks.current) return;
    if (changes && docToPlain(editor.state.doc).length !== changes.bodyLength) return;
    hasMarks.current = ranges.length > 0;
    editor.view.dispatch(editor.state.tr.setMeta(changesKey, ranges).setMeta("addToHistory", false));
    if (!changes || changes.nonce === scrolledFor.current) return;
    scrolledFor.current = changes.nonce;
    if (!changes.scroll) return;
    try {
      editor.view.dom
        .querySelector<HTMLElement>(".change-mark, .change-gap")
        ?.scrollIntoView?.({ block: "center", inline: "nearest" });
    } catch {
      // Not mounted yet.
    }
  }, [editor, changes, value]);

  const closeLinkEditor = useCallback(() => setLinkEditorOpen(false), []);

  const query = find?.query ?? "";
  const current = find?.current ?? null;
  useLayoutEffect(() => {
    if (editor.isDestroyed) return;
    editor.view.dispatch(
      editor.state.tr.setMeta(findKey, { query, current }).setMeta("addToHistory", false)
    );
  }, [editor, query, current]);
  // Passive, so it comes after the pane puts the section's own scroll back.
  useEffect(() => {
    if (editor.isDestroyed || current === null) return;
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
