import { Copy, Maximize, Minimize, Minus, Square, X } from "lucide-react";
import { FULL_SCREEN_SHORTCUT } from "../shortcuts";
import { isMacPlatform, type MenuEntry } from "./ContextMenu";

/**
 * Minimize, maximize and close for the frameless window, at its top right as on
 * Windows. macOS draws its own traffic lights at the top left (`titleBarStyle:
 * Overlay` in tauri.macos.conf.json), so there the header only marks the window
 * and the sidebar leaves room for them.
 *
 * A window that fills the screen has no buttons, so nothing sits over the
 * text; F11 and the window menu lead back out of it.
 */

export interface WindowActions {
  isMaximized: boolean;
  isFullScreen: boolean;
  onMinimize: () => void | Promise<void>;
  onToggleMaximize: () => void | Promise<void>;
  onToggleFullScreen: () => void | Promise<void>;
  onClose: () => void | Promise<void>;
}

function invokeWindowAction(action: () => void | Promise<void>): void {
  try {
    void Promise.resolve(action()).catch(() => {});
  } catch {
    // Caller handlers surface window errors; prevent unhandled synchronous/async throws.
  }
}

/** The window menu, for a right-click on any part of the window that drags it. */
export function buildWindowMenu({
  isMaximized,
  isFullScreen,
  onMinimize,
  onToggleMaximize,
  onToggleFullScreen,
  onClose,
}: WindowActions): MenuEntry[] {
  return [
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
      disabled: isFullScreen,
      onSelect: () => invokeWindowAction(onToggleMaximize),
    },
    {
      id: "full-screen",
      label: isFullScreen ? "Exit full screen" : "Full screen",
      icon: isFullScreen ? Minimize : Maximize,
      shortcut: FULL_SCREEN_SHORTCUT,
      onSelect: () => invokeWindowAction(onToggleFullScreen),
    },
    { kind: "separator", id: "sep-close" },
    {
      id: "close",
      label: "Close",
      icon: X,
      shortcut: isMacPlatform() ? undefined : "alt+F4",
      onSelect: () => invokeWindowAction(onClose),
    },
  ];
}

export function WindowControls({
  isMaximized,
  isFullScreen,
  onMinimize,
  onToggleMaximize,
  onClose,
  inert = false,
}: WindowActions & { inert?: boolean }) {
  if (isMacPlatform() || isFullScreen) return null;
  return (
    <header className="window-bar" inert={inert}>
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
