import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";
import { Copy, Minus, Network, Settings, Square, X } from "lucide-react";
import { isMacPlatform, useContextMenu } from "./ContextMenu";

interface TitleBarProps {
  activeDocTitle: string | null;
  settingsOpen: boolean;
  onToggleSettings: () => void;
  onOpenLanSync: () => void;
  /** Go live, or who is here (Stage 6f). */
  liveControl?: ReactNode;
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
  liveControl,
  isMaximized,
  onMinimize,
  onToggleMaximize,
  onClose,
  inert = false,
}: TitleBarProps) {
  const { openMenu } = useContextMenu();

  // Right-clicking a native title bar opens the window menu; keep that habit.
  function handleContextMenu(event: ReactMouseEvent<HTMLElement>) {
    if ((event.target as Element).closest("button")) {
      event.preventDefault();
      return;
    }
    event.preventDefault();
    openMenu({
      label: "Window",
      at: { x: event.clientX, y: event.clientY },
      items: [
        {
          id: "minimize",
          label: "Minimize",
          icon: Minus,
          onSelect: () => invokeWindowAction(onMinimize),
        },
        {
          id: "maximize",
          label: isMaximized ? "Restore" : "Maximize",
          icon: isMaximized ? Copy : Square,
          onSelect: () => invokeWindowAction(onToggleMaximize),
        },
        { kind: "separator", id: "sep-close" },
        {
          id: "close",
          label: "Close",
          icon: X,
          shortcut: isMacPlatform() ? undefined : "alt+F4",
          onSelect: () => invokeWindowAction(onClose),
        },
      ],
    });
  }

  return (
    <header className="titlebar" inert={inert} onContextMenu={handleContextMenu}>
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
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
          <path
            d="M2.5 6H13.5M2.5 10H13.5"
            stroke="var(--brand-thread)"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
        </svg>
        <span>Weft</span>
      </div>

      <span className="titlebar-separator" aria-hidden="true" />

      <div className="titlebar-drag-region" data-tauri-drag-region>
        <span
          className="titlebar-doc-title"
          data-tauri-drag-region
          data-truncate=""
          data-truncate-placement="bottom"
        >
          {activeDocTitle ?? "No document open"}
        </span>
      </div>

      <div className="titlebar-actions">
        {liveControl}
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
