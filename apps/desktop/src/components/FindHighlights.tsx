import { useEffect, useMemo, useRef, type ReactNode, type RefObject } from "react";
import { findOccurrences } from "../find";

/**
 * Find highlights for the section title. Text inside an input cannot be marked
 * up, so this paints the same text, transparent, in a layer behind the field
 * (same box, font and wrapping) with each match in a `<mark>`; the field is
 * transparent, so the tints show through under its text. The layer follows
 * the field's scroll, and the current match is scrolled into view. The body
 * editor tints its matches with ProseMirror decorations instead (`BodyEditor`).
 */
export function FieldHighlights({
  fieldRef,
  text,
  query,
  current,
}: {
  fieldRef: RefObject<HTMLInputElement | null>;
  text: string;
  query: string;
  /** Index of the current match in this field, or null. */
  current: number | null;
}) {
  const mirrorRef = useRef<HTMLDivElement>(null);
  const ranges = useMemo(() => findOccurrences(text, query), [text, query]);

  useEffect(() => {
    const field = fieldRef.current;
    const mirror = mirrorRef.current;
    if (!field || !mirror) return;
    const sync = () => {
      mirror.scrollTop = field.scrollTop;
      mirror.scrollLeft = field.scrollLeft;
    };
    sync();
    field.addEventListener("scroll", sync);
    return () => field.removeEventListener("scroll", sync);
  }, [fieldRef]);

  // Passive, so it comes after the pane puts the section's own scroll back.
  useEffect(() => {
    if (current === null) return;
    const mirror = mirrorRef.current;
    const field = fieldRef.current;
    const mark = mirror?.querySelector<HTMLElement>("mark[data-current]");
    if (!mirror || !field || !mark) return;
    // Scrolling the mark moves the layer (and the editor column); the field follows the layer.
    mark.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    field.scrollTop = mirror.scrollTop;
    field.scrollLeft = mirror.scrollLeft;
  }, [current, query, fieldRef]);

  const segments: ReactNode[] = [];
  let at = 0;
  ranges.forEach(([start, end], index) => {
    if (start > at) segments.push(text.slice(at, start));
    segments.push(
      <mark
        key={start}
        className="find-hit"
        data-current={index === current ? "true" : undefined}
      >
        {text.slice(start, end)}
      </mark>
    );
    at = end;
  });
  if (at < text.length) segments.push(text.slice(at));

  return (
    <div ref={mirrorRef} className="find-mirror find-mirror--title" aria-hidden="true">
      {segments}
    </div>
  );
}
