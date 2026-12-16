import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronRight,
  CornerDownRight,
  GitCommitHorizontal,
  Plus,
  Trash2,
} from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type { DocumentId, NodeId, ProjectedNode, ProjectedTree } from "../types/ipc";

interface NodeEditorProps {
  docId: DocumentId | null;
  docTitle: string | null;
  tree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  checkpointBaselineHeads: string[] | null;
  onSelectNode: (nodeId: NodeId) => void;
  onAddNode: (parentId: NodeId | null, title: string) => Promise<void>;
  onEditBody: (nodeId: NodeId, body: string) => Promise<void>;
  onRenameNode: (nodeId: NodeId, title: string) => Promise<void>;
  onDeleteSubtree: (nodeId: NodeId) => Promise<void>;
  onMoveNode: (nodeId: NodeId, newParent: NodeId | null) => Promise<void>;
  onReorderNode: (
    nodeId: NodeId,
    prevSibling: NodeId | null,
    nextSibling: NodeId | null
  ) => Promise<void>;
  onAddRationaleCheckpoint: (note: string) => Promise<void>;
}

function collectSubtreeIds(tree: ProjectedTree, rootId: NodeId): Set<NodeId> {
  const result = new Set<NodeId>();
  const stack = [rootId];
  while (stack.length > 0) {
    const id = stack.pop();
    if (!id || result.has(id)) continue;
    result.add(id);
    const current: ProjectedNode | undefined = tree.nodes[id];
    if (current) {
      for (const childId of current.children) {
        stack.push(childId);
      }
    }
  }
  return result;
}

function buildBreadcrumb(tree: ProjectedTree, nodeId: NodeId): ProjectedNode[] {
  const trail: ProjectedNode[] = [];
  const seen = new Set<NodeId>();
  let cursor: NodeId | null = nodeId;
  while (cursor && !seen.has(cursor)) {
    seen.add(cursor);
    const current: ProjectedNode | undefined = tree.nodes[cursor];
    if (!current) break;
    trail.unshift(current);
    cursor = current.parent_id;
  }
  return trail;
}

export function NodeEditor(props: NodeEditorProps) {
  const { docId, docTitle, tree, selectedNodeId, onAddNode } = props;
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

  if (!docId || !tree) {
    return (
      <main className="node-editor" aria-label="Editor">
        <div className="editor-empty">
          <h2>No document open</h2>
          <p>
            Pick a document in the sidebar, create a new one, or import a{" "}
            <code className="mono-tabular">.weft</code> archive from a collaborator.
          </p>
        </div>
      </main>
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
      <main className="node-editor" aria-label="Editor">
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
              <label htmlFor="empty-new-section-title" className="setting-label">
                New section title
              </label>
              <div className="inline-panel-row">
                <input
                  id="empty-new-section-title"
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
      </main>
    );
  }

  return <NodeEditorDetail key={`${docId}:${node.id}`} {...props} docId={docId} tree={tree} node={node} />;
}

interface NodeEditorDetailProps extends Omit<NodeEditorProps, "docId" | "tree"> {
  docId: DocumentId;
  tree: ProjectedTree;
  node: ProjectedNode;
}

function NodeEditorDetail({
  docId,
  docTitle,
  tree,
  node,
  checkpointBaselineHeads,
  onSelectNode,
  onAddNode,
  onEditBody,
  onRenameNode,
  onDeleteSubtree,
  onMoveNode,
  onReorderNode,
  onAddRationaleCheckpoint,
}: NodeEditorDetailProps) {
  const [draftTitle, setDraftTitle] = useState(node.title);
  const [draftBody, setDraftBody] = useState(node.body);

  const prevPropTitleRef = useRef(node.title);
  const prevPropBodyRef = useRef(node.body);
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

  useEffect(() => {
    if (node.body !== prevPropBodyRef.current) {
      prevPropBodyRef.current = node.body;
      if (!bodyDirtyRef.current) {
        setDraftBody(node.body);
      }
    }
  }, [node.body]);

  const [saveIndicator, setSaveIndicator] = useState<
    "idle" | "saving" | "saved" | "error"
  >("idle");
  const [titleError, setTitleError] = useState<string | null>(null);

  const [addFormParent, setAddFormParent] = useState<NodeId | null | undefined>(
    undefined
  );
  const [newSectionTitle, setNewSectionTitle] = useState("");
  const [addError, setAddError] = useState<string | null>(null);
  const [submittingAdd, setSubmittingAdd] = useState(false);

  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const [rationaleNote, setRationaleNote] = useState("");
  const [rationaleStatus, setRationaleStatus] = useState<string | null>(null);
  const [rationaleError, setRationaleError] = useState<string | null>(null);
  const [savingCheckpoint, setSavingCheckpoint] = useState(false);

  const breadcrumb = useMemo(() => buildBreadcrumb(tree, node.id), [tree, node.id]);

  const siblings = useMemo(() => {
    if (node.parent_id && tree.nodes[node.parent_id]) {
      return tree.nodes[node.parent_id].children;
    }
    return tree.roots;
  }, [tree, node.parent_id]);

  const siblingIndex = siblings.indexOf(node.id);

  const validMoveParents = useMemo(() => {
    const excluded = collectSubtreeIds(tree, node.id);
    const ordered: Array<{ id: NodeId; label: string }> = [];
    const walk = (ids: NodeId[], prefix: string[]) => {
      for (const id of ids) {
        const candidate: ProjectedNode | undefined = tree.nodes[id];
        if (!candidate) continue;
        const path = [...prefix, candidate.title];
        if (!excluded.has(id)) {
          ordered.push({ id, label: path.join(" / ") });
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

  async function handleBodyChange(nextBody: string) {
    const seq = ++bodyEditSeqRef.current;
    bodyDirtyRef.current = true;
    setDraftBody(nextBody);
    setSaveIndicator("saving");
    try {
      await onEditBody(node.id, nextBody);
      if (!mountedRef.current || seq !== bodyEditSeqRef.current) {
        return;
      }
      bodyDirtyRef.current = false;
      setSaveIndicator("saved");
    } catch {
      if (!mountedRef.current || seq !== bodyEditSeqRef.current) {
        return;
      }
      setSaveIndicator("error");
    }
  }

  async function handleCreateSection(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (addFormParent === undefined) return;
    const trimmed = newSectionTitle.trim();
    if (!trimmed) {
      setAddError("Section title cannot be blank.");
      return;
    }
    setSubmittingAdd(true);
    setAddError(null);
    try {
      await onAddNode(addFormParent, trimmed);
      setNewSectionTitle("");
      setAddFormParent(undefined);
    } catch (err) {
      setAddError(getErrorMessage(err, "Could not add section."));
    } finally {
      setSubmittingAdd(false);
    }
  }

  async function handleMoveUp() {
    if (siblingIndex <= 0) return;
    const prevSibling = siblingIndex >= 2 ? siblings[siblingIndex - 2] : null;
    const nextSibling = siblings[siblingIndex - 1];
    await onReorderNode(node.id, prevSibling, nextSibling);
  }

  async function handleMoveDown() {
    if (siblingIndex < 0 || siblingIndex >= siblings.length - 1) return;
    const prevSibling = siblings[siblingIndex + 1];
    const nextSibling =
      siblingIndex + 2 < siblings.length ? siblings[siblingIndex + 2] : null;
    await onReorderNode(node.id, prevSibling, nextSibling);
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

  return (
    <main className="node-editor" aria-label="Editor" data-doc-id={docId}>
      <div className="node-editor-inner">
        <div className="editor-meta-row">
          <nav className="editor-breadcrumb" aria-label="Section path">
            <span className="editor-breadcrumb-doc">{docTitle ?? "Document"}</span>
            {breadcrumb.map((crumb, index) => (
              <span key={crumb.id} className="editor-breadcrumb-step">
                <ChevronRight size={12} aria-hidden="true" />
                <button
                  type="button"
                  className="editor-breadcrumb-btn"
                  aria-current={index === breadcrumb.length - 1 ? "page" : undefined}
                  onClick={() => onSelectNode(crumb.id)}
                >
                  {crumb.title}
                </button>
              </span>
            ))}
          </nav>

          <div className="editor-save-wrap">
            <span
              className="editor-save-state"
              data-state={saveState}
              aria-live="polite"
            >
              <span className="editor-save-dot" aria-hidden="true" />
              {saveLabel}
            </span>
            {saveIndicator === "error" && (
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void handleBodyChange(draftBody)}
              >
                Retry
              </button>
            )}
          </div>
        </div>

        <form className="editor-title-row" onSubmit={handleTitleSubmit}>
          <label htmlFor="node-title-input" className="sr-only">
            Node title
          </label>
          <input
            id="node-title-input"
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
            }}
            onBlur={() => {
              if (draftTitle.trim() && draftTitle.trim() !== node.title) {
                void handleTitleSubmit();
              }
            }}
          />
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
          <div className="editor-toolbar-group">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              data-active={addFormParent === null ? "true" : undefined}
              onClick={() => {
                setAddFormParent(null);
                setAddError(null);
              }}
            >
              <Plus size={14} aria-hidden="true" />
              <span>Add root</span>
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              data-active={addFormParent === node.id ? "true" : undefined}
              onClick={() => {
                setAddFormParent(node.id);
                setAddError(null);
              }}
            >
              <CornerDownRight size={14} aria-hidden="true" />
              <span>Add child</span>
            </button>
          </div>

          <span className="editor-toolbar-divider" aria-hidden="true" />

          <div className="editor-toolbar-group">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Move up"
              title="Move up"
              disabled={siblingIndex <= 0}
              onClick={() => void handleMoveUp()}
            >
              <ArrowUp size={16} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Move down"
              title="Move down"
              disabled={siblingIndex < 0 || siblingIndex >= siblings.length - 1}
              onClick={() => void handleMoveDown()}
            >
              <ArrowDown size={16} aria-hidden="true" />
            </button>
          </div>

          <span className="editor-toolbar-divider" aria-hidden="true" />

          <div className="editor-parent-control">
            <label htmlFor="node-parent-select">Parent</label>
            <select
              id="node-parent-select"
              className="field-select editor-parent-select"
              value={node.parent_id ?? "__root__"}
              onChange={(e) => {
                const nextVal = e.target.value;
                void onMoveNode(node.id, nextVal === "__root__" ? null : nextVal);
              }}
            >
              <option value="__root__">Top level</option>
              {validMoveParents.map((opt) => (
                <option key={opt.id} value={opt.id}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            className="btn btn-ghost btn-sm btn-danger-ghost editor-toolbar-delete"
            aria-label="Delete subtree"
            title={
              descendantCount > 0
                ? `Delete this section and ${descendantCount} child section${descendantCount === 1 ? "" : "s"}`
                : "Delete this section"
            }
            data-active={confirmDelete ? "true" : undefined}
            onClick={() => setConfirmDelete(true)}
          >
            <Trash2 size={14} aria-hidden="true" />
            <span>Delete</span>
          </button>
        </div>

        {addFormParent !== undefined && (
          <form className="inline-panel" onSubmit={handleCreateSection}>
            <span className="setting-label">
              {addFormParent === null
                ? "New top-level section"
                : `New section inside \u201c${node.title}\u201d`}
            </span>
            <div className="inline-panel-row">
              <label htmlFor="new-section-title-input" className="sr-only">
                New section title
              </label>
              <input
                id="new-section-title-input"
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
                    setAddFormParent(undefined);
                    setNewSectionTitle("");
                    setAddError(null);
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
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  setAddFormParent(undefined);
                  setNewSectionTitle("");
                  setAddError(null);
                }}
              >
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
          <label htmlFor="node-body-editor" className="sr-only">
            Node content
          </label>
          <textarea
            id="node-body-editor"
            className="editor-body-textarea"
            value={draftBody}
            placeholder="Write this section in plain text"
            onChange={(e) => void handleBodyChange(e.target.value)}
          />
        </div>

        <form className="rationale-panel" onSubmit={handleRationaleSubmit}>
          <div className="rationale-head">
            <h3 className="rationale-heading">
              <GitCommitHorizontal size={14} aria-hidden="true" />
              <span>Checkpoint / Add rationale note</span>
            </h3>
            <span
              className="rationale-meta mono-tabular"
              title="Changes since this head are covered by the next checkpoint"
            >
              Baseline {baselineShort}
            </span>
          </div>
          <p className="rationale-hint">
            Optional. Collaborators see this note next to your changes in their review
            digest.
          </p>

          <label htmlFor="rationale-note-input" className="sr-only">
            Rationale note
          </label>
          <textarea
            id="rationale-note-input"
            rows={2}
            className="field-textarea"
            placeholder="Why did these changes happen?"
            value={rationaleNote}
            onChange={(e) => {
              setRationaleNote(e.target.value);
              if (rationaleError) setRationaleError(null);
              if (rationaleStatus) setRationaleStatus(null);
            }}
            disabled={savingCheckpoint}
          />

          <div className="rationale-actions">
            <div className="rationale-feedback">
              {rationaleError && (
                <span className="inline-feedback-err" role="alert">
                  {rationaleError}
                </span>
              )}
              {rationaleStatus && (
                <span className="inline-feedback-ok" role="status">
                  <Check size={14} aria-hidden="true" />
                  {rationaleStatus}
                </span>
              )}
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
    </main>
  );
}
