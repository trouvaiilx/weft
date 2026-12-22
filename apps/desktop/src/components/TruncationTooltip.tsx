import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/**
 * The app's one tooltip: names for icon-only controls, and full text for titles
 * cut off with an ellipsis.
 *
 * A control opts in with `data-tooltip` (its name) and, when it has a shortcut,
 * `data-tooltip-keys`. `data-tooltip-side="right"` puts it beside the control,
 * as in the collapsed sidebar; the default is centred below.
 *
 * A title opts in with three attributes, so rows keep their own structure:
 * - `data-truncate` on the element that truncates (its text is what is shown,
 *   or `data-truncate-text` when the visible text is not the whole of it);
 * - `data-truncate-anchor` on the row the pill sits beside (defaults to the
 *   truncating element itself), with `data-truncate-placement="bottom"` for
 *   inline text such as the path in a pane header;
 * - `data-truncate-host` on whatever takes keyboard focus for that row, when it
 *   is not the truncating element (a tree item, a row button, a checkbox).
 *
 * The pill appears after a short delay on hover or keyboard focus; for a title,
 * only when the text really is cut off (`scrollWidth > clientWidth`). Once one is open,
 * moving to the next row shows the next at once. It can be hovered, and it
 * closes on a key (Escape keeps it away until the pointer or focus moves on),
 * scroll, a press, or when the pointer or focus moves on. It never shows over
 * a popup its own control has open (`aria-haspopup` with `aria-expanded="true"`);
 * an expanded tree row is not a popup, so its titles still get the pill.
 * It enters from the side it opens on, even when the last pill opened on
 * another side.
 * The control's `aria-label`, or the row's full title, is already its accessible
 * name, so the pill is a visual aid and stays out of the accessibility tree.
 */

const SHOW_DELAY_MS = 400;
/** After a pill closes, the next one within this window opens without delay. */
const WARM_WINDOW_MS = 400;
/** Grace period for the pointer to travel from the row onto the pill. */
const HIDE_GRACE_MS = 80;
const GAP = 8;
const VIEWPORT_MARGIN = 8;

type Side = "right" | "left" | "bottom" | "top";

interface Target {
  text: HTMLElement;
  anchor: HTMLElement;
  /** Names a control, so it shows whether or not any text is cut off. */
  names?: boolean;
}

interface TipState {
  label: string;
  keys: string | null;
  anchor: HTMLElement;
  placement: "right" | "bottom";
  centred: boolean;
}

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "CapsLock"]);

/** True when the element's text overflows its box (the ellipsis is showing). */
export function isTextTruncated(el: HTMLElement): boolean {
  return el.scrollWidth - el.clientWidth > 1;
}

function resolveText(text: HTMLElement | null): Target | null {
  if (!text) return null;
  const anchor = text.closest<HTMLElement>("[data-truncate-anchor]") ?? text;
  return { text, anchor };
}

/** Whether there is anything to say: a control's name, or a title that is cut off. */
function hasSomethingToShow(target: Target): boolean {
  return target.names || isTextTruncated(target.text);
}

function targetFromPointer(node: EventTarget | null): Target | null {
  if (!(node instanceof Element)) return null;
  const hit = node.closest<HTMLElement>("[data-tooltip], [data-truncate], [data-truncate-anchor]");
  if (!hit) return null;
  if (hit.dataset.tooltip) return { text: hit, anchor: hit, names: true };
  return resolveText(
    hit.matches("[data-truncate]") ? hit : hit.querySelector<HTMLElement>("[data-truncate]")
  );
}

function targetFromFocus(node: EventTarget | null): Target | null {
  if (!(node instanceof HTMLElement)) return null;
  if (node.dataset.tooltip) return { text: node, anchor: node, names: true };
  if (node.matches("[data-truncate]")) return resolveText(node);
  if (!node.matches("[data-truncate-host]")) return null;
  return resolveText(
    node.querySelector<HTMLElement>("[data-truncate]") ??
      node.closest("[data-truncate-anchor]")?.querySelector<HTMLElement>("[data-truncate]") ??
      null
  );
}

function isKeyboardFocus(el: HTMLElement): boolean {
  try {
    return el.matches(":focus-visible");
  } catch {
    return true;
  }
}

function labelOf(text: HTMLElement): string {
  return (text.dataset.tooltip || text.dataset.truncateText || text.textContent || "").trim();
}

function placementOf(target: Target): "right" | "bottom" {
  if (target.names) return target.text.dataset.tooltipSide === "right" ? "right" : "bottom";
  const value =
    target.text.dataset.truncatePlacement ?? target.anchor.dataset.truncatePlacement;
  return value === "bottom" ? "bottom" : "right";
}

function computePosition(
  anchor: DOMRect,
  width: number,
  height: number,
  placement: "right" | "bottom",
  centred: boolean
): { left: number; top: number; side: Side } {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const clampX = (x: number) =>
    Math.min(Math.max(VIEWPORT_MARGIN, x), Math.max(VIEWPORT_MARGIN, vw - width - VIEWPORT_MARGIN));
  const clampY = (y: number) =>
    Math.min(Math.max(VIEWPORT_MARGIN, y), Math.max(VIEWPORT_MARGIN, vh - height - VIEWPORT_MARGIN));

  if (placement === "right") {
    const centredTop = clampY(anchor.top + anchor.height / 2 - height / 2);
    if (anchor.right + GAP + width <= vw - VIEWPORT_MARGIN) {
      return { left: anchor.right + GAP, top: centredTop, side: "right" };
    }
    if (anchor.left - GAP - width >= VIEWPORT_MARGIN) {
      return { left: anchor.left - GAP - width, top: centredTop, side: "left" };
    }
  }
  const below = anchor.bottom + GAP / 2;
  const left = clampX(centred ? anchor.left + anchor.width / 2 - width / 2 : anchor.left);
  if (below + height <= vh - VIEWPORT_MARGIN) {
    return { left, top: below, side: "bottom" };
  }
  return {
    left,
    top: Math.max(VIEWPORT_MARGIN, anchor.top - GAP / 2 - height),
    side: "top",
  };
}

export function TruncationTooltip() {
  const tipRef = useRef<HTMLDivElement>(null);
  const [tip, setTip] = useState<TipState | null>(null);
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ left: number; top: number; side: Side } | null>(
    null
  );
  /** Ask the layout effect to open once the pill has been measured. */
  const openAfterMeasureRef = useRef(false);

  useLayoutEffect(() => {
    const el = tipRef.current;
    if (!tip || !el) return;
    const rect = tip.anchor.getBoundingClientRect();
    const next = computePosition(
      rect,
      el.offsetWidth,
      el.offsetHeight,
      tip.placement,
      tip.centred
    );
    // A closed pill rests offset towards its last side. Opening on a new side
    // would slide in from that old offset, so jump to the new side's resting
    // offset first (no transition, then a forced style flush).
    if (el.dataset.state !== "open" && el.dataset.side !== next.side) {
      el.style.transition = "none";
      el.dataset.side = next.side;
      void el.offsetWidth;
      el.style.transition = "";
    }
    setPosition(next);
    if (openAfterMeasureRef.current) {
      openAfterMeasureRef.current = false;
      setOpen(true);
    }
  }, [tip]);

  useEffect(() => {
    let showTimer: number | null = null;
    let hideTimer: number | null = null;
    let current: Target | null = null;
    let isOpen = false;
    let closedAt = 0;
    /** A pill dismissed with Escape stays away until the pointer or focus moves on. */
    let dismissedAnchor: HTMLElement | null = null;

    const clearTimers = () => {
      if (showTimer !== null) window.clearTimeout(showTimer);
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      showTimer = null;
      hideTimer = null;
    };

    const hide = () => {
      clearTimers();
      current = null;
      if (isOpen) {
        isOpen = false;
        closedAt = Date.now();
        setOpen(false);
      }
    };

    const reveal = (target: Target) => {
      // Never over a popup its own control has open (the Parent picker's list).
      // An expanded tree row also has aria-expanded, but it opens no popup.
      const popupOpen =
        target.text.closest('[aria-haspopup]:not([aria-haspopup="false"])[aria-expanded="true"]') !==
        null;
      if (popupOpen || !target.text.isConnected || !hasSomethingToShow(target)) {
        hide();
        return;
      }
      isOpen = true;
      openAfterMeasureRef.current = true;
      setTip({
        label: labelOf(target.text),
        keys: (target.names && target.text.dataset.tooltipKeys) || null,
        anchor: target.anchor,
        placement: placementOf(target),
        centred: target.names ?? false,
      });
    };

    const consider = (target: Target | null) => {
      if (target && target.anchor === dismissedAnchor) return;
      dismissedAnchor = null;
      if (!target) {
        if (current && hideTimer === null) {
          hideTimer = window.setTimeout(hide, HIDE_GRACE_MS);
        }
        return;
      }
      if (current && current.text === target.text) {
        if (hideTimer !== null) {
          window.clearTimeout(hideTimer);
          hideTimer = null;
        }
        return;
      }
      clearTimers();
      current = target;
      if (!hasSomethingToShow(target)) {
        if (isOpen) hide();
        current = target;
        return;
      }
      const warm = isOpen || Date.now() - closedAt < WARM_WINDOW_MS;
      if (warm) {
        reveal(target);
      } else {
        showTimer = window.setTimeout(() => {
          showTimer = null;
          if (current === target) reveal(target);
        }, SHOW_DELAY_MS);
      }
    };

    function handlePointerOver(event: PointerEvent) {
      if (event.pointerType === "touch") return;
      if (tipRef.current?.contains(event.target as Node)) {
        if (hideTimer !== null) {
          window.clearTimeout(hideTimer);
          hideTimer = null;
        }
        return;
      }
      consider(targetFromPointer(event.target));
    }

    // Moving between elements fires pointerover on the next one, which decides
    // what shows; pointerout only matters when the pointer leaves the window.
    function handlePointerOut(event: PointerEvent) {
      if (event.relatedTarget === null && current) consider(null);
    }

    function handleFocusIn(event: FocusEvent) {
      const target = event.target;
      if (!(target instanceof HTMLElement)) return;
      const next = targetFromFocus(target);
      if (next && !isKeyboardFocus(target)) return;
      if (next || current) consider(next);
    }

    function handleFocusOut(event: FocusEvent) {
      if (event.relatedTarget !== null || !current) return;
      let hovered = false;
      try {
        hovered = current.anchor.matches(":hover");
      } catch {
        hovered = false;
      }
      if (!hovered) consider(null);
    }

    // A key acts on what has focus, so the pill gives way; if focus moves on,
    // the next row's pill follows at once (the warm window).
    function handleKeyDown(event: KeyboardEvent) {
      if (!current || MODIFIER_KEYS.has(event.key)) return;
      if (event.key === "Escape") dismissedAnchor = current.anchor;
      hide();
    }

    window.addEventListener("pointerover", handlePointerOver, true);
    window.addEventListener("pointerout", handlePointerOut, true);
    window.addEventListener("focusin", handleFocusIn, true);
    window.addEventListener("focusout", handleFocusOut, true);
    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("pointerdown", hide, true);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("wheel", hide, { capture: true, passive: true });
    window.addEventListener("resize", hide);
    window.addEventListener("blur", hide);
    return () => {
      clearTimers();
      window.removeEventListener("pointerover", handlePointerOver, true);
      window.removeEventListener("pointerout", handlePointerOut, true);
      window.removeEventListener("focusin", handleFocusIn, true);
      window.removeEventListener("focusout", handleFocusOut, true);
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("pointerdown", hide, true);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("wheel", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("blur", hide);
    };
  }, []);

  return createPortal(
    <div
      ref={tipRef}
      className="truncation-tooltip"
      aria-hidden="true"
      data-state={open ? "open" : "closed"}
      data-side={position?.side ?? "right"}
      style={position ? { left: position.left, top: position.top } : undefined}
    >
      {tip?.label}
      {tip?.keys && <kbd className="truncation-tooltip-keys">{tip.keys}</kbd>}
    </div>,
    document.body
  );
}
