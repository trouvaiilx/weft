import { useEffect, useRef, useState } from "react";
import { AlertCircle, Info, X } from "lucide-react";
import { weftClient } from "../api/weftClient";
import type { DocumentId, DocumentSummary, IpcError, OpenedFiles } from "../types/ipc";

/**
 * The documents whose latest edits could not be written to disk. `onSaved` runs
 * once all of them have been written after all.
 */
export function useUnsavedDocuments(onSaved: () => void): DocumentId[] {
  const [unsaved, setUnsaved] = useState<DocumentId[]>([]);
  const onSavedRef = useRef(onSaved);
  onSavedRef.current = onSaved;

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void weftClient
      .onSaveState((docIds) => {
        if (!active) return;
        setUnsaved(docIds);
        if (docIds.length === 0) onSavedRef.current();
      })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(() => {});
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return unsaved;
}

/** How many documents on this computer cannot be read, once the list is loaded. */
export function useUnreadableCount(listLoaded: boolean): number {
  const [count, setCount] = useState(0);
  useEffect(() => {
    if (!listLoaded) return;
    let active = true;
    void weftClient
      .countUnreadableDocuments()
      .then((n) => {
        if (active) setCount(n || 0);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [listLoaded]);
  return count;
}

export function WorkspaceAlerts({
  error,
  onDismissError,
  unsaved,
  documents,
  unreadableCount,
  openedFiles,
  onDismissOpenedFiles,
}: {
  error: IpcError | null;
  onDismissError: () => void;
  unsaved: DocumentId[];
  documents: DocumentSummary[];
  unreadableCount: number;
  openedFiles: OpenedFiles | null;
  onDismissOpenedFiles: () => void;
}) {
  const [unreadableDismissed, setUnreadableDismissed] = useState(false);
  const named = (docIds: DocumentId[]) => {
    const title =
      docIds.length === 1 ? documents.find((d) => d.doc_id === docIds[0])?.title : undefined;
    return title ? `\u201c${title}\u201d` : null;
  };
  const alreadyHere =
    openedFiles?.opened.filter((d) => d.already_here).map((d) => d.doc_id) ?? [];

  return (
    <div className="workspace-alerts">
      {unsaved.length > 0 && (
        <Alert
          text={`Your latest changes to ${named(unsaved) ?? `${unsaved.length} documents`} are not saved. The disk may be full. Weft keeps trying.`}
        />
      )}
      {error && <Alert text={error.message} onDismiss={onDismissError} />}
      {openedFiles && openedFiles.failed.length > 0 && (
        <Alert
          text={
            openedFiles.failed.length === 1
              ? `\u201c${openedFiles.failed[0].name}\u201d was not opened. ${openedFiles.failed[0].message}`
              : `${openedFiles.failed.length} files were not opened: ${openedFiles.failed.map((f) => f.name).join(", ")}.`
          }
          onDismiss={onDismissOpenedFiles}
        />
      )}
      {alreadyHere.length > 0 && (
        <Alert
          note
          text={
            alreadyHere.length === 1
              ? `${named(alreadyHere) ?? "This document"} was already in Weft, so your copy is open. Nothing from the file was added to it.`
              : `${alreadyHere.length} of these documents were already in Weft. Nothing from their files was added to them.`
          }
          onDismiss={onDismissOpenedFiles}
        />
      )}
      {unreadableCount > 0 && !unreadableDismissed && (
        <Alert
          text={
            unreadableCount === 1
              ? "1 document can\u2019t be read, so it is not in the list. Its files are still on this computer."
              : `${unreadableCount} documents can\u2019t be read, so they are not in the list. Their files are still on this computer.`
          }
          onDismiss={() => setUnreadableDismissed(true)}
        />
      )}
    </div>
  );
}

/**
 * Stays for as long as it is true when it cannot be dismissed. A `note` says something that
 * is not a problem.
 */
function Alert({
  text,
  note = false,
  onDismiss,
}: {
  text: string;
  note?: boolean;
  onDismiss?: () => void;
}) {
  const Icon = note ? Info : AlertCircle;
  return (
    <div
      className={`workspace-alert${note ? " workspace-alert--note" : ""}`}
      role={note ? "status" : "alert"}
    >
      <div className="workspace-alert-body">
        <Icon size={16} aria-hidden="true" />
        <span>{text}</span>
      </div>
      {onDismiss && (
        <button
          type="button"
          className="icon-btn"
          aria-label={note ? "Dismiss" : "Dismiss alert"}
          onClick={onDismiss}
        >
          <X size={14} aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
