import { useEffect, useRef, useState } from "react";
import { AlertCircle, X } from "lucide-react";
import { weftClient } from "../api/weftClient";
import type { DocumentId, DocumentSummary, IpcError } from "../types/ipc";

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
}: {
  error: IpcError | null;
  onDismissError: () => void;
  unsaved: DocumentId[];
  documents: DocumentSummary[];
  unreadableCount: number;
}) {
  const [unreadableDismissed, setUnreadableDismissed] = useState(false);
  const title =
    unsaved.length === 1 ? documents.find((d) => d.doc_id === unsaved[0])?.title : undefined;
  const what = title ? `\u201c${title}\u201d` : `${unsaved.length} documents`;

  return (
    <div className="workspace-alerts">
      {unsaved.length > 0 && (
        <Alert
          text={`Your latest changes to ${what} are not saved. The disk may be full. Weft keeps trying.`}
        />
      )}
      {error && <Alert text={error.message} onDismiss={onDismissError} />}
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

/** Stays for as long as it is true when it cannot be dismissed. */
function Alert({ text, onDismiss }: { text: string; onDismiss?: () => void }) {
  return (
    <div className="workspace-alert" role="alert">
      <div className="workspace-alert-body">
        <AlertCircle size={16} aria-hidden="true" />
        <span>{text}</span>
      </div>
      {onDismiss && (
        <button
          type="button"
          className="icon-btn"
          aria-label="Dismiss alert"
          onClick={onDismiss}
        >
          <X size={14} aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
