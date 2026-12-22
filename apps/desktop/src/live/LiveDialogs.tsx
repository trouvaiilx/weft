import { useEffect, useRef, useState, type FormEvent } from "react";
import { AlertCircle, Check, Copy, KeyRound, LogIn, RefreshCw, Square } from "lucide-react";
import { getErrorMessage, weftClient } from "../api/weftClient";
import { usePresence } from "../components/Presence";
import type { DocumentId, InvitePreview } from "../types/ipc";
import { firstName } from "./identity";

/** Escape closes, focus returns where it was; shared by both dialogs. */
/**
 * `returnFocusTo` is what opened the dialog: the workspace goes inert as the
 * dialog mounts, which blurs it before this can look. Going live replaces the
 * button that was pressed, so the pane header's live button stands in for it.
 */
function useDialogFocus(
  onClose: () => void,
  initial: React.RefObject<HTMLElement | null>,
  returnFocusTo: HTMLElement | null | undefined
) {
  const present = usePresence();
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const returnFocusRef = useRef(returnFocusTo);
  returnFocusRef.current = returnFocusTo;
  useEffect(() => {
    if (!present) return;
    const previous =
      returnFocusRef.current ??
      (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    initial.current?.focus();
    // Opened from a menu, the menu hands focus back to its trigger as it closes;
    // take it again once that has happened.
    const frame = window.requestAnimationFrame(() => {
      const target = initial.current;
      if (target && !target.closest("[role=dialog]")?.contains(document.activeElement)) {
        target.focus();
      }
    });
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onCloseRef.current();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => {
      window.cancelAnimationFrame(frame);
      window.removeEventListener("keydown", onKey);
      const target = previous?.isConnected
        ? previous
        : document.querySelector<HTMLElement>('[data-focus-anchor="live"]');
      target?.focus();
    };
  }, [present, initial]);
}

interface InviteDialogProps {
  docId: DocumentId;
  docTitle: string;
  code: string;
  /** Whose session this is, when this computer joined it with their code. */
  invitedBy?: string | null;
  /** The code changed (reset). */
  onCodeChange: (code: string) => void;
  onStopLive: () => void;
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
}

/**
 * The invite for a live document (`FR-038`): the code to send, and a way to
 * replace it when it went somewhere it should not have.
 */
export function InviteDialog({
  docId,
  docTitle,
  code,
  invitedBy,
  onCodeChange,
  onStopLive,
  onClose,
  returnFocusTo,
}: InviteDialogProps) {
  const copyRef = useRef<HTMLButtonElement>(null);
  const [copied, setCopied] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useDialogFocus(onClose, copyRef, returnFocusTo);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2000);
    return () => window.clearTimeout(timer);
  }, [copied]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setError(null);
    } catch {
      setError("Could not copy. Select the code and copy it yourself.");
    }
  }

  async function reset() {
    setBusy(true);
    setError(null);
    try {
      onCodeChange(await weftClient.liveResetInvite(docId));
      setConfirmReset(false);
      setCopied(false);
    } catch (err) {
      setError(getErrorMessage(err, "Could not make a new invite."));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className="modal-panel live-invite-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="live-invite-title"
        aria-describedby="live-invite-description"
      >
        <h2 id="live-invite-title" className="modal-title">
          Invite people to &ldquo;{docTitle}&rdquo;
        </h2>
        <p id="live-invite-description" className="modal-description">
          Anyone with this code can join and edit while the document is live, on this
          network or over the internet. Send it privately. They choose <strong>Join</strong>{" "}
          beside Documents in their Weft and paste it there. Keep Weft open while they join.
        </p>

        <div className="live-code-row">
          <textarea
            className="field-input live-code"
            readOnly
            value={code}
            rows={3}
            aria-label="Invite code"
            spellCheck={false}
            onFocus={(e) => e.currentTarget.select()}
          />
          <button ref={copyRef} type="button" className="btn btn-primary" onClick={() => void copy()}>
            {copied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
            <span>{copied ? "Copied" : "Copy code"}</span>
          </button>
        </div>

        {confirmReset ? (
          <div className="inline-panel live-reset-confirm" role="group" aria-label="Make a new invite">
            <p className="inline-panel-text">
              {invitedBy
                ? `You leave the session ${firstName(invitedBy)} invited you to and start your own. People here can join you once you send them the new code.`
                : "The current code stops working and everyone here is disconnected from you until you send them the new one."}
            </p>
            <div className="inline-panel-row">
              <button type="button" className="btn btn-sm" disabled={busy} onClick={() => void reset()}>
                <RefreshCw size={14} aria-hidden="true" />
                <span>{busy ? "Making…" : "Make a new invite"}</span>
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                disabled={busy}
                onClick={() => setConfirmReset(false)}
              >
                Cancel
              </button>
            </div>
          </div>
        ) : null}

        {error && (
          <div className="inline-feedback-err" role="alert">
            <AlertCircle size={14} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}

        <div className="modal-footer live-invite-footer">
          <button type="button" className="btn btn-ghost btn-sm" onClick={onStopLive}>
            <Square size={12} aria-hidden="true" />
            <span>Stop live</span>
          </button>
          {!confirmReset && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => setConfirmReset(true)}>
              <RefreshCw size={14} aria-hidden="true" />
              <span>New invite…</span>
            </button>
          )}
          <button type="button" className="btn" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}

interface JoinLiveDialogProps {
  onClose: () => void;
  /** Joined: the document is here and open. */
  onJoined: (docId: DocumentId) => void;
  returnFocusTo?: HTMLElement | null;
}

/** Paste an invite, see what it is for, join (`FR-038`). */
export function JoinLiveDialog({ onClose, onJoined, returnFocusTo }: JoinLiveDialogProps) {
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const [code, setCode] = useState("");
  const [preview, setPreview] = useState<InvitePreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [joining, setJoining] = useState(false);
  useDialogFocus(() => {
    if (!joining) onClose();
  }, inputRef, returnFocusTo);

  // Reading an invite is local: nothing is contacted until Join.
  useEffect(() => {
    const trimmed = code.trim();
    setPreview(null);
    if (!trimmed) {
      setError(null);
      return;
    }
    let active = true;
    const timer = window.setTimeout(() => {
      void weftClient
        .previewInvite(trimmed)
        .then((next) => {
          if (!active) return;
          setPreview(next);
          setError(null);
        })
        .catch((err) => {
          if (active) setError(getErrorMessage(err, "That is not a Weft invite code."));
        });
    }, 150);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [code]);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!preview || joining) return;
    setJoining(true);
    setError(null);
    try {
      const docId = await weftClient.liveJoin(code.trim());
      onJoined(docId);
    } catch (err) {
      setError(getErrorMessage(err, "Could not join the live document."));
      setJoining(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && !joining) onClose();
      }}
    >
      <form
        className="modal-panel live-join-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="live-join-title"
        onSubmit={(event) => void handleSubmit(event)}
        noValidate
      >
        <h2 id="live-join-title" className="modal-title">
          Join a live document
        </h2>
        <p className="modal-description">
          Paste the invite code someone sent you. The document is copied to this computer and
          stays yours when the session ends.
        </p>

        <label htmlFor="live-join-code" className="setting-label">
          Invite code
        </label>
        <textarea
          ref={inputRef}
          id="live-join-code"
          className="field-input live-code"
          rows={3}
          spellCheck={false}
          placeholder="weft:…"
          value={code}
          disabled={joining}
          aria-invalid={error ? "true" : undefined}
          aria-describedby={error ? "live-join-error" : preview ? "live-join-preview" : undefined}
          onChange={(e) => setCode(e.target.value)}
        />

        {preview && !error && (
          <p id="live-join-preview" className="live-join-preview" role="status">
            {preview.already_here ? (
              <>
                &ldquo;{preview.title}&rdquo; from {preview.inviter_name} is already on this
                computer. Joining connects it and brings in their changes.
              </>
            ) : (
              <>
                &ldquo;{preview.title}&rdquo;, shared by {preview.inviter_name}.
              </>
            )}
          </p>
        )}

        {error && (
          <div id="live-join-error" className="inline-feedback-err" role="alert">
            <AlertCircle size={14} aria-hidden="true" />
            <span>{error}</span>
          </div>
        )}

        <div className="modal-footer">
          <button type="button" className="btn" disabled={joining} onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="btn btn-primary" disabled={!preview || joining}>
            <LogIn size={14} aria-hidden="true" />
            <span>{joining ? "Joining…" : "Join"}</span>
          </button>
        </div>
      </form>
    </div>
  );
}

interface CodeExpiredDialogProps {
  docTitle: string;
  /** Who gave this computer the code. */
  inviterName: string;
  onEnterCode: () => void;
  onStartOwn: () => void;
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
}

/**
 * The code this computer joined with was replaced by whoever gave it
 * (`FR-038`): what happened, that nothing here is lost, and both ways on.
 */
export function CodeExpiredDialog({
  docTitle,
  inviterName,
  onEnterCode,
  onStartOwn,
  onClose,
  returnFocusTo,
}: CodeExpiredDialogProps) {
  const enterRef = useRef<HTMLButtonElement>(null);
  useDialogFocus(onClose, enterRef, returnFocusTo);
  const name = inviterName.trim() ? firstName(inviterName) : "The person who invited you";
  const them = inviterName.trim() ? firstName(inviterName) : "them";

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className="modal-panel live-expired-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="live-expired-title"
        aria-describedby="live-expired-description"
      >
        <h2 id="live-expired-title" className="modal-title">
          This invite code no longer works
        </h2>
        <div id="live-expired-description" className="live-expired-body">
          <p className="modal-description">
            {name} uses a new code for &ldquo;{docTitle}&rdquo; now, so the one you joined with
            can&rsquo;t connect you. Ask {them} for the new code.
          </p>
          <p className="modal-description">
            Your copy is still on this computer with everything in it. You can also go live with
            it yourself, using a code of your own.
          </p>
        </div>
        <div className="modal-footer">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Not now
          </button>
          <button type="button" className="btn" onClick={onStartOwn}>
            Use my own code
          </button>
          <button ref={enterRef} type="button" className="btn btn-primary" onClick={onEnterCode}>
            <KeyRound size={14} aria-hidden="true" />
            <span>Enter new code</span>
          </button>
        </div>
      </div>
    </div>
  );
}
