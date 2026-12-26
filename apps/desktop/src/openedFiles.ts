import { useEffect, useRef } from "react";
import { weftClient } from "./api/weftClient";
import type { OpenedFiles } from "./types/ipc";

/**
 * Opens the `.weft` files that someone opened with Weft from their file manager: those from
 * before the window was ready, and later ones as they come. `onOpened` runs after each lot.
 */
export function useWaitingFiles(
  ready: boolean,
  onOpened: (files: OpenedFiles) => void,
  onError: (err: unknown) => void
) {
  const handlers = useRef({ onOpened, onError });
  handlers.current = { onOpened, onError };

  useEffect(() => {
    if (!ready) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    async function openWaiting() {
      try {
        const files = await weftClient.openWaitingFiles();
        if (files.opened.length + files.failed.length > 0) handlers.current.onOpened(files);
      } catch (err) {
        handlers.current.onError(err);
      }
    }

    // Listening comes first, so that no file falls in between.
    void weftClient
      .onFilesWaiting(() => void openWaiting())
      .then((stop) => {
        if (!active) return stop();
        unlisten = stop;
        return openWaiting();
      })
      .catch((err) => handlers.current.onError(err));
    return () => {
      active = false;
      unlisten?.();
    };
  }, [ready]);
}
