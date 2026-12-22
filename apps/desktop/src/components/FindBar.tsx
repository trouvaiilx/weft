import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react";
import { ChevronDown, ChevronUp, Search, X } from "lucide-react";
import {
  findOccurrences,
  firstMatchFrom,
  searchOutline,
  type FindHighlight,
  type FindMatch,
} from "../find";
import { bodyEditorFor } from "../bodyEditorRegistry";
import { docToPlain, leafText, plainOffsetToPos } from "../plainBody";
import type { DocumentId, NodeId, ProjectedTree } from "../types/ipc";
import { paneDomId, usePaneDomId } from "../panes/paneDom";
import { isMacPlatform } from "./ContextMenu";

/**
 * Find in the open document (`Ctrl+F`, `⌘F` on macOS): a small non-modal
 * dialog over the editor's top-right corner, in place of the webview's own
 * find bar, which cannot see text inside the editor's fields. The body is a
 * ProseMirror editor, reached through its editor rather than as a field.
 *
 * It searches section titles and text in outline order as you type, starting
 * from the selected section. `Enter` / `F3` go to the next match, `Shift` with
 * them to the previous one, wrapping round; each match selects its section and
 * opens the outline down to it. `Esc` closes it and returns focus to where it
 * was, or, if that is gone (the match is in another section), to the match
 * itself, selected.
 */

const FIELD_IDS = { title: "node-title-input", body: "node-body-editor" } as const;

interface UseDocumentFindOptions {
  docId: DocumentId | null;
  tree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  /** The pane being searched, whose fields carry its id. */
  paneId: string;
  /** False while a modal or Settings covers the workspace. */
  enabled: boolean;
  /** Select the section and open the outline down to it. */
  onReveal: (nodeId: NodeId) => void;
}

export interface FindBarProps {
  query: string;
  onQueryChange: (query: string) => void;
  total: number;
  /** 0-based position of the current match, or -1. */
  index: number;
  onStep: (delta: 1 | -1) => void;
  onClose: () => void;
  /** Changes whenever `Ctrl+F` is pressed again, to refocus the field. */
  focusNonce: number;
}

export function useDocumentFind({
  docId,
  tree,
  selectedNodeId,
  paneId,
  enabled,
  onReveal,
}: UseDocumentFindOptions) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const [focusNonce, setFocusNonce] = useState(0);
  const returnFocusRef = useRef<HTMLElement | null>(null);

  const matches = useMemo(
    () => (open && tree && query ? searchOutline(tree, query) : []),
    [open, tree, query]
  );
  const index = matches.length === 0 ? -1 : Math.min(cursor, matches.length - 1);
  const current: FindMatch | null = index >= 0 ? matches[index] : null;

  const latest = useRef({ open, enabled, tree, query, matches, index, current, selectedNodeId, paneId, onReveal });
  latest.current = { open, enabled, tree, query, matches, index, current, selectedNodeId, paneId, onReveal };

  const reveal = useCallback((match: FindMatch) => {
    latest.current.onReveal(match.nodeId);
  }, []);

  const changeQuery = useCallback(
    (next: string) => {
      setQuery(next);
      const { tree: currentTree, selectedNodeId: from } = latest.current;
      if (!currentTree || !next) {
        setCursor(0);
        return;
      }
      const found = searchOutline(currentTree, next);
      const start = firstMatchFrom(found, currentTree, from);
      setCursor(Math.max(start, 0));
      if (start >= 0) reveal(found[start]);
    },
    [reveal]
  );

  const step = useCallback(
    (delta: 1 | -1) => {
      const { matches: found, index: at } = latest.current;
      if (found.length === 0) return;
      const next = (((at < 0 ? 0 : at + delta) % found.length) + found.length) % found.length;
      setCursor(next);
      reveal(found[next]);
    },
    [reveal]
  );

  const openFind = useCallback(() => {
    const active = document.activeElement;
    const findInput = document.getElementById(
      paneDomId("find-bar-input", latest.current.paneId)
    );
    if (!latest.current.open) {
      returnFocusRef.current = active instanceof HTMLElement ? active : null;
    }
    // Like browsers, a single-line selection in a field becomes the query.
    const bodyEditor = active instanceof Element ? bodyEditorFor(active) : null;
    if (bodyEditor) {
      const { from, to, empty } = bodyEditor.state.selection;
      if (!empty) {
        const selected = bodyEditor.state.doc.textBetween(from, to, "\n", leafText);
        if (!selected.includes("\n")) changeQuery(selected);
      }
    } else if (
      active !== findInput &&
      (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement)
    ) {
      const { selectionStart: start, selectionEnd: end, value } = active;
      if (start !== null && end !== null && end > start) {
        const selected = value.slice(start, end);
        if (!selected.includes("\n")) changeQuery(selected);
      }
    }
    setOpen(true);
    setFocusNonce((n) => n + 1);
  }, [changeQuery]);

  const close = useCallback(() => {
    const { current: match, query: text, paneId: pane } = latest.current;
    setOpen(false);
    const back = returnFocusRef.current;
    returnFocusRef.current = null;
    if (back?.isConnected) {
      back.focus({ preventScroll: true });
      return;
    }
    if (!match) return;
    const field = document.getElementById(paneDomId(FIELD_IDS[match.field], pane));
    const bodyEditor = bodyEditorFor(field);
    if (bodyEditor) {
      const { doc } = bodyEditor.state;
      const range = findOccurrences(docToPlain(doc), text)[match.occurrence];
      const chain = bodyEditor.chain().focus(undefined, { scrollIntoView: false });
      if (range) {
        chain.setTextSelection({ from: plainOffsetToPos(doc, range[0]), to: plainOffsetToPos(doc, range[1]) });
      }
      chain.run();
      return;
    }
    if (!(field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)) return;
    field.focus({ preventScroll: true });
    const range = findOccurrences(field.value, text)[match.occurrence];
    if (range) field.setSelectionRange(range[0], range[1]);
  }, []);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (!latest.current.enabled) return;
      const modifier = isMacPlatform() ? event.metaKey : event.ctrlKey;
      if (modifier && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "f") {
        event.preventDefault();
        openFind();
        return;
      }
      if (event.key === "F3" && latest.current.open) {
        event.preventDefault();
        step(event.shiftKey ? -1 : 1);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [openFind, step]);

  // Find works on the open document: switching documents closes it.
  const [findDocId, setFindDocId] = useState(docId);
  if (findDocId !== docId) {
    setFindDocId(docId);
    if (open) setOpen(false);
  }

  const highlight = useMemo<FindHighlight | null>(
    () =>
      open && query
        ? {
            query,
            current: current
              ? { nodeId: current.nodeId, field: current.field, occurrence: current.occurrence }
              : null,
          }
        : null,
    [open, query, current]
  );

  const barProps: FindBarProps = {
    query,
    onQueryChange: changeQuery,
    total: matches.length,
    index,
    onStep: step,
    onClose: close,
    focusNonce,
  };

  return { open, barProps, highlight };
}

export function FindBar({ query, onQueryChange, total, index, onStep, onClose, focusNonce }: FindBarProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const countId = useId();
  const domId = usePaneDomId();
  const mac = isMacPlatform();

  useLayoutEffect(() => {
    inputRef.current?.focus({ preventScroll: true });
    inputRef.current?.select();
  }, [focusNonce]);

  const count = !query ? "" : total === 0 ? "No results" : `${index + 1} of ${total}`;

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose();
    }
  }

  return (
    <div
      className="find-bar"
      role="dialog"
      aria-label="Find in document"
      onKeyDown={handleKeyDown}
    >
      <Search size={14} aria-hidden="true" className="find-bar-icon" />
      <input
        ref={inputRef}
        id={domId("find-bar-input")}
        className="find-bar-input"
        type="text"
        aria-label="Find in document"
        aria-describedby={countId}
        aria-keyshortcuts={mac ? "Meta+F" : "Control+F"}
        placeholder="Find in document"
        autoComplete="off"
        spellCheck={false}
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            onStep(event.shiftKey ? -1 : 1);
          }
        }}
      />
      <span
        id={countId}
        className="find-bar-count mono-tabular"
        role="status"
        aria-live="polite"
        data-empty={query && total === 0 ? "true" : undefined}
      >
        {count}
      </span>
      <span className="find-bar-divider" aria-hidden="true" />
      <button
        type="button"
        className="icon-btn icon-btn--square"
        aria-label="Previous match"
        aria-keyshortcuts="Shift+Enter Shift+F3"
        disabled={total === 0}
        onClick={() => onStep(-1)}
      >
        <ChevronUp size={16} aria-hidden="true" />
      </button>
      <button
        type="button"
        className="icon-btn icon-btn--square"
        aria-label="Next match"
        aria-keyshortcuts="Enter F3"
        disabled={total === 0}
        onClick={() => onStep(1)}
      >
        <ChevronDown size={16} aria-hidden="true" />
      </button>
      <button
        type="button"
        className="icon-btn icon-btn--square"
        aria-label="Close find"
        aria-keyshortcuts="Escape"
        onClick={onClose}
      >
        <X size={16} aria-hidden="true" />
      </button>
    </div>
  );
}
