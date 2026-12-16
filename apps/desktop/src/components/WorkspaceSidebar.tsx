import { useEffect, useState, type FormEvent } from "react";
import { Download, FileText, Plus, Radio, Upload } from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type {
  DocumentId,
  DocumentSummary,
  NodeId,
  ProjectedTree,
  SemanticFacet,
  StudyMode,
} from "../types/ipc";
import { DocumentTree } from "./DocumentTree";

interface WorkspaceSidebarProps {
  documents: DocumentSummary[];
  activeDocId: DocumentId | null;
  projectedTree: ProjectedTree | null;
  selectedNodeId: NodeId | null;
  expandedNodeIds: Set<NodeId>;
  onToggleExpandNode: (nodeId: NodeId) => void;
  onSetExpandNode: (nodeId: NodeId, expanded: boolean) => void;
  onSelectNode: (nodeId: NodeId) => void;
  onCreateDocument: (title: string) => Promise<void>;
  onOpenDocument: (docId: DocumentId) => Promise<void>;
  onAddRootNode: (title: string) => Promise<void>;
  onExportWeft: (includeLastSeen: boolean) => Promise<void>;
  onImportWeft: () => Promise<void>;
  studyMode: StudyMode;
  facetsByNodeId: Map<NodeId, SemanticFacet[]>;
  localListenAddr: string;
  mdnsEnabled: boolean;
}

export function WorkspaceSidebar({
  documents,
  activeDocId,
  projectedTree,
  selectedNodeId,
  expandedNodeIds,
  onToggleExpandNode,
  onSetExpandNode,
  onSelectNode,
  onCreateDocument,
  onOpenDocument,
  onAddRootNode,
  onExportWeft,
  onImportWeft,
  studyMode,
  facetsByNodeId,
  localListenAddr,
  mdnsEnabled,
}: WorkspaceSidebarProps) {
  const [creatingDoc, setCreatingDoc] = useState(false);
  const [newDocTitle, setNewDocTitle] = useState("");
  const [docFormError, setDocFormError] = useState<string | null>(null);
  const [submittingDoc, setSubmittingDoc] = useState(false);
  const [includeLastSeen, setIncludeLastSeen] = useState(false);

  const [addingRoot, setAddingRoot] = useState(false);
  const [rootTitle, setRootTitle] = useState("");
  const [rootError, setRootError] = useState<string | null>(null);
  const [submittingRoot, setSubmittingRoot] = useState(false);

  useEffect(() => {
    setAddingRoot(false);
    setRootTitle("");
    setRootError(null);
    setSubmittingRoot(false);
  }, [activeDocId]);

  async function handleCreateDoc(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = newDocTitle.trim();
    if (!trimmed) {
      setDocFormError("Document title cannot be blank.");
      return;
    }
    setSubmittingDoc(true);
    setDocFormError(null);
    try {
      await onCreateDocument(trimmed);
      setNewDocTitle("");
      setCreatingDoc(false);
    } catch (err) {
      setDocFormError(getErrorMessage(err, "Could not create document."));
    } finally {
      setSubmittingDoc(false);
    }
  }

  async function handleAddRoot(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = rootTitle.trim();
    if (!trimmed) {
      setRootError("Section title cannot be blank.");
      return;
    }
    setSubmittingRoot(true);
    setRootError(null);
    try {
      await onAddRootNode(trimmed);
      setRootTitle("");
      setAddingRoot(false);
    } catch (err) {
      setRootError(getErrorMessage(err, "Could not add root section."));
    } finally {
      setSubmittingRoot(false);
    }
  }

  return (
    <aside className="workspace-sidebar" aria-label="Workspace">
      <section className="sidebar-section" aria-label="Documents">
        <div className="sidebar-header">
          <h2 className="sidebar-heading">Documents</h2>
          <div className="sidebar-header-actions">
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="New document"
              title="New document"
              aria-expanded={creatingDoc}
              onClick={() => {
                setCreatingDoc((prev) => !prev);
                setDocFormError(null);
              }}
            >
              <Plus size={16} aria-hidden="true" />
            </button>
          </div>
        </div>

        {creatingDoc && (
          <form className="new-doc-form" onSubmit={handleCreateDoc}>
            <label htmlFor="new-doc-title-input" className="sr-only">
              New document title
            </label>
            <input
              id="new-doc-title-input"
              type="text"
              className="field-input field-input--compact"
              placeholder="Document title"
              value={newDocTitle}
              onChange={(e) => {
                setNewDocTitle(e.target.value);
                if (docFormError) setDocFormError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.stopPropagation();
                  setCreatingDoc(false);
                  setNewDocTitle("");
                  setDocFormError(null);
                }
              }}
              autoFocus
              disabled={submittingDoc}
            />
            {docFormError && (
              <span className="inline-feedback-err" role="alert">
                {docFormError}
              </span>
            )}
            <div className="new-doc-form-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  setCreatingDoc(false);
                  setNewDocTitle("");
                  setDocFormError(null);
                }}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingDoc}
              >
                Create
              </button>
            </div>
          </form>
        )}

        <ul className="doc-list" aria-label="Document list">
          {documents.length === 0 ? (
            <li className="tree-empty">
              No documents yet. Create one or import a .weft archive.
            </li>
          ) : (
            documents.map((doc) => {
              const isActive = doc.doc_id === activeDocId;
              const unreviewedCount =
                typeof doc.review_state === "object" &&
                "Unreviewed" in doc.review_state
                  ? doc.review_state.Unreviewed.unreviewed_change_count
                  : null;

              return (
                <li key={doc.doc_id}>
                  <button
                    type="button"
                    className={`doc-list-item${isActive ? " doc-list-item--active" : ""}`}
                    aria-current={isActive ? "true" : undefined}
                    title={doc.title}
                    onClick={() => onOpenDocument(doc.doc_id)}
                  >
                    <span className="doc-list-title">
                      <FileText size={16} aria-hidden="true" />
                      <span className="doc-list-title-text">{doc.title}</span>
                    </span>

                    {studyMode === "Review" && unreviewedCount !== null && (
                      <span
                        className="doc-badge doc-badge--unreviewed"
                        data-review-badge="unreviewed"
                        title={`${unreviewedCount} unreviewed ${unreviewedCount === 1 ? "change" : "changes"}`}
                      >
                        <span className="sr-only">Unreviewed · </span>
                        {unreviewedCount}
                      </span>
                    )}

                    {studyMode === "Review" && doc.review_state === "Synced" && (
                      <span className="doc-badge doc-badge--synced">Synced</span>
                    )}
                  </button>
                </li>
              );
            })
          )}
        </ul>

        <div className="archive-bar">
          <div className="archive-bar-actions">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={onImportWeft}
            >
              <Upload size={14} aria-hidden="true" />
              <span>Import .weft</span>
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              disabled={!activeDocId}
              onClick={() => onExportWeft(includeLastSeen)}
            >
              <Download size={14} aria-hidden="true" />
              <span>Export .weft</span>
            </button>
          </div>
          <label className="archive-option">
            <input
              type="checkbox"
              checked={includeLastSeen}
              onChange={(e) => setIncludeLastSeen(e.target.checked)}
            />
            <span title="Adds your private last-seen review point to the exported archive">
              Include my review frontier
            </span>
          </label>
        </div>
      </section>

      <section className="sidebar-section sidebar-section--tree" aria-label="Outline">
        <div className="sidebar-header">
          <h2 className="sidebar-heading">Outline</h2>
          <button
            type="button"
            className="icon-btn icon-btn--square"
            aria-label="Add root"
            title="Add top-level section"
            aria-expanded={addingRoot}
            disabled={!activeDocId}
            onClick={() => {
              setAddingRoot((prev) => !prev);
              setRootError(null);
            }}
          >
            <Plus size={16} aria-hidden="true" />
          </button>
        </div>

        {addingRoot && (
          <form className="new-doc-form" onSubmit={handleAddRoot}>
            <label htmlFor="sidebar-new-root-title" className="sr-only">
              Root section title
            </label>
            <input
              id="sidebar-new-root-title"
              type="text"
              className="field-input field-input--compact"
              placeholder="Section title"
              value={rootTitle}
              onChange={(e) => {
                setRootTitle(e.target.value);
                if (rootError) setRootError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.stopPropagation();
                  setAddingRoot(false);
                  setRootTitle("");
                  setRootError(null);
                }
              }}
              autoFocus
              disabled={submittingRoot}
            />
            {rootError && (
              <span className="inline-feedback-err" role="alert">
                {rootError}
              </span>
            )}
            <div className="new-doc-form-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                disabled={submittingRoot}
                onClick={() => {
                  setAddingRoot(false);
                  setRootTitle("");
                  setRootError(null);
                }}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={submittingRoot}
              >
                Add
              </button>
            </div>
          </form>
        )}

        <div className="tree-scroll-container">
          {!activeDocId || !projectedTree ? (
            <div className="tree-empty">
              Open a document to see its outline.
            </div>
          ) : projectedTree.roots.length === 0 ? (
            <div className="tree-empty">
              No sections yet. Use + to add the first one.
            </div>
          ) : (
            <DocumentTree
              tree={projectedTree}
              selectedNodeId={selectedNodeId}
              expandedIds={expandedNodeIds}
              onToggleExpand={onToggleExpandNode}
              onSetExpanded={onSetExpandNode}
              onSelectNode={onSelectNode}
              studyMode={studyMode}
              facetsByNodeId={facetsByNodeId}
            />
          )}
        </div>
      </section>

      <footer className="sidebar-footer">
        <span className="sidebar-footer-endpoint" title="This device's LAN listen endpoint">
          <span className="status-dot" aria-hidden="true" />
          <code className="mono-tabular">{localListenAddr}</code>
        </span>
        <span className="sidebar-footer-mode">
          <Radio size={14} aria-hidden="true" />
          <span>{mdnsEnabled ? "mDNS on" : "Manual LAN"}</span>
        </span>
      </footer>
    </aside>
  );
}
