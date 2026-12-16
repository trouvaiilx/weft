import { useEffect, useRef, useState, type FormEvent } from "react";
import { Check, Copy, Monitor, Moon, Sun, X } from "lucide-react";
import type { ResolvedTheme, ThemePreference } from "../theme";
import type { LocalProfile, StudyMode } from "../types/ipc";

const THEME_OPTIONS: Array<{
  value: ThemePreference;
  label: string;
  Icon: typeof Sun;
}> = [
  { value: "system", label: "System", Icon: Monitor },
  { value: "light", label: "Light", Icon: Sun },
  { value: "dark", label: "Dark", Icon: Moon },
];

interface SettingsPopoverProps {
  isOpen: boolean;
  onClose: () => void;
  themePreference: ThemePreference;
  resolvedTheme: ResolvedTheme;
  onChangeTheme: (preference: ThemePreference) => void;
  studyMode: StudyMode;
  onChangeStudyMode: (mode: StudyMode) => Promise<void>;
  localProfile: LocalProfile | null;
  onUpdateDisplayName: (displayName: string) => Promise<void>;
  localListenAddr: string;
}

export function SettingsPopover({
  isOpen,
  onClose,
  themePreference,
  resolvedTheme,
  onChangeTheme,
  studyMode,
  onChangeStudyMode,
  localProfile,
  onUpdateDisplayName,
  localListenAddr,
}: SettingsPopoverProps) {
  const popoverRef = useRef<HTMLDivElement>(null);
  const [nameDraft, setNameDraft] = useState(localProfile?.display_name ?? "");
  const [nameStatus, setNameStatus] = useState<string | null>(null);
  const [nameError, setNameError] = useState<string | null>(null);
  const [savingName, setSavingName] = useState(false);
  const [switchingMode, setSwitchingMode] = useState(false);
  const [copiedAddr, setCopiedAddr] = useState(false);

  useEffect(() => {
    setNameDraft(localProfile?.display_name ?? "");
  }, [localProfile?.display_name]);

  useEffect(() => {
    if (!isOpen) return;

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    }

    function handlePointerDown(event: MouseEvent) {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (target.closest("[data-settings-trigger='true']")) return;
      if (popoverRef.current && !popoverRef.current.contains(target)) {
        onClose();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("mousedown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("mousedown", handlePointerDown);
    };
  }, [isOpen, onClose]);

  if (!isOpen) {
    return null;
  }

  async function handleSaveName(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = nameDraft.trim();
    if (!trimmed) {
      setNameError("Display name cannot be blank.");
      setNameStatus(null);
      return;
    }

    setSavingName(true);
    setNameError(null);
    setNameStatus(null);
    try {
      await onUpdateDisplayName(trimmed);
      setNameStatus("Saved");
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : "Failed to update display name.";
      setNameError(msg);
    } finally {
      setSavingName(false);
    }
  }

  async function handleStudyModeSelect(mode: StudyMode) {
    if (mode === studyMode || switchingMode) return;
    setSwitchingMode(true);
    try {
      await onChangeStudyMode(mode);
    } finally {
      setSwitchingMode(false);
    }
  }

  async function handleCopyAddr() {
    try {
      await navigator.clipboard.writeText(localListenAddr);
      setCopiedAddr(true);
      window.setTimeout(() => setCopiedAddr(false), 1600);
    } catch {
      setCopiedAddr(false);
    }
  }

  return (
    <div
      ref={popoverRef}
      className="popover-surface"
      role="dialog"
      aria-label="Workspace settings"
    >
      <div className="popover-header">
        <h2 className="popover-title">Settings</h2>
        <button
          type="button"
          className="icon-btn"
          aria-label="Close settings"
          onClick={onClose}
        >
          <X size={16} aria-hidden="true" />
        </button>
      </div>

      <div className="setting-group">
        <span className="setting-label">Appearance</span>
        <div className="segmented-control" role="group" aria-label="Theme">
          {THEME_OPTIONS.map(({ value, label, Icon }) => (
            <button
              key={value}
              type="button"
              className="segmented-btn"
              aria-pressed={themePreference === value}
              onClick={() => onChangeTheme(value)}
            >
              <Icon size={14} aria-hidden="true" />
              <span>{label}</span>
            </button>
          ))}
        </div>
        {themePreference === "system" && (
          <p className="setting-hint">
            Following your system, currently {resolvedTheme}
          </p>
        )}
      </div>

      <div className="setting-group">
        <span className="setting-label">Study mode</span>
        <div className="segmented-control" role="radiogroup" aria-label="Study mode">
          <button
            type="button"
            role="radio"
            aria-checked={studyMode === "Review"}
            className="segmented-btn"
            disabled={switchingMode}
            onClick={() => handleStudyModeSelect("Review")}
          >
            Review
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={studyMode === "SilentMerge"}
            className="segmented-btn"
            disabled={switchingMode}
            onClick={() => handleStudyModeSelect("SilentMerge")}
          >
            SilentMerge
          </button>
        </div>
        <p className="setting-hint">
          {studyMode === "Review"
            ? "Shows the review digest and outline change markers"
            : "Hides the review digest and change markers. Editing and sync stay identical"}
        </p>
      </div>

      <form className="setting-group" onSubmit={handleSaveName}>
        <label htmlFor="settings-display-name" className="setting-label">
          Display name
        </label>
        <div className="inline-panel-row">
          <input
            id="settings-display-name"
            type="text"
            className="field-input field-input--compact"
            value={nameDraft}
            onChange={(e) => {
              setNameDraft(e.target.value);
              setNameStatus(null);
              setNameError(null);
            }}
            disabled={savingName}
          />
          <button type="submit" className="btn btn-sm" disabled={savingName}>
            {savingName ? "Saving…" : "Save name"}
          </button>
        </div>
        {localProfile && (
          <span className="setting-hint mono-tabular">
            Actor {localProfile.actor_id_hex.slice(0, 12)}
          </span>
        )}
        {nameError && (
          <span className="inline-feedback-err" role="alert">
            {nameError}
          </span>
        )}
        {nameStatus && (
          <span className="inline-feedback-ok" role="status">
            <Check size={14} aria-hidden="true" />
            {nameStatus}
          </span>
        )}
      </form>

      <div className="setting-group">
        <span className="setting-label">LAN listen endpoint</span>
        <div className="endpoint-row">
          <code className="mono-tabular">{localListenAddr}</code>
          <button
            type="button"
            className="btn btn-sm"
            aria-label="Copy listen address"
            onClick={handleCopyAddr}
          >
            {copiedAddr ? (
              <>
                <Check size={13} aria-hidden="true" />
                <span>Copied</span>
              </>
            ) : (
              <>
                <Copy size={13} aria-hidden="true" />
                <span>Copy</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
