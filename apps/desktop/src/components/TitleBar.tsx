import { Copy, Minus, Network, Settings, Square, X } from "lucide-react";

interface TitleBarProps {
  activeDocTitle: string | null;
  settingsOpen: boolean;
  onToggleSettings: () => void;
  onOpenLanSync: () => void;
  isMaximized: boolean;
  onMinimize: () => void | Promise<void>;
  onToggleMaximize: () => void | Promise<void>;
  onClose: () => void | Promise<void>;
  inert?: boolean;
}

function invokeWindowAction(action: () => void | Promise<void>): void {
  try {
    void Promise.resolve(action()).catch(() => {});
  } catch {
    // Caller handlers surface window errors; prevent unhandled synchronous/async throws.
  }
}

export function TitleBar({
  activeDocTitle,
  settingsOpen,
  onToggleSettings,
  onOpenLanSync,
  isMaximized,
  onMinimize,
  onToggleMaximize,
  onClose,
  inert = false,
}: TitleBarProps) {
  return (
    <header className="titlebar" inert={inert}>
      <div className="titlebar-brand">
        <svg
          width="16"
          height="16"
          viewBox="0 0 16 16"
          fill="none"
          aria-hidden="true"
        >
          <path
            d="M3 3.5V12.5M8 2.5V13.5M13 3.5V12.5"
            stroke="#38B2AC"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
          <path
            d="M2.5 6H13.5M2.5 10H13.5"
            stroke="#F2F7F9"
            strokeWidth="1.35"
            strokeLinecap="round"
            opacity="0.85"
          />
        </svg>
        <span>Weft</span>
      </div>

      <span className="titlebar-separator" aria-hidden="true" />

      <div className="titlebar-drag-region" data-tauri-drag-region>
        <span className="titlebar-doc-title" data-tauri-drag-region>
          {activeDocTitle ?? "No document open"}
        </span>
      </div>

      <div className="titlebar-actions">
        <button
          type="button"
          className="titlebar-action-btn"
          onClick={onOpenLanSync}
        >
          <Network size={14} aria-hidden="true" />
          <span>LAN Sync</span>
        </button>

        <button
          type="button"
          className="titlebar-action-btn"
          data-settings-trigger="true"
          aria-expanded={settingsOpen}
          aria-haspopup="dialog"
          onClick={onToggleSettings}
        >
          <Settings size={14} aria-hidden="true" />
          <span>Settings</span>
        </button>
      </div>

      <div className="window-controls" role="group" aria-label="Window controls">
        <button
          type="button"
          className="window-control-btn"
          aria-label="Minimize window"
          onClick={() => invokeWindowAction(onMinimize)}
        >
          <Minus size={16} strokeWidth={1.5} aria-hidden="true" />
        </button>
        <button
          type="button"
          className="window-control-btn"
          aria-label={isMaximized ? "Restore window" : "Maximize window"}
          onClick={() => invokeWindowAction(onToggleMaximize)}
        >
          {isMaximized ? (
            <Copy size={14} strokeWidth={1.5} aria-hidden="true" />
          ) : (
            <Square size={12} strokeWidth={1.5} aria-hidden="true" />
          )}
        </button>
        <button
          type="button"
          className="window-control-btn window-control-btn--close"
          aria-label="Close window"
          onClick={() => invokeWindowAction(onClose)}
        >
          <X size={16} strokeWidth={1.5} aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
