import { AppWindow, FileText, Plus, TextQuote } from "lucide-react";
import { createPortal } from "react-dom";
import { layoutRects, type PaneLayout } from "./layout";
import { paneStyle } from "./EditorPane";
import type { DragSource, DropLayerRefs } from "./usePaneDrag";

/**
 * What a drag shows: a dashed mark in the middle of every pane until the
 * pointer reaches one, then an outline of where the pane would be, which slides
 * as the pointer crosses from side to side; and a chip that names what is being
 * dragged and what dropping would do. `usePaneDrag` moves all of it.
 */
export function PaneDropLayer({
  source,
  layout,
  refs,
}: {
  source: DragSource;
  layout: PaneLayout;
  refs: DropLayerRefs;
}) {
  const Icon =
    source.kind === "pane" ? AppWindow : source.target.nodeId === null ? FileText : TextQuote;
  return (
    <>
      <div ref={refs.layer} className="drop-layer" aria-hidden="true">
        {[...layoutRects(layout).panes]
          .filter(([id]) => source.kind === "open" || id !== source.paneId)
          .map(([id, rect]) => (
            <div key={id} className="drop-hint" style={paneStyle(rect)}>
              <span className="drop-hint-mark">
                <Plus size={20} />
              </span>
            </div>
          ))}
        <div ref={refs.indicator} className="drop-indicator" />
      </div>
      {createPortal(
        <div ref={refs.ghost} className="drag-ghost" aria-hidden="true">
          <Icon size={14} />
          <span className="drag-ghost-title cut-text">{source.title}</span>
          <span ref={refs.label} className="drag-ghost-label" />
        </div>,
        document.querySelector(".app-shell") ?? document.body
      )}
    </>
  );
}
