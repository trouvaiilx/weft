import { useEffect, useRef } from "react";
import { Trash2, X } from "lucide-react";
import type { DiffEntry, ProjectedTree, TombstoneRecord } from "../types/ipc";
import {
  DigestBadgeRow,
  DigestContributorList,
  DigestRationaleList,
} from "./ReviewDigestPanel";
import { usePresence } from "./Presence";

interface TombstoneModalProps {
  entry: DiffEntry | null;
  tombstone: TombstoneRecord | null;
  tree: ProjectedTree | null;
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
}

export function TombstoneModal({
  entry,
  tombstone,
  tree,
  onClose,
  returnFocusTo,
}: TombstoneModalProps) {
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const present = usePresence();

  useEffect(() => {
    if (!present) return;
    const fallbackTarget =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    previousFocusRef.current = returnFocusTo ?? fallbackTarget;
    closeBtnRef.current?.focus();

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onCloseRef.current();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      if (previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus();
      }
      previousFocusRef.current = null;
    };
  }, [returnFocusTo, present]);

  const nodeId = tombstone?.id ?? entry?.node_id ?? "";
  const title =
    tombstone?.title || entry?.display_title || "Deleted section";
  const lastParentId = tombstone?.last_parent_id ?? null;
  const lastParentTitle =
    entry && entry.current_path.length > 0
      ? entry.current_path.join(" / ")
      : lastParentId
        ? (tree?.nodes[lastParentId]?.title ??
          tree?.tombstones[lastParentId]?.title ??
          lastParentId.slice(0, 8))
        : "Root";

  const preservedBody = tombstone?.body ?? "";

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className="modal-panel modal-panel--wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tombstone-modal-title"
      >
        <div className="modal-header-row">
          <h2 id="tombstone-modal-title" className="modal-title">
            {title}
          </h2>
          <button
            type="button"
            className="icon-btn"
            aria-label="Dismiss deleted section details"
            data-tooltip="Close"
            onClick={onClose}
          >
            <X size={16} aria-hidden="true" />
          </button>
        </div>

        <div className="tombstone-meta-strip">
          <span className="facet-badge facet-badge--delete">
            <Trash2 size={12} aria-hidden="true" />
            <span>Deleted</span>
          </span>
          <span className="tombstone-meta-item">
            Last parent <strong>{lastParentTitle}</strong>
          </span>
          {nodeId && (
            <span className="tombstone-meta-item mono-tabular">
              Section {nodeId.slice(0, 8)}
            </span>
          )}
        </div>

        <div className="tombstone-section">
          <span className="setting-label">Preserved text</span>
          <pre className="tombstone-body">
            {preservedBody.trim()
              ? preservedBody
              : "No body content was recorded before deletion."}
          </pre>
        </div>

        {entry && (
          <div className="tombstone-section">
            <span className="setting-label">Attribution and rationale</span>
            <DigestBadgeRow
              facets={entry.facets}
              isCompoundOrConflict={entry.is_compound_or_conflict}
            />
            <DigestContributorList contributors={entry.contributors} />
            <DigestRationaleList rationales={entry.rationales} />
          </div>
        )}

        <div className="modal-footer">
          <button
            ref={closeBtnRef}
            type="button"
            className="btn"
            onClick={onClose}
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
