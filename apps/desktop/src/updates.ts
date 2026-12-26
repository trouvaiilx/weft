import { useCallback, useEffect, useRef, useState } from "react";
import { getErrorMessage, weftClient } from "./api/weftClient";
import type { UpdateWay } from "./types/ipc";

/** When Weft last asked for a newer version, and whether there was one. */
export const UPDATE_CHECK_STORAGE_KEY = "weft.updateCheck";

const DAY_MS = 24 * 60 * 60 * 1000;
const HOUR_MS = 60 * 60 * 1000;

const RELEASES_URL = "https://github.com/trouvaiilx/weft/releases";

export function releaseUrl(version: string): string {
  return `${RELEASES_URL}/tag/v${version}`;
}

export interface Updates {
  way: UpdateWay;
  /** The newer version there is. */
  version: string | null;
  status: "idle" | "checking" | "current" | "downloading" | "installing";
  /** Of the download, from 0 to 1; null while its size is not known. */
  progress: number | null;
  error: string | null;
  check: () => void;
  install: () => void;
  cancel: () => void;
}

function isDue(): boolean {
  try {
    const last = JSON.parse(window.localStorage.getItem(UPDATE_CHECK_STORAGE_KEY) ?? "null");
    // An update that was found is looked up again, because only the app itself remembers it.
    if (last?.found) return true;
    const age = Date.now() - Number(last?.at);
    return !(age >= 0 && age < DAY_MS);
  } catch {
    return true;
  }
}

function noteCheck(found: boolean) {
  try {
    window.localStorage.setItem(UPDATE_CHECK_STORAGE_KEY, JSON.stringify({ at: Date.now(), found }));
  } catch {
    // Without storage, Weft asks again at the next start.
  }
}

/**
 * Looks for a newer Weft once a day while `daily` is on, and installs it when asked to
 * (`FR-057`). The daily check says nothing when it fails: being offline is not a problem.
 */
export function useUpdates(daily: boolean): Updates {
  const [way, setWay] = useState<UpdateWay>("none");
  const [version, setVersion] = useState<string | null>(null);
  const [status, setStatus] = useState<Updates["status"]>("idle");
  const [progress, setProgress] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const busyRef = useRef(false);

  useEffect(() => {
    let active = true;
    void weftClient
      .getUpdateWay()
      .then((found) => {
        if (active) setWay(found ?? "none");
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const look = useCallback(async (quiet: boolean) => {
    if (busyRef.current) return;
    busyRef.current = true;
    if (!quiet) {
      setStatus("checking");
      setError(null);
    }
    try {
      const update = await weftClient.checkForUpdate();
      noteCheck(update !== null);
      setVersion(update?.version ?? null);
      setStatus(quiet || update ? "idle" : "current");
    } catch (err) {
      if (quiet) return;
      setStatus("idle");
      setError(getErrorMessage(err, "Weft could not look for updates."));
    } finally {
      busyRef.current = false;
    }
  }, []);

  useEffect(() => {
    if (way === "none" || !daily || version) return;
    const lookWhenDue = () => {
      if (isDue()) void look(true);
    };
    lookWhenDue();
    const timer = window.setInterval(lookWhenDue, HOUR_MS);
    return () => window.clearInterval(timer);
  }, [way, daily, version, look]);

  const install = useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    setStatus("downloading");
    setProgress(null);
    setError(null);
    let unlisten: (() => void) | null = null;
    try {
      unlisten = await weftClient.onUpdateProgress(({ received, total }) => {
        setProgress(total ? Math.min(1, received / total) : null);
        if (total && received >= total) setStatus("installing");
      });
      // Weft starts again when it is installed; until then it stays at "installing".
      if (!(await weftClient.installUpdate())) setStatus("idle");
    } catch (err) {
      setStatus("idle");
      setError(getErrorMessage(err, "The update could not be installed."));
    } finally {
      unlisten?.();
      busyRef.current = false;
    }
  }, []);

  return {
    way,
    version,
    status,
    progress,
    error,
    check: useCallback(() => void look(false), [look]),
    install: useCallback(() => void install(), [install]),
    cancel: useCallback(() => void weftClient.cancelUpdate().catch(() => {}), []),
  };
}
