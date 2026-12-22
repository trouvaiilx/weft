import { createContext, useCallback, useContext } from "react";

/**
 * Element ids inside a pane. Several panes can show the same kind of field at
 * once, so every id a label, `aria-controls` or lookup relies on carries the
 * pane's id. Outside a pane (a component on its own) ids stay as written.
 */

const PaneIdContext = createContext<string | null>(null);

export const PaneIdProvider = PaneIdContext.Provider;

export function paneDomId(base: string, paneId: string | null): string {
  return paneId === null ? base : `${base}-${paneId}`;
}

/** The pane a component is in, or `null` outside one. */
export function usePaneId(): string | null {
  return useContext(PaneIdContext);
}

export function usePaneDomId(): (base: string) => string {
  const paneId = usePaneId();
  return useCallback((base: string) => paneDomId(base, paneId), [paneId]);
}
