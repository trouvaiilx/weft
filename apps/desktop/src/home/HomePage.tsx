import { useEffect, useRef, useState, type FormEvent } from "react";
import { ArrowUp, ChevronDown, Columns2, FileInput, FileText, Users } from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import { ariaShortcut, formatShortcut, useContextMenu } from "../components/ContextMenu";
import { LiveDocMark } from "../live/LiveUi";
import { usePaneDomId } from "../panes/paneDom";
import { IMPORT_SHORTCUT } from "../shortcuts";
import type { DocumentId, DocumentSummary, StudyMode } from "../types/ipc";
import { greetingFor } from "./greeting";
import { recentDocuments, timeAgo, type RecentVisit } from "./recentDocuments";
import { STARTERS } from "./starters";

const RECENT_ROWS = 5;

export interface HomePageProps {
  displayName: string | null;
  documents: DocumentSummary[];
  visits: readonly RecentVisit[];
  studyMode: StudyMode;
  /** Its pane has the focus, so the title field may take the keyboard. */
  focused: boolean;
  /** Panes of the last session, when it was a split that can be brought back. */
  lastSessionPanes: number | null;
  onReopenLastSession: () => Promise<void>;
  onCreateDocument: (title: string, sections: readonly string[]) => Promise<void>;
  onOpenDocument: (docId: DocumentId) => Promise<void>;
  onImportWeft: () => Promise<void>;
  onJoinLive: () => void;
}

/** The time, every minute, for what is said by the clock. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(timer);
  }, []);
  return now;
}

/**
 * What a pane shows with no document open: at launch, and for New document. One
 * place to start something, and the way back to what was open lately.
 */
export function HomePage({
  displayName,
  documents,
  visits,
  studyMode,
  focused,
  lastSessionPanes,
  onReopenLastSession,
  onCreateDocument,
  onOpenDocument,
  onImportWeft,
  onJoinLive,
}: HomePageProps) {
  const domId = usePaneDomId();
  const { openMenu, openOwner } = useContextMenu();
  const now = useNow();
  // One greeting per visit.
  const [pick] = useState(() => Math.random());
  const [title, setTitle] = useState("");
  const [starterId, setStarterId] = useState(STARTERS[0].id);
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const titleRef = useRef<HTMLInputElement>(null);

  const starter = STARTERS.find(({ id }) => id === starterId) ?? STARTERS[0];
  const recent = recentDocuments(documents, visits, RECENT_ROWS);
  const errorId = domId("home-title-error");
  const sectionsId = domId("home-sections");
  const starterOwner = domId("home-starter");

  // Ready to type, unless the keyboard is already somewhere.
  const takesFocus = useRef(focused);
  useEffect(() => {
    if (takesFocus.current && document.activeElement === document.body) {
      titleRef.current?.focus({ preventScroll: true });
    }
  }, []);

  async function handleCreate(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (submitting) return;
    const trimmed = title.trim();
    if (!trimmed) {
      setError("Give the document a name first.");
      titleRef.current?.focus();
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      await onCreateDocument(trimmed, starter.sections);
    } catch (err) {
      setError(getErrorMessage(err, "Could not create document."));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="home">
      <div className="home-inner">
        <h1 className="home-greeting">
          {greetingFor(displayName, now, pick, documents.length === 0)}
        </h1>

        <form className="home-composer" onSubmit={handleCreate}>
          <label htmlFor={domId("home-title")} className="sr-only">
            Document title
          </label>
          <input
            ref={titleRef}
            id={domId("home-title")}
            type="text"
            className="home-title-input"
            data-home-title=""
            placeholder="Name a new document"
            autoComplete="off"
            value={title}
            aria-invalid={error ? "true" : undefined}
            aria-describedby={error ? errorId : undefined}
            onChange={(e) => {
              setTitle(e.target.value);
              if (error) setError(null);
            }}
            readOnly={submitting}
          />
          <div className="home-composer-row">
            <button
              type="button"
              className="home-starter"
              aria-label={`Start with: ${starter.label}`}
              aria-describedby={starter.sections.length > 0 ? sectionsId : undefined}
              aria-haspopup="menu"
              aria-expanded={openOwner === starterOwner}
              onClick={(event) =>
                openMenu({
                  label: "Start with",
                  items: STARTERS.map((option) => ({
                    id: option.id,
                    label: option.label,
                    description:
                      option.sections.length > 0 ? option.sections.join(", ") : "No sections yet",
                    checked: option.id === starter.id,
                    radio: true,
                    onSelect: () => setStarterId(option.id),
                  })),
                  anchor: event.currentTarget,
                  owner: starterOwner,
                  returnFocus: event.currentTarget,
                })
              }
            >
              <starter.icon size={16} aria-hidden="true" />
              <span>{starter.label}</span>
              <ChevronDown size={14} aria-hidden="true" />
            </button>
            {starter.sections.length > 0 && (
              <span id={sectionsId} className="home-sections" data-truncate="">
                {starter.sections.join(", ")}
              </span>
            )}
            <button
              type="submit"
              className="home-create"
              aria-label="Create document"
              data-tooltip="Create document"
              data-tooltip-keys="Enter"
              data-ready={title.trim() ? "true" : undefined}
              aria-disabled={submitting ? "true" : undefined}
            >
              <ArrowUp size={16} aria-hidden="true" />
            </button>
          </div>
        </form>
        {error && (
          <p id={errorId} className="inline-feedback-err home-error" role="alert">
            {error}
          </p>
        )}

        <div className="home-links">
          <button
            type="button"
            className="home-link"
            aria-keyshortcuts={ariaShortcut(IMPORT_SHORTCUT)}
            data-tooltip="Import .weft"
            data-tooltip-keys={formatShortcut(IMPORT_SHORTCUT)}
            onClick={() => void onImportWeft()}
          >
            <FileInput size={16} aria-hidden="true" />
            <span>Import .weft</span>
          </button>
          <button
            type="button"
            className="home-link"
            aria-haspopup="dialog"
            disabled={displayName === null}
            onClick={onJoinLive}
          >
            <Users size={16} aria-hidden="true" />
            <span>Join a live document</span>
          </button>
          {lastSessionPanes !== null && (
            <button
              type="button"
              className="home-link"
              onClick={() => void onReopenLastSession()}
            >
              <Columns2 size={16} aria-hidden="true" />
              <span>Reopen last split view ({lastSessionPanes} panes)</span>
            </button>
          )}
        </div>

        {recent.length > 0 && (
          <section className="home-recent" aria-labelledby={domId("home-recent")}>
            <h2 id={domId("home-recent")} className="home-recent-heading">
              Recent
            </h2>
            <ul className="home-recent-list">
              {recent.map(({ doc, atMs }) => {
                const unreviewed =
                  typeof doc.review_state === "object" && "Unreviewed" in doc.review_state
                    ? doc.review_state.Unreviewed.unreviewed_change_count
                    : null;
                return (
                  <li key={doc.doc_id}>
                    <button
                      type="button"
                      className="home-recent-row"
                      data-truncate-host=""
                      onClick={() => void onOpenDocument(doc.doc_id)}
                    >
                      <FileText size={16} aria-hidden="true" />
                      <span className="home-recent-title" data-truncate="">
                        {doc.title}
                      </span>
                      <LiveDocMark docId={doc.doc_id} />
                      {studyMode === "Review" && unreviewed !== null && (
                        <span className="doc-badge doc-badge--unreviewed">
                          <span className="sr-only">Unreviewed · </span>
                          {unreviewed}
                        </span>
                      )}
                      {atMs !== null && (
                        <time className="home-recent-time" dateTime={new Date(atMs).toISOString()}>
                          {timeAgo(atMs, now.getTime())}
                        </time>
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        )}
      </div>
    </div>
  );
}
