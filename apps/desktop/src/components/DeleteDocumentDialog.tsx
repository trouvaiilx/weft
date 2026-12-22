import { useEffect, useRef, useState } from "react";
import { AlertCircle, CheckCircle2, FileOutput, Trash2 } from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type { DocumentSummary } from "../types/ipc";
import { ChargeButton } from "./ChargeButton";
import { usePresence } from "./Presence";

interface DeleteDocumentDialogProps {
  document: DocumentSummary;
  onCancel: () => void;
  /** Saves a .weft copy first; resolves `false` when the save picker was dismissed. */
  onExport: () => Promise<boolean>;
  /** Deletes the document; the caller closes the dialog and moves focus on success. */
  onConfirm: () => Promise<void>;
  returnFocusTo?: HTMLElement | null;
}

/**
 * Confirms removing a document from this computer only (`FR-034`, `ADR-0009`).
 * Cancel holds the initial focus and Delete has to fill up first, so neither a
 * key nor a stray click deletes by accident.
 */
export function DeleteDocumentDialog({
  document: doc,
  onCancel,
  onExport,
  onConfirm,
  returnFocusTo,
}: DeleteDocumentDialogProps) {
  const cancelBtnRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const restoreFocusRef = useRef(true);
  const deletingRef = useRef(false);
  const onCancelRef = useRef(onCancel);
  onCancelRef.current = onCancel;

  const [busy, setBusy] = useState<"export" | "delete" | null>(null);
  const [exported, setExported] = useState(false);
  const [error, setError] = useState<string | null>(null);
  deletingRef.current = busy === "delete";
  const present = usePresence();

  useEffect(() => {
    if (!present) return;
    previousFocusRef.current =
      returnFocusTo ??
      (window.document.activeElement instanceof HTMLElement
        ? window.document.activeElement
        : null);
    cancelBtnRef.current?.focus();

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !deletingRef.current) {
        event.stopPropagation();
        onCancelRef.current();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      if (restoreFocusRef.current && previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus();
      }
      previousFocusRef.current = null;
    };
  }, [returnFocusTo, present]);

  async function handleExport() {
    if (busy) return;
    setBusy("export");
    setError(null);
    try {
      if (await onExport()) setExported(true);
    } catch (err) {
      setError(getErrorMessage(err, "Could not export a .weft copy."));
    } finally {
      setBusy(null);
    }
  }

  async function handleDelete() {
    if (busy) return;
    setBusy("delete");
    setError(null);
    restoreFocusRef.current = false;
    try {
      await onConfirm();
    } catch (err) {
      restoreFocusRef.current = true;
      setError(getErrorMessage(err, "Could not delete the document."));
      setBusy(null);
    }
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && busy !== "delete") onCancel();
      }}
    >
      <div
        className="modal-panel delete-doc-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="delete-doc-title"
        aria-describedby="delete-doc-description"
      >
        <h2 id="delete-doc-title" className="modal-title delete-doc-title">
          Delete &ldquo;{doc.title}&rdquo; from this computer?
        </h2>

        <div id="delete-doc-description" className="delete-doc-body">
          <p className="modal-description">
            It is removed from this computer only. Peers who already have a copy keep
            theirs. This can&rsquo;t be undone.
          </p>
          {doc.shared_for_session && (
            <p className="modal-description">
              It is shared on your local network right now. Weft stops sharing it first.
            </p>
          )}
        </div>

        <div className="delete-doc-export">
          {exported ? (
            <span className="inline-feedback-ok" role="status">
              <CheckCircle2 size={14} aria-hidden="true" />
              <span>Saved a .weft copy.</span>
            </span>
          ) : (
            <p className="delete-doc-export-text">
              To keep your own copy, export a .weft file first.
            </p>
          )}
          <button
            type="button"
            className="btn btn-sm"
            disabled={busy !== null}
            onClick={() => void handleExport()}
          >
            <FileOutput size={14} aria-hidden="true" />
            <span>{busy === "export" ? "Exporting…" : "Export .weft first…"}</span>
          </button>
        </div>

        {error && (
          <div className="inline-feedback-err" role="alert">
            <AlertCircle size={14} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}

        <div className="modal-footer delete-doc-footer">
          <button
            ref={cancelBtnRef}
            type="button"
            className="btn"
            disabled={busy === "delete"}
            onClick={onCancel}
          >
            Cancel
          </button>
          <ChargeButton
            disabled={busy !== null}
            readyText="You can delete the document now."
            onPress={() => void handleDelete()}
          >
            <Trash2 size={14} aria-hidden="true" />
            <span>{busy === "delete" ? "Deleting…" : "Delete from this computer"}</span>
          </ChargeButton>
        </div>
      </div>
    </div>
  );
}
