import { useEffect, useRef, useState, type FormEvent } from "react";
import { AlertCircle, UserCheck } from "lucide-react";
import { WeftMark } from "./WeftMark";

interface FirstRunProfileModalProps {
  onSaveProfile: (displayName: string) => Promise<void>;
}

export function FirstRunProfileModal({ onSaveProfile }: FirstRunProfileModalProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [displayName, setDisplayName] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = displayName.trim();
    if (!trimmed) {
      setValidationError("Enter a display name to continue");
      return;
    }

    setValidationError(null);
    setSubmitting(true);
    try {
      await onSaveProfile(trimmed);
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : "Could not save your local profile.";
      setValidationError(msg);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="modal-backdrop">
      <div
        className="modal-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="first-run-profile-title"
      >
        <WeftMark size={48} />
        <h2 id="first-run-profile-title" className="modal-title">
          Set your collaborator display name
        </h2>
        <p className="modal-description">
          Collaborators on your local network see this name next to your edits and
          rationale notes. You can change it later in Settings.
        </p>

        <form onSubmit={handleSubmit} className="setting-group" noValidate>
          <label htmlFor="first-run-display-name" className="setting-label">
            Display name
          </label>
          <input
            ref={inputRef}
            id="first-run-display-name"
            type="text"
            className="field-input"
            placeholder="e.g. Elena Vance"
            value={displayName}
            onChange={(e) => {
              setDisplayName(e.target.value);
              if (validationError) setValidationError(null);
            }}
            autoFocus
            disabled={submitting}
          />

          {validationError && (
            <div className="inline-feedback-err" role="alert">
              <AlertCircle size={14} aria-hidden="true" />
              <span>{validationError}</span>
            </div>
          )}

          <div className="modal-footer">
            <button type="submit" className="btn btn-primary" disabled={submitting}>
              <UserCheck size={14} aria-hidden="true" />
              <span>{submitting ? "Saving…" : "Continue to workspace"}</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
