import { useState, type ReactNode } from "react";
import { ArrowRight } from "lucide-react";
import { describeFormatChange } from "../sectionChanges";
import type { ExcerptCut, FormatChange, InlineMarks, SemanticFacet } from "../types/ipc";

/** Formatting changes listed before "Show more". */
const SHOWN_FORMAT_CHANGES = 5;
/** Letters that fade where an excerpt was cut. */
const FADE_CHARS = 10;
const CUT_MARK = "...";
const WHOLE: ExcerptCut = { start: false, end: false };

export type EditFacet = Extract<SemanticFacet, { Edit: unknown }>["Edit"];

/** Whether an edit changed how the text looks but not what it says. */
export function isFormattingOnly(edit: EditFacet): boolean {
  return !!edit.formatting_changed && edit.before_excerpt === edit.after_excerpt;
}

/** Part of a text, faded where it was cut off instead of ending in dots. */
function Excerpt({ text, cut = WHOLE }: { text: string; cut?: ExcerptCut }) {
  let shown = text;
  if (cut.start && shown.startsWith(CUT_MARK)) shown = shown.slice(CUT_MARK.length);
  if (cut.end && shown.endsWith(CUT_MARK)) shown = shown.slice(0, -CUT_MARK.length);
  const letters = Array.from(shown);
  // A short excerpt cut at both ends still keeps something solid in the middle.
  const fade = Math.min(FADE_CHARS, Math.floor(letters.length / 3));
  const from = cut.start ? fade : 0;
  const to = letters.length - (cut.end ? fade : 0);
  return (
    <>
      {cut.start && (
        <>
          <span className="sr-only">… </span>
          <span className="cut-start">{letters.slice(0, from).join("")}</span>
        </>
      )}
      {letters.slice(from, to).join("")}
      {cut.end && (
        <>
          <span className="cut-end">{letters.slice(to).join("")}</span>
          <span className="sr-only"> …</span>
        </>
      )}
    </>
  );
}

/** The text as its new formats show it. */
function withMarks(content: ReactNode, marks: InlineMarks): ReactNode {
  let node = content;
  if (marks.code) node = <code>{node}</code>;
  if (marks.strike) node = <s>{node}</s>;
  if (marks.italic) node = <em>{node}</em>;
  if (marks.bold) node = <strong>{node}</strong>;
  if (marks.link) node = <span className="digest-format-link">{node}</span>;
  return node;
}

function FormatChangeItem({ change }: { change: FormatChange }) {
  const what = describeFormatChange(change);
  return (
    <li className="digest-excerpt" data-block={change.block?.to.type}>
      <span className="digest-excerpt-tag">
        {typeof what === "string" ? (
          what
        ) : (
          <>
            {what.from}
            <ArrowRight size={12} aria-hidden="true" />
            <span className="sr-only"> to </span>
            {what.to}
          </>
        )}
      </span>
      <p className="digest-excerpt-text">
        {withMarks(
          <Excerpt text={change.text} cut={{ start: false, end: !!change.cut }} />,
          change.added
        )}
      </p>
    </li>
  );
}

function FormatChangeList({ changes }: { changes: FormatChange[] }) {
  const [all, setAll] = useState(false);
  const shown = all ? changes : changes.slice(0, SHOWN_FORMAT_CHANGES);
  const more = changes.length - shown.length;
  return (
    <>
      <ul className="digest-format-list" aria-label="Formatting changes">
        {shown.map((change, index) => (
          <FormatChangeItem key={index} change={change} />
        ))}
      </ul>
      {more > 0 && (
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setAll(true)}>
          Show {more} more formatting {more === 1 ? "change" : "changes"}
        </button>
      )}
    </>
  );
}

/** An edit's details: its text before and after, and each formatting change (`FR-036`). */
export function EditDetails({ edit }: { edit: EditFacet }) {
  const changes = edit.format_changes ?? [];
  const formattingOnly = isFormattingOnly(edit);
  return (
    <div className="digest-excerpts">
      {!formattingOnly && (
        <>
          <div className="digest-excerpt digest-excerpt--before">
            <span className="digest-excerpt-tag">Before</span>
            <p className="digest-excerpt-text">
              {edit.before_excerpt ? (
                <Excerpt text={edit.before_excerpt} cut={edit.before_cut} />
              ) : (
                "(empty)"
              )}
            </p>
          </div>
          <div className="digest-excerpt digest-excerpt--after">
            <span className="digest-excerpt-tag">After</span>
            <p className="digest-excerpt-text">
              {edit.after_excerpt ? (
                <Excerpt text={edit.after_excerpt} cut={edit.after_cut} />
              ) : (
                "(empty)"
              )}
            </p>
          </div>
        </>
      )}
      {edit.formatting_changed && (
        <p className="digest-format-note">
          {formattingOnly ? "Formatting changed; the text is the same" : "Formatting changed"}
        </p>
      )}
      {changes.length > 0 ? (
        <FormatChangeList changes={changes} />
      ) : (
        formattingOnly && (
          <div className="digest-excerpt">
            <span className="digest-excerpt-tag">Text</span>
            <p className="digest-excerpt-text">
              {edit.after_excerpt ? (
                <Excerpt text={edit.after_excerpt} cut={edit.after_cut} />
              ) : (
                "(empty)"
              )}
            </p>
          </div>
        )
      )}
    </div>
  );
}
