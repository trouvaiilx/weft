import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { createPortal } from "react-dom";
import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  Check,
  CircleDashed,
  CornerDownRight,
  FileInput,
  GitCommitHorizontal,
  MoreHorizontal,
  Plus,
  Trash2,
} from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type { EditorCommand } from "../App";
import type { FindHighlight } from "../find";
import { collectSubtreeIds, reorderNeighbors, siblingsOf } from "../outline";
import { FollowBanner, TitleCarets } from "../live/LiveUi";
import { followedIn, peersIn, samePresence, setFollowing, useLive } from "../live/liveStore";
import { localPresence } from "../live/presence";
import { usePaneDomId, usePaneId } from "../panes/paneDom";
import { blocksEqual, bodyBlocksOf } from "../richText";
import type { BodyBlock, DocumentId, NodeId, ProjectedNode, ProjectedTree } from "../types/ipc";
import { BodyEditor } from "./BodyEditor";
import { menuPositionFromEvent, useContextMenu } from "./ContextMenu";
import { FieldHighlights } from "./FindHighlights";
import { ParentPicker, type ParentOption } from "./ParentPicker";
import { Presence } from "./Presence";
import { useCutOff } from "./useCutOff";
import { buildSectionMenu, type SectionMenuActions } from "./sectionMenu";

/** How long "Checkpoint saved" stays before it fades away. */
const CHECKPOINT_SAVED_MS = 2600;

export interface NodeEditorProps {
  docId: DocumentId | null;
  docTitle: string | null;
  /** Still being read: nothing is said yet about whether there is a document. */
  loading?: boolean;
  tree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  checkpointBaselineHeads: string[] | null;
  onSelectNode: (nodeId: NodeId) => void;
  onAddNode: (
    parentId: NodeId | null,
    title: string,
    afterSibling?: NodeId | null
  ) => Promise<void>;
  /**
   * Saves a section body. `base` is the body the editor's content came from, so
   * collaborators' changes since are merged in, not overwritten (`FR-044`).
   */
  onEditBody: (nodeId: NodeId, blocks: BodyBlock[], base: BodyBlock[]) => Promise<void>;
  onRenameNode: (nodeId: NodeId, title: string) => Promise<void>;
  onDeleteSubtree: (nodeId: NodeId) => Promise<void>;
  onMoveNode: (nodeId: NodeId, newParent: NodeId | null) => Promise<void>;
  onReorderNode: (
    nodeId: NodeId,
    prevSibling: NodeId | null,
    nextSibling: NodeId | null
  ) => Promise<void>;
  onAddRationaleCheckpoint: (note: string) => Promise<void>;
  editorCommand?: EditorCommand | null;
  onEditorCommandHandled?: (nonce: number) => void;
  sectionMenuActions?: SectionMenuActions;
  onCreateDocument?: (title: string) => Promise<void>;
  onImportWeft?: () => Promise<void>;
  hasDocuments?: boolean;
  /** Find-in-document highlights for the selected section. */
  find?: FindHighlight | null;
  /** Where the save state shows: the pane's header, outside the scrolling page. */
  saveSlot?: HTMLElement | null;
}

type AddMode = "root" | "child" | "sibling";

export function NodeEditor(props: NodeEditorProps) {
  const { docId, docTitle, tree, selectedNodeId, onAddNode } = props;
  const domId = usePaneDomId();
  const node: ProjectedNode | null =
    tree && selectedNodeId ? (tree.nodes[selectedNodeId] ?? null) : null;

  const [emptyAddingRoot, setEmptyAddingRoot] = useState(false);
  const [emptySectionTitle, setEmptySectionTitle] = useState("");
  const [emptyAddError, setEmptyAddError] = useState<string | null>(null);
  const [emptySubmitting, setEmptySubmitting] = useState(false);

  useEffect(() => {
    setEmptyAddingRoot(false);
    setEmptySectionTitle("");
    setEmptyAddError(null);
    setEmptySubmitting(false);
  }, [docId]);

  if (props.loading) return <div className="node-editor" aria-busy="true" />;

  if (!docId || !tree) {
    return (
      <div className="node-editor">
        <NoDocumentState
          hasDocuments={props.hasDocuments ?? true}
          onCreateDocument={props.onCreateDocument}
          onImportWeft={props.onImportWeft}
        />
      </div>
    );
  }

  if (!node) {
    async function handleEmptyCreate(event: FormEvent<HTMLFormElement>) {
      event.preventDefault();
      const trimmed = emptySectionTitle.trim();
      if (!trimmed) {
        setEmptyAddError("Section title cannot be blank.");
        return;
      }
      setEmptySubmitting(true);
      setEmptyAddError(null);
      try {
        await onAddNode(null, trimmed);
        setEmptySectionTitle("");
        setEmptyAddingRoot(false);
      } catch (err) {
        setEmptyAddError(getErrorMessage(err, "Could not add section."));
      } finally {
        setEmptySubmitting(false);
      }
    }

    return (
      <div className="node-editor">
        <div className="editor-empty">
          <h2>{docTitle ?? "Untitled document"}</h2>
          <p>
            {tree.roots.length === 0
              ? "This document has no sections yet. Add a top-level section to start writing."
              : "Select a section in the outline to edit its title and text."}
          </p>
          {!emptyAddingRoot ? (
            <button
              type="button"
              className="btn btn-primary editor-empty-action"
              onClick={() => {
                setEmptyAddingRoot(true);
                setEmptyAddError(null);
              }}
            >
              <Plus size={16} aria-hidden="true" />
              <span>Add root section</span>
            </button>
          ) : (
            <form
              className="inline-panel editor-empty-form"
              onSubmit={handleEmptyCreate}
            >
              <label htmlFor={domId("empty-new-section-title")} className="setting-label">
                New section title
              </label>
              <div className="inline-panel-row">
                <input
                  id={domId("empty-new-section-title")}
                  type="text"
                  className="field-input field-input--compact"
                  placeholder="Section title"
                  value={emptySectionTitle}
                  onChange={(e) => {
                    setEmptySectionTitle(e.target.value);
                    if (emptyAddError) setEmptyAddError(null);
                  }}
                  autoFocus
                  disabled={emptySubmitting}
                />
                <button
                  type="submit"
                  className="btn btn-primary btn-sm"
                  disabled={emptySubmitting}
                >
                  Add section
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => setEmptyAddingRoot(false)}
                >
                  Cancel
                </button>
              </div>
              {emptyAddError && (
                <span className="inline-feedback-err" role="alert">
                  {emptyAddError}
                </span>
              )}
            </form>
          )}
        </div>
      </div>
    );
  }

  return <NodeEditorDetail key={`${docId}:${node.id}`} {...props} docId={docId} tree={tree} node={node} />;
}

function NoDocumentState({
  hasDocuments,
  onCreateDocument,
  onImportWeft,
}: {
  hasDocuments: boolean;
  onCreateDocument?: (title: string) => Promise<void>;
  onImportWeft?: () => Promise<void>;
}) {
  const domId = usePaneDomId();
  const [title, setTitle] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  async function handleCreate(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!onCreateDocument) return;
    const trimmed = title.trim();
    if (!trimmed) {
      setError("Document title cannot be blank.");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      await onCreateDocument(trimmed);
      setTitle("");
    } catch (err) {
      setError(getErrorMessage(err, "Could not create document."));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="editor-empty">
      <h2>{hasDocuments ? "No document open" : "Start your first document"}</h2>
      <p>
        {hasDocuments
          ? "Pick a document in the sidebar, start a new one, or import a "
          : "Name a new outline, or import a "}
        <code className="mono-tabular">.weft</code> archive from a collaborator.
      </p>
      {onCreateDocument && (
        <form className="editor-empty-create" onSubmit={handleCreate}>
          <label htmlFor={domId("empty-new-doc-title")} className="sr-only">
            Document title
          </label>
          <input
            id={domId("empty-new-doc-title")}
            type="text"
            className="field-input"
            placeholder="Document title"
            value={title}
            onChange={(e) => {
              setTitle(e.target.value);
              if (error) setError(null);
            }}
            disabled={submitting}
          />
          <button type="submit" className="btn btn-primary" disabled={submitting}>
            Create document
          </button>
        </form>
      )}
      {error && (
        <span className="inline-feedback-err" role="alert">
          {error}
        </span>
      )}
      {onImportWeft && (
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => void onImportWeft()}>
          <FileInput size={14} aria-hidden="true" />
          <span>Import .weft</span>
        </button>
      )}
    </div>
  );
}

interface NodeEditorDetailProps extends Omit<NodeEditorProps, "docId" | "tree"> {
  docId: DocumentId;
  tree: ProjectedTree;
  node: ProjectedNode;
}

function NodeEditorDetail({
  docId,
  tree,
  node,
  checkpointBaselineHeads,
  onAddNode,
  onEditBody,
  onRenameNode,
  onDeleteSubtree,
  onMoveNode,
  onReorderNode,
  onAddRationaleCheckpoint,
  editorCommand,
  onEditorCommandHandled,
  sectionMenuActions,
  find,
  saveSlot,
}: NodeEditorDetailProps) {
  const domId = usePaneDomId();
  const { openMenu, openOwner } = useContextMenu();
  const titleInputRef = useRef<HTMLInputElement>(null);
  const deleteCancelRef = useRef<HTMLButtonElement>(null);
  const [draftTitle, setDraftTitle] = useState(node.title);
  useCutOff(titleInputRef, draftTitle);
  // The body as blocks (Stage 6e): the node's rich blocks, or a paragraph per line.
  const [draftBlocks, setDraftBlocks] = useState(() => bodyBlocksOf(node));
  const findHere = find?.current?.nodeId === node.id ? find.current : null;
  const findTitleCurrent = findHere?.field === "title" ? findHere.occurrence : null;
  const findBodyCurrent = findHere?.field === "body" ? findHere.occurrence : null;

  const prevPropTitleRef = useRef(node.title);
  /** The body the editor's content came from: what a save is merged against (`FR-044`). */
  const editorBaseRef = useRef(draftBlocks);
  /** Bumped when a save settles, so a body that arrived meanwhile is applied then. */
  const [bodySettled, setBodySettled] = useState(0);
  const bodyEditSeqRef = useRef(0);
  const bodyDirtyRef = useRef(false);
  const titleEditSeqRef = useRef(0);
  const titleDirtyRef = useRef(false);
  const submittingTitleRef = useRef<{ seq: number; title: string } | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (node.title !== prevPropTitleRef.current) {
      prevPropTitleRef.current = node.title;
      if (!titleDirtyRef.current) {
        setDraftTitle(node.title);
      }
    }
  }, [node.title]);

  // A body from outside (a collaborator, a merge, a sync) is applied while
  // nothing is being saved; during a save it waits for the save to settle.
  useEffect(() => {
    if (bodyDirtyRef.current) return;
    const incoming = bodyBlocksOf(node);
    editorBaseRef.current = incoming;
    setDraftBlocks((current) => (blocksEqual(current, incoming) ? current : incoming));
  }, [node, bodySettled]);

  // Live presence (Stage 6f): who else is in this section, and where.
  const bodyPeers = useLive(
    useCallback((s) => peersIn(s, docId, node.id, "body"), [docId, node.id]),
    samePresence
  );
  const titlePeers = useLive(
    useCallback((s) => peersIn(s, docId, node.id, "title"), [docId, node.id]),
    samePresence
  );
  const paneId = usePaneId();
  const followPeerId = useLive(
    useCallback((s) => followedIn(s, docId, paneId)?.peer_id ?? null, [docId, paneId])
  );

  // A caret in a pane that is only now getting the focus must not be reported
  // to the document the user is coming from.
  function reportCaret(field: "title" | "body", anchor: number, head: number) {
    if (localPresence.isAt(docId)) localPresence.caret(node.id, field, anchor, head);
  }

  function reportTitleCaret(input: HTMLInputElement) {
    const start = input.selectionStart ?? 0;
    const end = input.selectionEnd ?? start;
    const backward = input.selectionDirection === "backward";
    reportCaret("title", backward ? end : start, backward ? start : end);
  }

  function noteTyping() {
    localPresence.typed();
    if (followPeerId) setFollowing(null);
  }

  const [saveIndicator, setSaveIndicator] = useState<
    "idle" | "saving" | "saved" | "error"
  >("idle");
  const [titleError, setTitleError] = useState<string | null>(null);

  const [addMode, setAddMode] = useState<AddMode | null>(null);
  const [newSectionTitle, setNewSectionTitle] = useState("");
  const [addError, setAddError] = useState<string | null>(null);
  const [submittingAdd, setSubmittingAdd] = useState(false);

  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const [rationaleNote, setRationaleNote] = useState("");
  const [rationaleStatus, setRationaleStatus] = useState<string | null>(null);
  const [rationaleError, setRationaleError] = useState<string | null>(null);
  /** Bumped on each save, so a second save in a row replays the confirmation. */
  const [savedCount, setSavedCount] = useState(0);

  // "Checkpoint saved" confirms the save, then steps aside after a moment.
  useEffect(() => {
    if (!rationaleStatus) return;
    const timer = window.setTimeout(() => setRationaleStatus(null), CHECKPOINT_SAVED_MS);
    return () => window.clearTimeout(timer);
  }, [rationaleStatus, savedCount]);
  const [savingCheckpoint, setSavingCheckpoint] = useState(false);

  const siblings = useMemo(() => siblingsOf(tree, node.id), [tree, node.id]);
  const siblingIndex = siblings.indexOf(node.id);

  // Where this section can move: the top level, then every section outside its
  // own subtree, in outline order.
  const parentOptions = useMemo(() => {
    const excluded = collectSubtreeIds(tree, node.id);
    const ordered: ParentOption[] = [{ id: null, title: "Top level", path: "Top level", depth: 0 }];
    const walk = (ids: NodeId[], prefix: string[]) => {
      for (const id of ids) {
        const candidate: ProjectedNode | undefined = tree.nodes[id];
        if (!candidate) continue;
        const path = [...prefix, candidate.title];
        if (!excluded.has(id)) {
          ordered.push({ id, title: candidate.title, path: path.join(" / "), depth: prefix.length });
        }
        walk(candidate.children, path);
      }
    };
    walk(tree.roots, []);
    return ordered;
  }, [tree, node.id]);

  const descendantCount = useMemo(
    () => Math.max(0, collectSubtreeIds(tree, node.id).size - 1),
    [tree, node.id]
  );

  async function handleTitleSubmit(event?: FormEvent<HTMLFormElement>) {
    if (event) event.preventDefault();
    const trimmed = draftTitle.trim();
    if (!trimmed) {
      setTitleError("Node title cannot be blank.");
      return;
    }
    if (trimmed === node.title) {
      titleDirtyRef.current = false;
      setTitleError(null);
      return;
    }
    const seq = titleEditSeqRef.current;
    if (
      submittingTitleRef.current &&
      submittingTitleRef.current.seq === seq &&
      submittingTitleRef.current.title === trimmed
    ) {
      return;
    }
    submittingTitleRef.current = { seq, title: trimmed };
    setTitleError(null);
    try {
      await onRenameNode(node.id, trimmed);
      if (!mountedRef.current) return;
      if (titleEditSeqRef.current === seq) {
        titleDirtyRef.current = false;
        setDraftTitle(trimmed);
      }
    } catch (err) {
      if (!mountedRef.current) return;
      if (titleEditSeqRef.current === seq) {
        titleDirtyRef.current = true;
        setTitleError(getErrorMessage(err, "Could not rename section."));
      }
    } finally {
      if (submittingTitleRef.current && submittingTitleRef.current.seq === seq) {
        submittingTitleRef.current = null;
      }
    }
  }

  async function handleBodyChange(nextBlocks: BodyBlock[]) {
    const seq = ++bodyEditSeqRef.current;
    bodyDirtyRef.current = true;
    setDraftBlocks(nextBlocks);
    setSaveIndicator("saving");
    try {
      await onEditBody(node.id, nextBlocks, editorBaseRef.current);
      if (!mountedRef.current || seq !== bodyEditSeqRef.current) {
        return;
      }
      bodyDirtyRef.current = false;
      setBodySettled((n) => n + 1);
      setSaveIndicator("saved");
    } catch {
      if (!mountedRef.current || seq !== bodyEditSeqRef.current) {
        return;
      }
      setSaveIndicator("error");
    }
  }

  function closeAddForm() {
    setAddMode(null);
    setNewSectionTitle("");
    setAddError(null);
  }

  function openAddForm(mode: AddMode) {
    setAddMode(mode);
    setAddError(null);
    setConfirmDelete(false);
  }

  async function handleCreateSection(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (addMode === null) return;
    const trimmed = newSectionTitle.trim();
    if (!trimmed) {
      setAddError("Section title cannot be blank.");
      return;
    }
    const parentId =
      addMode === "root" ? null : addMode === "child" ? node.id : node.parent_id;
    const afterSibling = addMode === "sibling" ? node.id : null;
    setSubmittingAdd(true);
    setAddError(null);
    try {
      await onAddNode(parentId, trimmed, afterSibling);
      setNewSectionTitle("");
      setAddMode(null);
    } catch (err) {
      setAddError(getErrorMessage(err, "Could not add section."));
    } finally {
      setSubmittingAdd(false);
    }
  }

  async function handleReorder(direction: "up" | "down") {
    const neighbors = reorderNeighbors(tree, node.id, direction);
    if (!neighbors) return;
    await onReorderNode(node.id, neighbors.prevSibling, neighbors.nextSibling);
  }

  // Commands from the outline and editor menus land on the section they name.
  const commandNonce = editorCommand?.nonce ?? null;
  useEffect(() => {
    if (!editorCommand || editorCommand.nodeId !== node.id) return;
    switch (editorCommand.kind) {
      case "rename":
        setConfirmDelete(false);
        titleInputRef.current?.focus();
        titleInputRef.current?.select();
        break;
      case "addChild":
        openAddForm("child");
        break;
      case "addSibling":
        openAddForm("sibling");
        break;
      case "delete":
        setAddMode(null);
        setConfirmDelete(true);
        window.setTimeout(() => deleteCancelRef.current?.focus(), 0);
        break;
    }
    onEditorCommandHandled?.(editorCommand.nonce);
    // Only a new command (its nonce) should run this, not re-renders.
  }, [commandNonce]);

  function handleEditorContextMenu(event: ReactMouseEvent<HTMLElement>) {
    if (!sectionMenuActions || event.defaultPrevented) return;
    const target = event.target as Element;
    // Text fields, the body editor and selected text get the edit menu from the provider.
    if (target.closest('input, textarea, select, [contenteditable="true"]')) return;
    if ((window.getSelection()?.toString() ?? "").trim() !== "") return;
    event.preventDefault();
    openMenu({
      label: `${node.title} options`,
      items: buildSectionMenu(tree, node.id, sectionMenuActions, { includeOpen: false }),
      owner: `editor:${node.id}`,
      ...menuPositionFromEvent(event, event.currentTarget),
    });
  }

  async function handleConfirmDelete() {
    setDeleting(true);
    try {
      await onDeleteSubtree(node.id);
      setConfirmDelete(false);
    } finally {
      setDeleting(false);
    }
  }

  async function handleRationaleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = rationaleNote.trim();
    if (!trimmed) {
      setRationaleError("Rationale note cannot be empty.");
      setRationaleStatus(null);
      return;
    }
    setSavingCheckpoint(true);
    setRationaleError(null);
    setRationaleStatus(null);
    try {
      await onAddRationaleCheckpoint(trimmed);
      setRationaleNote("");
      setRationaleStatus("Checkpoint saved");
      setSavedCount((n) => n + 1);
    } catch (err) {
      setRationaleError(getErrorMessage(err, "Could not record rationale checkpoint."));
    } finally {
      setSavingCheckpoint(false);
    }
  }

  const isTitleDirty = draftTitle.trim() !== node.title;
  const baselineShort =
    checkpointBaselineHeads && checkpointBaselineHeads.length > 0
      ? checkpointBaselineHeads.map((h) => h.slice(0, 8)).join(", ")
      : "initial";

  const saveState: "saving" | "error" | "pending" | "saved" | "idle" =
    saveIndicator === "saving"
      ? "saving"
      : saveIndicator === "error"
        ? "error"
        : tree.has_uncommitted_ops
          ? "pending"
          : saveIndicator === "saved"
            ? "saved"
            : "idle";
  const saveLabel =
    saveState === "saving"
      ? "Saving edits…"
      : saveState === "error"
        ? "Unsaved — retry needed"
        : saveState === "pending"
          ? "Auto-commit pending"
          : saveState === "saved"
            ? "Saved locally"
            : "Synced to local store";
  const hasRationaleDraft = rationaleNote.trim().length > 0;

  const addFormLabel =
    addMode === "root"
      ? "New top-level section"
      : addMode === "child"
        ? `New section inside \u201c${node.title}\u201d`
        : `New section below \u201c${node.title}\u201d`;
  const sectionMenuOwner = `editor-more:${node.id}`;

  return (
    <div className="node-editor" data-doc-id={docId} onContextMenu={handleEditorContextMenu}>
      {saveSlot &&
        createPortal(
          <SaveState
            state={saveState}
            label={saveLabel}
            onRetry={
              saveIndicator === "error" ? () => void handleBodyChange(draftBlocks) : undefined
            }
          />,
          saveSlot
        )}
      <div className="node-editor-inner">
        <FollowBanner docId={docId} />

        <form className="editor-title-row" onSubmit={handleTitleSubmit}>
          <label htmlFor={domId("node-title-input")} className="sr-only">
            Node title
          </label>
          <span className="editor-title-field" data-find={find ? "true" : undefined}>
            {find && (
              <FieldHighlights
                fieldRef={titleInputRef}
                text={draftTitle}
                query={find.query}
                current={findTitleCurrent}
              />
            )}
            {titlePeers.length > 0 && (
              <TitleCarets fieldRef={titleInputRef} text={draftTitle} peers={titlePeers} />
            )}
            <input
              ref={titleInputRef}
              id={domId("node-title-input")}
              type="text"
              className="editor-title-input"
              value={draftTitle}
              autoComplete="off"
              spellCheck={false}
              onChange={(e) => {
                titleEditSeqRef.current += 1;
                titleDirtyRef.current = e.target.value !== node.title;
                setDraftTitle(e.target.value);
                if (titleError) setTitleError(null);
                noteTyping();
              }}
              onSelect={(e) => reportTitleCaret(e.currentTarget)}
              onFocus={(e) => reportTitleCaret(e.currentTarget)}
              onKeyDown={(e) => {
                if (e.key === "Escape" && isTitleDirty) {
                  e.preventDefault();
                  titleEditSeqRef.current += 1;
                  titleDirtyRef.current = false;
                  setDraftTitle(node.title);
                  setTitleError(null);
                }
              }}
              onBlur={() => {
                localPresence.blur(node.id);
                if (draftTitle.trim() && draftTitle.trim() !== node.title) {
                  void handleTitleSubmit();
                }
              }}
            />
          </span>
          <button
            type="submit"
            className={`btn btn-sm editor-title-save${isTitleDirty && draftTitle.trim() !== "" ? " editor-title-save--dirty" : ""}`}
            disabled={!isTitleDirty || draftTitle.trim() === ""}
          >
            <Check size={14} aria-hidden="true" />
            <span>Save title</span>
          </button>
        </form>
        {titleError && (
          <span className="inline-feedback-err" role="alert">
            {titleError}
          </span>
        )}

        <div className="editor-toolbar" role="toolbar" aria-label="Node structure controls">
          <div className="editor-parent-control">
            <span id={domId("node-parent-label")}>Parent</span>
            <ParentPicker
              id={domId("node-parent-select")}
              labelId={domId("node-parent-label")}
              value={node.parent_id}
              options={parentOptions}
              onChange={(parentId) => void onMoveNode(node.id, parentId)}
            />
          </div>

          <span className="editor-toolbar-divider" aria-hidden="true" />

          <div className="editor-toolbar-group">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              data-active={addMode === "root" ? "true" : undefined}
              data-tooltip="Add a top-level section"
              onClick={() => openAddForm("root")}
            >
              <Plus size={14} aria-hidden="true" />
              <span className="pane-label">Add root</span>
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              data-active={addMode === "child" ? "true" : undefined}
              data-tooltip="Add a section inside this one"
              onClick={() => openAddForm("child")}
            >
              <CornerDownRight size={14} aria-hidden="true" />
              <span className="pane-label">Add child</span>
            </button>
          </div>

          <div className="editor-toolbar-end">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Move up"
              data-tooltip="Move up"
              disabled={siblingIndex <= 0}
              onClick={() => void handleReorder("up")}
            >
              <ArrowUp size={16} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Move down"
              data-tooltip="Move down"
              disabled={siblingIndex < 0 || siblingIndex >= siblings.length - 1}
              onClick={() => void handleReorder("down")}
            >
              <ArrowDown size={16} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn icon-btn--square icon-btn--danger"
              aria-label="Delete subtree"
              data-tooltip={
                descendantCount > 0
                  ? `Delete this section and ${descendantCount} child section${descendantCount === 1 ? "" : "s"}`
                  : "Delete this section"
              }
              data-active={confirmDelete ? "true" : undefined}
              onClick={() => {
                setAddMode(null);
                setConfirmDelete(true);
              }}
            >
              <Trash2 size={16} aria-hidden="true" />
            </button>
            {sectionMenuActions && (
              <button
                type="button"
                className="icon-btn icon-btn--square"
                aria-label="Section menu"
                data-tooltip="More"
                aria-haspopup="menu"
                aria-expanded={openOwner === sectionMenuOwner}
                onClick={(event) =>
                  openMenu({
                    label: `${node.title} options`,
                    items: buildSectionMenu(tree, node.id, sectionMenuActions, {
                      includeOpen: false,
                    }),
                    anchor: event.currentTarget,
                    align: "end",
                    owner: sectionMenuOwner,
                    returnFocus: event.currentTarget,
                  })
                }
              >
                <MoreHorizontal size={16} aria-hidden="true" />
              </button>
            )}
          </div>
        </div>

        {addMode !== null && (
          <form className="inline-panel" onSubmit={handleCreateSection}>
            <span className="setting-label">{addFormLabel}</span>
            <div className="inline-panel-row">
              <label htmlFor={domId("new-section-title-input")} className="sr-only">
                New section title
              </label>
              <input
                id={domId("new-section-title-input")}
                type="text"
                className="field-input field-input--compact"
                placeholder="Section title"
                value={newSectionTitle}
                onChange={(e) => {
                  setNewSectionTitle(e.target.value);
                  if (addError) setAddError(null);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    e.stopPropagation();
                    closeAddForm();
                  }
                }}
                autoFocus
                disabled={submittingAdd}
              />
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingAdd}
              >
                Add section
              </button>
              <button type="button" className="btn btn-ghost btn-sm" onClick={closeAddForm}>
                Cancel
              </button>
            </div>
            {addError && (
              <span className="inline-feedback-err" role="alert">
                {addError}
              </span>
            )}
          </form>
        )}

        {confirmDelete && (
          <div
            className="inline-panel inline-panel--danger"
            role="alertdialog"
            aria-label="Confirm delete subtree"
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.stopPropagation();
                setConfirmDelete(false);
              }
            }}
          >
            <p className="inline-panel-text">
              Delete &ldquo;{node.title}&rdquo;
              {descendantCount > 0
                ? ` and ${descendantCount} child section${descendantCount === 1 ? "" : "s"}`
                : ""}
              ? It stays recoverable as a tombstone in document history.
            </p>
            <div className="inline-panel-row">
              <button
                type="button"
                className="btn btn-danger btn-sm"
                disabled={deleting}
                onClick={() => void handleConfirmDelete()}
              >
                {deleting ? "Deleting…" : "Confirm delete"}
              </button>
              <button
                ref={deleteCancelRef}
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => setConfirmDelete(false)}
              >
                Cancel
              </button>
            </div>
          </div>
        )}

        <div className="editor-body-wrap">
          <BodyEditor
            value={draftBlocks}
            onChange={(next) => void handleBodyChange(next)}
            placeholder="Write this section"
            find={find ? { query: find.query, current: findBodyCurrent } : null}
            remoteCarets={bodyPeers}
            followPeerId={followPeerId}
            onCaret={(anchor, head) => reportCaret("body", anchor, head)}
            onTyped={noteTyping}
            onLeave={() => localPresence.blur(node.id)}
          />
        </div>

        <form
          className="rationale-panel"
          aria-label="Checkpoint"
          data-saved={rationaleStatus ? "true" : undefined}
          data-draft={hasRationaleDraft || savingCheckpoint || rationaleError ? "true" : undefined}
          onSubmit={handleRationaleSubmit}
        >
          <div className="rationale-field">
            <GitCommitHorizontal size={16} aria-hidden="true" />
            <label htmlFor={domId("rationale-note-input")} className="sr-only">
              Rationale note
            </label>
            <textarea
              id={domId("rationale-note-input")}
              rows={1}
              className="rationale-input"
              placeholder="Why did these changes happen?"
              aria-describedby={domId("rationale-hint")}
              value={rationaleNote}
              onChange={(e) => {
                setRationaleNote(e.target.value);
                if (rationaleError) setRationaleError(null);
                if (rationaleStatus) setRationaleStatus(null);
              }}
              disabled={savingCheckpoint}
            />
          </div>

          <div className="rationale-actions">
            <div className="rationale-feedback">
              <p id={domId("rationale-hint")} className="rationale-hint">
                Collaborators see this note next to your changes in their review digest. It covers
                everything since{" "}
                <span className="mono-tabular">
                  {baselineShort === "initial" ? "the first edit" : baselineShort}
                </span>
                .
              </p>
              {rationaleError && (
                <span className="inline-feedback-err" role="alert">
                  {rationaleError}
                </span>
              )}
              <span role="status" className="rationale-status">
                <Presence value={rationaleStatus}>
                  {(status) => (
                    <span key={savedCount} className="checkpoint-saved">
                      <Check size={14} aria-hidden="true" strokeWidth={2.5} />
                      {status}
                    </span>
                  )}
                </Presence>
              </span>
            </div>
            <button
              type="submit"
              className={`btn btn-sm${hasRationaleDraft ? " btn-primary" : ""}`}
              disabled={savingCheckpoint}
            >
              <span>
                {savingCheckpoint ? "Saving…" : "Save rationale checkpoint"}
              </span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

/**
 * Whether the text is safely stored. A shape says it, not a colour, and only a
 * failure takes words on screen: the label would otherwise flicker beside the
 * text on every keystroke. Assistive tech and the tooltip always have it.
 */
function SaveState({
  state,
  label,
  onRetry,
}: {
  state: "saving" | "error" | "pending" | "saved" | "idle";
  label: string;
  onRetry?: () => void;
}) {
  const Icon = state === "error" ? AlertCircle : state === "saving" || state === "pending" ? CircleDashed : Check;
  return (
    <span className="editor-save-wrap">
      <span
        className="editor-save-state"
        data-state={state}
        data-tooltip={label}
        aria-live="polite"
      >
        <Icon size={14} aria-hidden="true" />
        <span className={state === "error" ? undefined : "sr-only"}>{label}</span>
      </span>
      {onRetry && (
        <button type="button" className="btn btn-sm" onClick={onRetry}>
          Retry
        </button>
      )}
    </span>
  );
}
