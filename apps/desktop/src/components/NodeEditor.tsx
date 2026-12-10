import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronRight,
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
          <h2>Open or create a document</h2>
          <p>
            Choose a document in the Workspace sidebar, create a new document, or import
            a portable <code className="mono-tabular">.weft</code> archive to begin.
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
          <h2>{docTitle ?? "Untitled Document"}</h2>
          <p>
            {tree.roots.length === 0
              ? "This document has no sections yet. Add a root section to start writing."
              : "Select a section from the outline tree to edit its title and content."}
          </p>
          {!emptyAddingRoot ? (
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                setEmptyAddingRoot(true);
                setEmptyAddError(null);
              }}
            >
              <Plus size={14} aria-hidden="true" />
              <span>Add root section</span>
            </button>
          ) : (
            <form
              className="inline-panel"
              style={{ width: "100%", textAlign: "left" }}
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
                  className="btn btn-sm"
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
      setRationaleStatus("Rationale checkpoint saved.");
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

  return (
    <main className="node-editor" aria-label="Editor" data-doc-id={docId}>
      <div className="node-editor-inner">
        <div className="editor-meta-row">
          <nav className="editor-breadcrumb" aria-label="Section path">
            <span>{docTitle ?? "Document"}</span>
            {breadcrumb.map((crumb) => (
              <span
                key={crumb.id}
                style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
              >
                <ChevronRight size={12} aria-hidden="true" />
                <button
                  type="button"
                  className="icon-btn"
                  style={{ height: 22, padding: "0 5px" }}
                  onClick={() => onSelectNode(crumb.id)}
                >
                  {crumb.title}
                </button>
              </span>
            ))}
          </nav>

          <div className="editor-save-wrap">
            <span
              className={`editor-save-state${saveIndicator === "error" ? " editor-save-state--error" : ""}`}
              aria-live="polite"
            >
              {saveIndicator === "saving"
                ? "Saving edits..."
                : saveIndicator === "error"
                  ? "Unsaved — retry needed"
                  : tree.has_uncommitted_ops
                    ? "Auto-commit pending"
                    : saveIndicator === "saved"
                      ? "Saved locally"
                      : "Synced to local store"}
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
            className="btn"
            disabled={!isTitleDirty || draftTitle.trim() === ""}
          >
            <Check size={13} aria-hidden="true" />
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
              className="btn btn-sm"
              onClick={() => {
                setAddFormParent(null);
                setAddError(null);
              }}
            >
              <Plus size={13} aria-hidden="true" />
              <span>Add root</span>
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                setAddFormParent(node.id);
                setAddError(null);
              }}
            >
              <Plus size={13} aria-hidden="true" />
              <span>Add child</span>
            </button>
          </div>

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
              <option value="__root__">Top-level (Root)</option>
              {validMoveParents.map((opt) => (
                <option key={opt.id} value={opt.id}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          <div className="editor-toolbar-group">
            <button
              type="button"
              className="btn btn-sm"
              disabled={siblingIndex <= 0}
              onClick={() => void handleMoveUp()}
            >
              <ArrowUp size={13} aria-hidden="true" />
              <span>Move up</span>
            </button>
            <button
              type="button"
              className="btn btn-sm"
              disabled={siblingIndex < 0 || siblingIndex >= siblings.length - 1}
              onClick={() => void handleMoveDown()}
            >
              <ArrowDown size={13} aria-hidden="true" />
              <span>Move down</span>
            </button>
          </div>

          <button
            type="button"
            className="btn btn-sm btn-danger-ghost"
            style={{ marginLeft: "auto" }}
            onClick={() => setConfirmDelete(true)}
          >
            <Trash2 size={13} aria-hidden="true" />
            <span>Delete subtree</span>
          </button>
        </div>

        {addFormParent !== undefined && (
          <form className="inline-panel" onSubmit={handleCreateSection}>
            <span className="setting-label">
              {addFormParent === null
                ? "New root section"
                : `New child section under "${node.title}"`}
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
                className="btn btn-sm"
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
            <span>
              Delete &ldquo;{node.title}&rdquo;
              {descendantCount > 0
                ? ` and ${descendantCount} child section${descendantCount === 1 ? "" : "s"}`
                : ""}
              ? This creates a recoverable tombstone in document history.
            </span>
            <div className="inline-panel-row">
              <button
                type="button"
                className="btn btn-danger btn-sm"
                disabled={deleting}
                onClick={() => void handleConfirmDelete()}
              >
                {deleting ? "Deleting..." : "Confirm delete"}
              </button>
              <button
                type="button"
                className="btn btn-sm"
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
            placeholder="Write plain-text specification notes, outlines, or technical details..."
            onChange={(e) => void handleBodyChange(e.target.value)}
          />
        </div>

        <form className="rationale-panel" onSubmit={handleRationaleSubmit}>
          <div className="rationale-actions">
            <h3 className="rationale-heading">Checkpoint / Add rationale note</h3>
            <span className="rationale-meta mono-tabular">
              Baseline: {baselineShort}
            </span>
          </div>

          <label htmlFor="rationale-note-input" className="sr-only">
            Rationale note
          </label>
          <textarea
            id="rationale-note-input"
            rows={2}
            className="field-textarea"
            placeholder="Optional: explain why these structural or prose changes were made for collaborators..."
            value={rationaleNote}
            onChange={(e) => {
              setRationaleNote(e.target.value);
              if (rationaleError) setRationaleError(null);
              if (rationaleStatus) setRationaleStatus(null);
            }}
            disabled={savingCheckpoint}
          />

          <div className="rationale-actions">
            <div>
              {rationaleError && (
                <span className="inline-feedback-err" role="alert">
                  {rationaleError}
                </span>
              )}
              {rationaleStatus && (
                <span className="inline-feedback-ok">{rationaleStatus}</span>
              )}
            </div>
            <button
              type="submit"
              className="btn btn-sm"
              disabled={savingCheckpoint}
            >
              <GitCommitHorizontal size={13} aria-hidden="true" />
              <span>
                {savingCheckpoint ? "Saving..." : "Save rationale checkpoint"}
              </span>
            </button>
          </div>
        </form>
      </div>
    </main>
  );
}
