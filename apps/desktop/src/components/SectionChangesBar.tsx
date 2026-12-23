import { X } from "lucide-react";
import { RANGE_WORDS, rangeKinds, type SectionChanges } from "../sectionChanges";

/**
 * The key to the marks in a section reached with "Go to section", and the way
 * to put them away. Each word wears the mark it names, so no colour has to be
 * learned. It stays at the foot of the pane while the text scrolls.
 */
export function SectionChangesBar({
  changes,
  onHide,
}: {
  changes: SectionChanges;
  onHide: () => void;
}) {
  return (
    <div className="changes-bar" role="group" aria-label="Changes since your last review">
      <span className="changes-bar-title">Since your last review</span>
      <ul className="changes-bar-list">
        {changes.notes.map((note) => (
          <li key={note.key} className={`changes-bar-note facet-badge--${note.key}`}>
            <span className="facet-dot" aria-hidden="true" />
            <span data-truncate="">{note.text}</span>
          </li>
        ))}
        {rangeKinds(changes.ranges).map((kind) => (
          <li key={kind}>
            {kind === "removed" && <span className="change-gap" aria-hidden="true" />}
            <span className={kind === "removed" ? undefined : `change-mark change-mark--${kind}`}>
              {RANGE_WORDS[kind]}
            </span>
          </li>
        ))}
      </ul>
      <button
        type="button"
        className="icon-btn icon-btn--square"
        aria-label="Hide changes"
        data-tooltip="Hide changes (Esc)"
        onClick={onHide}
      >
        <X size={16} aria-hidden="true" />
      </button>
    </div>
  );
}
