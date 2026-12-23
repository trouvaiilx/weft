import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { paneStyle } from "./EditorPane";
import {
  clampShare,
  layoutRects,
  paneIds,
  setRatio,
  type AreaSize,
  type DividerRect,
  type PaneId,
  type PaneLayout,
  type PaneRect,
  type SplitId,
} from "./layout";

interface PaneAreaProps {
  areaRef: RefObject<HTMLElement | null>;
  layout: PaneLayout;
  renderPane: (id: PaneId, rect: PaneRect) => ReactNode;
  /** A divider was moved; `null` shares the space evenly again. */
  onResize: (id: SplitId, ratio: number | null) => void;
  children?: ReactNode;
}

export function areaSize(area: HTMLElement | null): AreaSize {
  return { width: area?.offsetWidth ?? 0, height: area?.offsetHeight ?? 0 };
}

/**
 * The editor area: every pane, and the dividers between them.
 *
 * Panes are flat siblings placed at the rectangles the layout gives them, not
 * nested boxes. Splitting, closing or moving one therefore never unmounts
 * another, so text, selection and undo history survive any change of layout.
 */
export function PaneArea({ areaRef, layout, renderPane, onResize, children }: PaneAreaProps) {
  const { panes, dividers } = useMemo(() => layoutRects(layout), [layout]);
  const order = paneIds(layout);

  // Panes follow the reading order in the document too, for the Tab key. Moving
  // an element there resets its scroll position and plays its entrance again,
  // so the first is put back and the second is skipped.
  const scrolled = useRef(new Map<Element, number>());
  const orderKey = order.join(" ");
  const shownBefore = useRef(new Set<PaneId>());
  useLayoutEffect(() => {
    for (const pane of areaRef.current?.querySelectorAll<HTMLElement>(":scope > .pane") ?? []) {
      if (shownBefore.current.has(pane.dataset.paneId ?? "")) finishAnimations(pane);
    }
    shownBefore.current = new Set(orderKey.split(" "));
    for (const [element, top] of scrolled.current) {
      if (!element.isConnected) scrolled.current.delete(element);
      else if (element.scrollTop !== top) element.scrollTop = top;
    }
  }, [areaRef, orderKey]);

  /** Places everything for a layout without React, while a divider is dragged. */
  function preview(next: PaneLayout) {
    const area = areaRef.current;
    if (!area) return;
    const rects = layoutRects(next);
    for (const element of area.querySelectorAll<HTMLElement>(":scope > [data-pane-id]")) {
      const rect = rects.panes.get(element.dataset.paneId ?? "");
      if (rect) Object.assign(element.style, paneStyle(rect));
    }
    for (const divider of rects.dividers) {
      const element = area.querySelector<HTMLElement>(`:scope > [data-split-id="${divider.id}"]`);
      if (element) Object.assign(element.style, dividerStyle(divider));
    }
  }

  return (
    <main
      ref={areaRef}
      className="pane-area"
      aria-label="Editor"
      data-panes={order.length}
      onScrollCapture={(event) => {
        if (!(event.target instanceof Element)) return;
        scrolled.current.set(event.target, event.target.scrollTop);
        if (scrolled.current.size > 24) {
          for (const element of scrolled.current.keys()) {
            if (!element.isConnected) scrolled.current.delete(element);
          }
        }
      }}
    >
      {order.map((id) => renderPane(id, panes.get(id)!))}
      {dividers.map((divider) => (
        <PaneDivider
          key={divider.id}
          divider={divider}
          layout={layout}
          getArea={() => areaRef.current}
          onPreview={preview}
          onResize={onResize}
        />
      ))}
      {children}
    </main>
  );
}

export function finishAnimations(element: HTMLElement) {
  for (const animation of element.getAnimations?.({ subtree: true }) ?? []) {
    // Cut-off text fades by a scroll timeline, which is a state and not a movement:
    // ended, it would never fade again.
    if (animation.timeline !== document.timeline) continue;
    // A spinner has no end to go to.
    if (animation.effect?.getComputedTiming().endTime !== Infinity) animation.finish();
  }
}

function dividerStyle({ area, share, direction }: DividerRect): CSSProperties {
  const percent = (value: number) => `${value * 100}%`;
  return direction === "row"
    ? {
        left: percent(area.x + area.width * share),
        top: percent(area.y),
        height: percent(area.height),
      }
    : {
        top: percent(area.y + area.height * share),
        left: percent(area.x),
        width: percent(area.width),
      };
}

interface DividerDrag {
  pointerId: number;
  /** Pointer position and share at the start, and pixels per whole share. */
  start: number;
  share: number;
  room: number;
  next: number;
  frame: number | null;
}

const STEP = 16;
const BIG_STEP = 64;

/**
 * The line between two panes: a WAI-ARIA window splitter. Drag it, or focus it
 * and use the arrow keys (Shift for bigger steps), Home and End; double-click
 * or Enter shares the space evenly. A drag moves panes once per frame and
 * reaches React only on release; Escape puts it back.
 */
function PaneDivider({
  divider,
  layout,
  getArea,
  onPreview,
  onResize,
}: {
  divider: DividerRect;
  layout: PaneLayout;
  getArea: () => HTMLElement | null;
  onPreview: (layout: PaneLayout) => void;
  onResize: (id: SplitId, ratio: number | null) => void;
}) {
  const { id, direction, area, share } = divider;
  const dragRef = useRef<DividerDrag | null>(null);
  const [dragging, setDragging] = useState(false);
  const latest = useRef({ layout, onPreview });
  latest.current = { layout, onPreview };
  const row = direction === "row";

  function room(): number {
    const size = areaSize(getArea());
    return row ? size.width * area.width : size.height * area.height;
  }

  const clamp = (value: number) => clampShare(layout, id, value, areaSize(getArea()));

  useEffect(() => {
    if (!dragging) return;
    const root = document.documentElement;
    root.setAttribute("data-panel-resizing", row ? "row" : "column");
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      cancel();
    }
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      root.removeAttribute("data-panel-resizing");
      window.removeEventListener("keydown", onKeyDown, true);
      const frame = dragRef.current?.frame;
      if (frame) cancelAnimationFrame(frame);
    };
    // The listeners live as long as the drag; it reads the rest through refs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dragging]);

  function cancel() {
    const drag = dragRef.current;
    if (!drag) return;
    if (drag.frame !== null) cancelAnimationFrame(drag.frame);
    dragRef.current = null;
    setDragging(false);
    latest.current.onPreview(latest.current.layout);
  }

  function handlePointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    event.preventDefault();
    const element = getArea();
    const rect = element?.getBoundingClientRect();
    // Screen pixels per CSS pixel: the browser preview zooms the page with CSS.
    const scale = rect && element && element.offsetWidth > 0 ? rect.width / element.offsetWidth : 1;
    dragRef.current = {
      pointerId: event.pointerId,
      start: row ? event.clientX : event.clientY,
      share,
      room: room() * scale,
      next: share,
      frame: null,
    };
    event.currentTarget.setPointerCapture?.(event.pointerId);
    setDragging(true);
  }

  function handlePointerMove(event: ReactPointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || event.pointerId !== drag.pointerId || drag.room <= 0) return;
    const moved = (row ? event.clientX : event.clientY) - drag.start;
    drag.next = clamp(drag.share + moved / drag.room);
    if (drag.frame !== null) return;
    drag.frame = requestAnimationFrame(() => {
      drag.frame = null;
      onPreview(setRatio(layout, id, drag.next));
    });
  }

  function handlePointerUp(event: ReactPointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || event.pointerId !== drag.pointerId) return;
    if (drag.frame !== null) cancelAnimationFrame(drag.frame);
    dragRef.current = null;
    setDragging(false);
    if (drag.next !== drag.share) onResize(id, drag.next);
  }

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    const pixels = room();
    const step = (event.shiftKey ? BIG_STEP : STEP) / (pixels > 0 ? pixels : 800);
    let next: number | null;
    switch (event.key) {
      case row ? "ArrowLeft" : "ArrowUp":
        next = clamp(share - step);
        break;
      case row ? "ArrowRight" : "ArrowDown":
        next = clamp(share + step);
        break;
      case "Home":
        next = clamp(0);
        break;
      case "End":
        next = clamp(1);
        break;
      case "Enter":
        next = null;
        break;
      default:
        return;
    }
    event.preventDefault();
    onResize(id, next);
  }

  const percent = Math.round(share * 100);
  return (
    <div
      className="pane-divider"
      data-split-id={id}
      data-direction={direction}
      data-dragging={dragging ? "true" : undefined}
      style={dividerStyle(divider)}
      role="separator"
      aria-orientation={row ? "vertical" : "horizontal"}
      aria-label="Resize panes"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      aria-valuetext={`${percent}% and ${100 - percent}%`}
      tabIndex={0}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={cancel}
      onLostPointerCapture={cancel}
      onKeyDown={handleKeyDown}
      onDoubleClick={() => onResize(id, null)}
    />
  );
}
