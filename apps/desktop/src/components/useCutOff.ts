import { useLayoutEffect, type RefObject } from "react";

/**
 * Marks a text field with `data-cut` while its text is longer than it is wide,
 * so its end can fade like other cut-off text (see app.css). Left scrolled, a
 * field goes back to its start: that is the part of a title to read.
 */
export function useCutOff(ref: RefObject<HTMLInputElement | null>, text: string) {
  useLayoutEffect(() => {
    const field = ref.current;
    if (!field) return;
    const mark = () => field.toggleAttribute("data-cut", field.scrollWidth > field.clientWidth + 1);
    mark();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(mark);
    observer.observe(field);
    return () => observer.disconnect();
  }, [ref, text]);

  useLayoutEffect(() => {
    const field = ref.current;
    if (!field) return;
    const toStart = () => {
      field.scrollLeft = 0;
    };
    field.addEventListener("blur", toStart);
    return () => field.removeEventListener("blur", toStart);
  }, [ref]);
}
