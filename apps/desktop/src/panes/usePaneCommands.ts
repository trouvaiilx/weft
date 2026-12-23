import { useEffect, type RefObject } from "react";
import type { MenuEntry } from "../components/ContextMenu";
import { announce, explain } from "../components/LiveAnnouncer";
import { liveStore, setFollowing } from "../live/liveStore";
import type { DocumentId, DocumentView } from "../types/ipc";
import type { DropRegion } from "./dropRegions";
import {
  MAX_PANES,
  fits,
  layoutRects,
  neighbourOf,
  paneIds,
  type PaneId,
  type PaneSide,
} from "./layout";
import { areaSize } from "./PaneArea";
import { buildOpenInSplit, buildPaneMenu } from "./paneMenu";
import { usePaneDrag, type DragSource, type DropPlan } from "./usePaneDrag";
import {
  closeOtherPanes,
  closePane,
  focusPane,
  lastClosed,
  movePane,
  placeOf,
  reopenPane,
  settleDocument,
  showDocument,
  splitPane,
  type PaneTarget,
  type PaneWorkspace,
} from "./workspace";

type Change = (ws: PaneWorkspace) => PaneWorkspace;

interface PaneCommandOptions {
  panes: PaneWorkspace;
  /** The panes as they are now, ahead of the next render. */
  panesRef: RefObject<PaneWorkspace>;
  updatePanes: (change: Change) => void;
  areaRef: RefObject<HTMLElement | null>;
  /** What is on screen of a document, if anything. */
  getView: (docId: DocumentId) => DocumentView | undefined;
  /** Opens a document, then changes the panes once its content is here; `false` if it failed. */
  openThen: (docId: DocumentId, apply: Change) => Promise<boolean>;
}

const count = (ws: PaneWorkspace) => paneIds(ws.layout).length;
const panesInWords = (n: number) => `${n} ${n === 1 ? "pane" : "panes"}`;

/**
 * What can be done to panes, from menus, shortcuts and drags alike: every way in
 * runs the same command, with the same limits, focus and announcement.
 */
export function usePaneCommands({
  panes,
  panesRef,
  updatePanes,
  areaRef,
  getView,
  openThen,
}: PaneCommandOptions) {
  // A pane that is gone, however it went, follows no one.
  useEffect(() => {
    const paneId = liveStore.get().following?.paneId;
    if (paneId && !panes.panes[paneId]) setFollowing(null);
  }, [panes.panes]);

  /** The change, if every pane it resizes stays usable; `null` if not. */
  function ifItFits(ws: PaneWorkspace, next: PaneWorkspace): PaneWorkspace | null {
    return next !== ws && fits(ws.layout, next.layout, areaSize(areaRef.current)) ? next : null;
  }

  /** A pane beside `target` on that side, if it is usable there; `null` if not. */
  const trySplit = (ws: PaneWorkspace, target: PaneId, side: PaneSide, open: PaneTarget) =>
    ifItFits(ws, splitPane(ws, target, side, open));

  function explainRefusal() {
    explain(
      count(panesRef.current) >= MAX_PANES
        ? "Four panes are open. Close one to split again."
        : "There is no room for another pane."
    );
  }

  /** Moves the keyboard into a pane: its text, or the pane itself. */
  function moveFocusTo(paneId: PaneId) {
    window.setTimeout(() => {
      const pane = areaRef.current?.querySelector<HTMLElement>(`[data-pane-id="${paneId}"]`);
      const text = pane?.querySelector<HTMLElement>('[contenteditable="true"]');
      (text ?? pane)?.focus({ preventScroll: true });
    }, 0);
  }

  /** The pane the keyboard is in, if it is in one, so it can follow a command. */
  const keyboardPane = (): PaneId | null => {
    const active = document.activeElement;
    if (!areaRef.current?.contains(active)) return null;
    return active?.closest("[data-pane-id]")?.getAttribute("data-pane-id") ?? null;
  };

  /** A title being edited is saved when its field is left, which removing it skips. */
  function leaveField() {
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  }

  function goToPane(paneId: PaneId) {
    updatePanes((ws) => focusPane(ws, paneId));
    moveFocusTo(paneId);
  }

  /** A second view of what a pane shows, beside it. */
  function split(paneId: PaneId, side: PaneSide) {
    const pane = panesRef.current.panes[paneId];
    if (!pane?.docId) return;
    const target = { docId: pane.docId, nodeId: placeOf(pane).selected };
    const next = trySplit(panesRef.current, paneId, side, target);
    if (!next) return explainRefusal();
    const follow = keyboardPane() !== null;
    updatePanes(() => next);
    if (follow) moveFocusTo(next.focused);
    announce(`Split. ${panesInWords(count(next))}.`);
  }

  function close(paneId: PaneId) {
    if (count(panesRef.current) < 2) return;
    const inside = keyboardPane() === paneId;
    if (inside) leaveField();
    updatePanes((ws) => closePane(ws, paneId));
    if (inside) moveFocusTo(panesRef.current.focused);
    announce(`Pane closed. ${panesInWords(count(panesRef.current))} left.`);
  }

  function closeOthers(paneId: PaneId) {
    const from = keyboardPane();
    if (from !== null && from !== paneId) {
      leaveField();
      moveFocusTo(paneId);
    }
    updatePanes((ws) => closeOtherPanes(ws, paneId));
    announce("Other panes closed.");
  }

  async function reopen() {
    const target = lastClosed(panesRef.current);
    if (!target) {
      if (panesRef.current.closed.length > 0) explainRefusal();
      return;
    }
    if (!ifItFits(panesRef.current, reopenPane(panesRef.current))) return explainRefusal();
    const follow = keyboardPane() !== null;
    if (!(await openInPanes(target, reopenPane))) return;
    if (follow) moveFocusTo(panesRef.current.focused);
    announce("Pane reopened.");
  }

  /** Trades places with the pane on that side. */
  function moveTowards(paneId: PaneId, side: PaneSide) {
    const neighbour = neighbourOf(panesRef.current.layout, paneId, side);
    if (!neighbour) return;
    updatePanes((ws) => movePane(ws, paneId, neighbour, "center"));
    announce("Panes swapped.");
  }

  /**
   * Changes the panes to show a document or section: at once when the document
   * is on screen already, else when its content is here.
   */
  async function openInPanes(target: PaneTarget, apply: Change): Promise<boolean> {
    const view = getView(target.docId);
    if (!view) return openThen(target.docId, apply);
    updatePanes((ws) => settleDocument(apply(ws), target.docId, view.projected_tree));
    return true;
  }

  /** Another pane that shows this already: for a section, with it selected. */
  function paneAlreadyOn({ docId, nodeId }: PaneTarget): PaneId | null {
    const ws = panesRef.current;
    const isOn = (id: PaneId) =>
      ws.panes[id].docId === docId && (nodeId === null || placeOf(ws.panes[id]).selected === nodeId);
    return paneIds(ws.layout).find((id) => id !== ws.focused && isOn(id)) ?? null;
  }

  /** The focused pane split along its longer side, else the other way. */
  function splitBesideFocused(ws: PaneWorkspace, target: PaneTarget): PaneWorkspace | null {
    const area = areaSize(areaRef.current);
    const rect = layoutRects(ws.layout).panes.get(ws.focused);
    const tall = rect !== undefined && rect.height * area.height > rect.width * area.width;
    const [first, second]: PaneSide[] = tall ? ["bottom", "right"] : ["right", "bottom"];
    return trySplit(ws, ws.focused, first, target) ?? trySplit(ws, ws.focused, second, target);
  }

  /** "Open in Split View" for a document or section; the keyboard stays on its row. */
  function openInSplitEntry(target: PaneTarget): MenuEntry {
    return buildOpenInSplit({
      alreadyOpen: paneAlreadyOn(target) !== null,
      possible: splitBesideFocused(panesRef.current, target) !== null,
      paneCount: count(panesRef.current),
      onSelect: () => {
        const shown = paneAlreadyOn(target);
        if (shown) {
          updatePanes((ws) => focusPane(ws, shown));
          areaRef.current
            ?.querySelector(`[data-pane-id="${shown}"]`)
            ?.setAttribute("data-flash", "");
          announce("Already open. Its pane is now the active one.");
          return;
        }
        void openInPanes(target, (ws) => splitBesideFocused(ws, target) ?? ws).then((opened) => {
          if (opened) announce(`Opened in split view. ${panesInWords(count(panesRef.current))}.`);
        });
      },
    });
  }

  function menu(paneId: PaneId): MenuEntry[] {
    const ws = panesRef.current;
    const anything: PaneTarget = { docId: "", nodeId: null };
    return buildPaneMenu({
      paneCount: count(ws),
      canSplit: (side) =>
        ws.panes[paneId].docId !== null && trySplit(ws, paneId, side, anything) !== null,
      hasNeighbour: (side) => neighbourOf(ws.layout, paneId, side) !== null,
      canReopen: ifItFits(ws, reopenPane(ws)) !== null,
      onSplit: (side) => split(paneId, side),
      onMove: (side) => moveTowards(paneId, side),
      onReopen: () => void reopen(),
      onClose: () => close(paneId),
      onCloseOthers: () => closeOthers(paneId),
    });
  }

  /** What dropping something on a pane, or on one side of it, does. */
  function planDrop(source: DragSource, paneId: PaneId, region: DropRegion): DropPlan | null {
    const ws = panesRef.current;
    const here = layoutRects(ws.layout).panes.get(paneId);
    if (!here) return null;

    if (source.kind === "pane") {
      const moved = source.paneId;
      const next = ifItFits(ws, movePane(ws, moved, paneId, region));
      if (!next) return null;
      return {
        rect: layoutRects(next.layout).panes.get(moved) ?? here,
        label: region === "center" ? "Swap" : "Move here",
        commit: () => {
          updatePanes((current) => movePane(current, moved, paneId, region));
          moveFocusTo(moved);
          announce(region === "center" ? "Panes swapped." : "Pane moved.");
        },
      };
    }

    const { target, title } = source;
    async function open(apply: Change, done: () => string) {
      if (!(await openInPanes(target, apply))) return;
      moveFocusTo(panesRef.current.focused);
      announce(done());
    }
    if (region === "center") {
      return {
        rect: here,
        label: "Open here",
        commit: () =>
          void open(
            (current) => focusPane(showDocument(current, paneId, target), paneId),
            () => `Opened ${title}.`
          ),
      };
    }
    const next = trySplit(ws, paneId, region, target);
    if (!next) return null;
    return {
      rect: layoutRects(next.layout).panes.get(next.focused) ?? here,
      label: "Split",
      commit: () =>
        void open(
          (current) => trySplit(current, paneId, region, target) ?? current,
          () => `Opened ${title} in split view. ${panesInWords(count(panesRef.current))}.`
        ),
    };
  }

  const drag = usePaneDrag({
    areaRef,
    getLayout: () => panesRef.current.layout,
    plan: planDrop,
  });

  return { split, close, reopen, goToPane, menu, openInSplitEntry, drag };
}
