import { createContext, useContext, useEffect, useState } from "react";
import { weftClient } from "./api/weftClient";
import { formatShortcut } from "./components/ContextMenu";
import { announce, explain } from "./components/LiveAnnouncer";
import type { WindowActions } from "./components/WindowControls";
import { FULL_SCREEN_SHORTCUT } from "./shortcuts";

/**
 * The window itself: whether it is maximized or fills the screen, and what the
 * window buttons, the window menu and F11 do to it. The window is asked each
 * time it changes size, so Windows' own snapping and the green button on macOS
 * show up here too.
 */
export function useAppWindow(onError: (err: unknown) => void): WindowActions {
  const [isMaximized, setIsMaximized] = useState(false);
  const [isFullScreen, setIsFullScreen] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    function read() {
      void weftClient
        .isWindowMaximized()
        .then((maximized) => {
          if (active) setIsMaximized(maximized);
        })
        .catch(() => {});
      void weftClient
        .isWindowFullScreen()
        .then((fullScreen) => {
          if (active) setIsFullScreen(fullScreen);
        })
        .catch(() => {});
    }

    read();
    void weftClient
      .onWindowResized(read)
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

  async function attempt<T>(action: () => Promise<T>, done?: (result: T) => void) {
    try {
      const result = await action();
      done?.(result);
    } catch (err) {
      onError(err);
    }
  }

  return {
    isMaximized,
    isFullScreen,
    onMinimize: () => attempt(() => weftClient.minimizeWindow()),
    onToggleMaximize: () => attempt(() => weftClient.toggleMaximizeWindow(), setIsMaximized),
    onToggleFullScreen: () =>
      attempt(
        () => weftClient.toggleFullScreen(),
        (fullScreen) => {
          setIsFullScreen(fullScreen);
          // The window buttons are gone now, so say how to get back.
          if (fullScreen) {
            explain(`Press ${formatShortcut(FULL_SCREEN_SHORTCUT)} to leave full screen.`);
          } else {
            announce("Full screen off");
          }
        }
      ),
    onClose: () => attempt(() => weftClient.closeWindow()),
  };
}

const DragRegionContext = createContext(true);

/** Whether the top row moves the window. Filling the screen, it has nowhere to go. */
export const WindowDragProvider = DragRegionContext.Provider;

/** The value for `data-tauri-drag-region` on a part of the top row. */
export function useDragRegion(drags = true): "" | undefined {
  return useContext(DragRegionContext) && drags ? "" : undefined;
}
