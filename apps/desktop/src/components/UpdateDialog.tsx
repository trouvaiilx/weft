import { useEffect, useRef } from "react";
import { AlertCircle, ExternalLink } from "lucide-react";
import { openLink } from "../links";
import { releaseUrl, type Updates } from "../updates";
import { usePresence } from "./Presence";

interface UpdateDialogProps {
  version: string;
  updates: Updates;
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
}

/** Asks before anything is downloaded, then shows how far it is (`FR-057`). */
export function UpdateDialog({ version, updates, onClose, returnFocusTo }: UpdateDialogProps) {
  const { status, progress, error } = updates;
  const primaryRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const present = usePresence();
  const downloads = updates.way === "download";
  const busy = status === "downloading" || status === "installing";

  function close() {
    if (status === "installing") return;
    if (status === "downloading") updates.cancel();
    onClose();
  }
  const closeRef = useRef(close);
  closeRef.current = close;

  useEffect(() => {
    if (!present) return;
    const previousFocus =
      returnFocusTo ??
      (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    primaryRef.current?.focus();
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      closeRef.current();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  }, [returnFocusTo, present]);

  // The button that was pressed is gone or off now, and would take the focus with it.
  useEffect(() => {
    if (busy) cancelRef.current?.focus();
  }, [busy]);

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && !busy) close();
      }}
    >
      <div
        className="modal-panel update-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="update-title"
        aria-describedby="update-description"
      >
        <h2 id="update-title" className="modal-title">
          {downloads ? `Weft ${version} is here` : `Update to Weft ${version}?`}
        </h2>
        <p id="update-description" className="modal-description">
          {downloads
            ? "Download it and install it the way you installed this one. Your documents stay."
            : "Weft saves your documents, closes, and opens again as the new version."}{" "}
          <button
            type="button"
            className="settings-link"
            onClick={() => void openLink(releaseUrl(version))}
          >
            What&rsquo;s new
            <ExternalLink size={14} aria-hidden="true" />
            <span className="sr-only">, opens in your browser</span>
          </button>
        </p>

        {busy && (
          <div className="update-progress">
            <progress aria-labelledby="update-progress-text" value={progress ?? undefined} />
            <span id="update-progress-text" role="status">
              {status === "installing" ? "Installing…" : "Downloading…"}
            </span>
          </div>
        )}
        {error && (
          <div className="inline-feedback-err" role="alert">
            <AlertCircle size={14} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}

        <div className="modal-footer">
          <button
            ref={cancelRef}
            type="button"
            className="btn"
            disabled={status === "installing"}
            onClick={close}
          >
            {busy ? "Cancel" : "Not now"}
          </button>
          {downloads ? (
            <button
              ref={primaryRef}
              type="button"
              className="btn btn-primary"
              onClick={() => {
                void openLink(releaseUrl(version));
                onClose();
              }}
            >
              Open the download page
            </button>
          ) : (
            <button
              ref={primaryRef}
              type="button"
              className="btn btn-primary"
              disabled={busy}
              onClick={updates.install}
            >
              {error ? "Try again" : "Update"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
