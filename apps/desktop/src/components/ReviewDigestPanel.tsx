import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import {
  AlertCircle,
  AlertTriangle,
  ArrowRight,
  CheckCheck,
  ChevronRight,
  ChevronsDownUp,
  ChevronsUpDown,
  Copy,
  FileText,
  Filter,
  GitCommitHorizontal,
  HelpCircle,
  ListFilter,
  PanelLeft,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type {
  ClashChoice,
  ContributorInfo,
  DiffDigest,
  DiffEntry,
  DocumentId,
  DocumentRenameEntry,
  NodeId,
  ProjectedTree,
  RationaleStatus,
  SemanticFacet,
  TextClash,
  TombstoneRecord,
} from "../types/ipc";
import { menuPositionFromEvent, useContextMenu, type MenuEntry } from "./ContextMenu";
import { contributorSummary } from "./contributors";
import { ClashList } from "./DigestClashes";
import { EditDetails, isFormattingOnly } from "./DigestEdit";
import { getFacetMeta, uniqueFacetSegments } from "./DocumentTree";
import { usePaneDomId } from "../panes/paneDom";
import { resolveNodeTitle } from "../sectionChanges";

export type DigestFilter =
  | "All"
  | "Add"
  | "Edit"
  | "Rename"
  | "Move"
  | "Delete"
  | "Conflict";

const DIGEST_FILTERS: DigestFilter[] = [
  "All",
  "Add",
  "Edit",
  "Rename",
  "Move",
  "Delete",
  "Conflict",
];

interface ReviewDigestPanelProps {
  docId: DocumentId | null;
  digest: DiffDigest | null;
  tree: ProjectedTree | null;
  /** Laid over the editor instead of beside it, where a pane is too narrow. */
  overlay?: boolean;
  /** Escape closes an overlaid digest. */
  onClose?: () => void;
  /** Opens a section and shows what changed in it. */
  onGoToSection: (nodeId: NodeId) => void;
  onInspectTombstone: (
    entry: DiffEntry,
    tombstone: TombstoneRecord | null
  ) => void;
  onMarkReviewed: (docId: DocumentId, targetHeads: string[]) => Promise<void>;
  /** Makes the words of a clash what the user chose (`FR-054`). */
  onSettleClash: (
    docId: DocumentId,
    nodeId: NodeId,
    clashId: string,
    choice: ClashChoice
  ) => Promise<void>;
  onRefreshDigest?: (docId: DocumentId) => Promise<void>;
}

const NO_CLASHES: TextClash[] = [];

function clashesOf(entry: DiffEntry): TextClash[] {
  return entry.clashes ?? NO_CLASHES;
}

function matchesDigestFilter(entry: DiffEntry, filter: DigestFilter): boolean {
  if (filter === "All") return true;
  if (filter === "Add") return entry.facets.some((f) => f === "Add");
  if (filter === "Delete") return entry.facets.some((f) => f === "Delete");
  if (filter === "Edit") {
    return entry.facets.some((f) => typeof f === "object" && "Edit" in f);
  }
  if (filter === "Rename") {
    return entry.facets.some((f) => typeof f === "object" && "Rename" in f);
  }
  if (filter === "Move") {
    return entry.facets.some((f) => typeof f === "object" && "Move" in f);
  }
  return (
    entry.is_compound_or_conflict ||
    clashesOf(entry).length > 0 ||
    entry.facets.some(
      (f) => typeof f === "object" && ("Rescued" in f || "CycleResolved" in f)
    )
  );
}

/** The document-title card belongs to All, Rename, and Conflict when flagged. */
function matchesDocumentRenameFilter(
  rename: DocumentRenameEntry,
  filter: DigestFilter
): boolean {
  return (
    filter === "All" || filter === "Rename" || (filter === "Conflict" && rename.is_conflict)
  );
}

const DOCUMENT_RENAME_FACETS: SemanticFacet[] = [
  { Rename: { old_title: "", new_title: "" } },
];

/** What happened, as the change list says it. */
const FACET_PHRASES: Record<string, string> = {
  add: "Added",
  edit: "Edited",
  rename: "Renamed",
  move: "Moved",
  delete: "Deleted",
  rescued: "Rescued",
  "cycle-resolved": "Cycle resolved",
};

/** An edit says whether the text, its formatting, or both changed. */
function editPhrase(facets: SemanticFacet[]): string {
  const edits = facets.flatMap((facet) =>
    typeof facet === "object" && "Edit" in facet ? [facet.Edit] : []
  );
  if (edits.length > 0 && edits.every(isFormattingOnly)) return "Formatted";
  return edits.some((edit) => edit.formatting_changed) ? "Edited, formatted" : "Edited";
}

/** One line under an item's title: coloured dots with what happened, then who. */
function DigestItemMeta({
  facets,
  contributors,
}: {
  facets: SemanticFacet[];
  contributors: ContributorInfo[];
}) {
  const who = contributorSummary(contributors);
  return (
    <span className="digest-item-meta">
      {uniqueFacetSegments(facets).map((meta) => (
        <span key={meta.key} className={`digest-item-facet facet-badge--${meta.key}`}>
          <span className="facet-dot" aria-hidden="true" />
          {meta.key === "edit" ? editPhrase(facets) : (FACET_PHRASES[meta.key] ?? meta.label)}
        </span>
      ))}
      {who && <span className="digest-item-who">by {who}</span>}
    </span>
  );
}

/** Who made the change: names in a line, an unknown actor marked as such. */
function DigestPeople({ contributors }: { contributors: ContributorInfo[] }) {
  if (contributors.length === 0) return null;
  return (
    <p className="digest-people">
      <span className="digest-people-label">By</span>{" "}
      {contributors.map((contributor, index) => (
        <span key={contributor.actor_id_hex}>
          {index > 0 && ", "}
          <span
            className={`digest-person${contributor.is_unknown_actor ? " digest-person--unknown" : ""}`}
            data-tooltip={`Actor ID ${contributor.actor_id_hex}`}
          >
            {contributor.is_unknown_actor && <HelpCircle size={12} aria-hidden="true" />}
            {contributor.display_label}
          </span>
        </span>
      ))}
    </p>
  );
}

/** The authors' notes, quoted; a quiet line when there is none. */
function DigestNotes({ rationales }: { rationales: RationaleStatus[] }) {
  const provided = rationales.filter(
    (item): item is Extract<RationaleStatus, { Provided: unknown }> =>
      typeof item === "object" && item !== null && "Provided" in item
  );
  if (provided.length === 0) {
    return <p className="digest-note-empty">No rationale note provided</p>;
  }
  return (
    <ul className="digest-notes" aria-label="Rationale notes">
      {provided.map((item) => (
        <li key={item.Provided.checkpoint_id} className="digest-note">
          <p className="digest-note-text">{item.Provided.note}</p>
          <span className="digest-note-author">{item.Provided.author.display_label}</span>
        </li>
      ))}
    </ul>
  );
}

interface DigestItemProps {
  itemKey: string;
  open: boolean;
  onToggle: () => void;
  menuOpen: boolean;
  onContextMenu: (event: ReactMouseEvent<HTMLElement>) => void;
  /** Data attributes that identify the item (`data-digest-node`, `data-digest-document`). */
  dataAttrs: Record<string, string>;
  stagger: number;
  segments: { key: string }[];
  icon?: ReactNode;
  title: string;
  titleClassName?: string;
  facets: SemanticFacet[];
  contributors: ContributorInfo[];
  conflict: boolean;
  /** Some words in it are waiting for the user to choose. */
  undecided?: boolean;
  children: ReactNode;
}

/**
 * One change: a two-line row (title; what happened and who) that opens in place
 * to show the details. The row is a disclosure button.
 */
function DigestItem({
  itemKey,
  open,
  onToggle,
  menuOpen,
  onContextMenu,
  dataAttrs,
  stagger,
  segments,
  icon,
  title,
  titleClassName,
  facets,
  contributors,
  conflict,
  undecided = false,
  children,
}: DigestItemProps) {
  const detailsId = usePaneDomId()(`digest-details-${itemKey}`);
  return (
    <li
      className="digest-item"
      data-open={open ? "true" : undefined}
      data-menu-open={menuOpen ? "true" : undefined}
      data-conflict={conflict ? "true" : undefined}
      data-truncate-anchor=""
      style={{ "--stagger": Math.min(stagger, 6) } as CSSProperties}
      onContextMenu={onContextMenu}
      {...dataAttrs}
    >
      <button
        type="button"
        className="digest-item-head"
        aria-expanded={open}
        aria-controls={detailsId}
        data-truncate-host=""
        onClick={onToggle}
      >
        <span className="digest-thread-rail" aria-hidden="true">
          {segments.map((seg) => (
            <span key={seg.key} className={`digest-thread-seg provenance-seg--${seg.key}`} />
          ))}
        </span>
        <span className="digest-item-main">
          <span className="digest-item-title-row">
            {icon}
            <span className={`digest-item-title${titleClassName ? ` ${titleClassName}` : ""}`} data-truncate="">
              {title}
            </span>
          </span>
          <DigestItemMeta facets={facets} contributors={contributors} />
        </span>
        {(undecided || conflict) && (
          <span
            className="digest-item-conflict"
            data-tooltip={
              undecided
                ? "People changed the same words at once: open to choose"
                : "Concurrent or compound change: check it closely"
            }
          >
            <AlertTriangle size={14} aria-hidden="true" />
            <span>{undecided ? "Needs a choice" : "Conflict"}</span>
          </span>
        )}
        <ChevronRight size={16} aria-hidden="true" className="digest-item-chevron" />
      </button>
      <div id={detailsId} className="digest-item-details" inert={!open}>
        <div className="digest-item-details-inner">
          <div className="digest-item-details-body">{children}</div>
        </div>
      </div>
    </li>
  );
}

/** ↑ ↓ Home End move between the change rows. */
function handleListKeyDown(event: ReactKeyboardEvent<HTMLUListElement>) {
  const target = event.target as HTMLElement;
  if (event.altKey || !target.classList.contains("digest-item-head")) return;
  const heads = Array.from(
    event.currentTarget.querySelectorAll<HTMLButtonElement>(":scope > li > .digest-item-head")
  );
  const index = heads.indexOf(target as HTMLButtonElement);
  if (index === -1) return;
  let next: number;
  switch (event.key) {
    case "ArrowDown":
      next = Math.min(heads.length - 1, index + 1);
      break;
    case "ArrowUp":
      next = Math.max(0, index - 1);
      break;
    case "Home":
      next = 0;
      break;
    case "End":
      next = heads.length - 1;
      break;
    default:
      return;
  }
  event.preventDefault();
  heads[next]?.focus();
}

export function DigestBadgeRow({
  facets,
  isCompoundOrConflict,
}: {
  facets: SemanticFacet[];
  isCompoundOrConflict: boolean;
}) {
  const uniqueMeta = uniqueFacetSegments(facets);
  return (
    <div className="digest-badge-row">
      {uniqueMeta.map((meta) => (
        <span key={meta.key} className={`facet-badge facet-badge--${meta.key}`}>
          <span className="facet-dot" aria-hidden="true" />
          {meta.label}
        </span>
      ))}
      {isCompoundOrConflict && (
        <span className="conflict-badge">
          <AlertTriangle size={12} aria-hidden="true" />
          <span>Compound / Conflict</span>
        </span>
      )}
    </div>
  );
}

export function DigestContributorList({
  contributors,
}: {
  contributors: ContributorInfo[];
}) {
  if (contributors.length === 0) return null;
  return (
    <div className="digest-contributors">
      {contributors.map((contributor) => (
        <span
          key={contributor.actor_id_hex}
          className={`contributor-chip${contributor.is_unknown_actor ? " contributor-chip--unknown" : ""}`}
          data-tooltip={`Actor ID ${contributor.actor_id_hex}`}
        >
          {contributor.is_unknown_actor ? (
            <span className="contributor-avatar contributor-avatar--unknown" aria-hidden="true">
              <HelpCircle size={12} aria-hidden="true" />
            </span>
          ) : (
            <span className="contributor-avatar" aria-hidden="true">
              {contributor.display_label.trim().charAt(0).toLocaleUpperCase()}
            </span>
          )}
          <span>{contributor.display_label}</span>
        </span>
      ))}
    </div>
  );
}

export function DigestRationaleList({
  rationales,
}: {
  rationales: RationaleStatus[];
}) {
  const provided = rationales.filter(
    (
      item
    ): item is Extract<RationaleStatus, { Provided: unknown }> =>
      typeof item === "object" && item !== null && "Provided" in item
  );

  if (provided.length === 0) {
    return (
      <div className="digest-rationale digest-rationale--empty">
        No rationale note provided
      </div>
    );
  }

  return (
    <div className="digest-rationale-list">
      {provided.map((item) => (
        <div key={item.Provided.checkpoint_id} className="digest-rationale">
          <div className="digest-rationale-header">
            <GitCommitHorizontal size={14} aria-hidden="true" />
            <span className="digest-rationale-author">
              {item.Provided.author.display_label}
            </span>
          </div>
          <p className="digest-rationale-note">{item.Provided.note}</p>
        </div>
      ))}
    </div>
  );
}

function FacetDetailBlock({
  facet,
  tree,
}: {
  facet: SemanticFacet;
  tree: ProjectedTree | null;
}) {
  if (facet === "Add" || facet === "Delete") {
    return null;
  }

  if ("Rename" in facet) {
    return (
      <div className="digest-detail-row">
        <span className="digest-detail-label">Renamed</span>
        <span className="digest-trail">
          <span className="digest-trail-old">
            <span className="sr-only">from </span>
            {facet.Rename.old_title}
          </span>
          <ArrowRight size={12} aria-hidden="true" className="digest-trail-arrow" />
          <span className="digest-trail-new">
            <span className="sr-only">to </span>
            {facet.Rename.new_title}
          </span>
        </span>
      </div>
    );
  }

  if ("Move" in facet) {
    const oldTrail =
      facet.Move.old_path.length > 0 ? facet.Move.old_path.join(" / ") : "Root";
    const newTrail =
      facet.Move.new_path.length > 0 ? facet.Move.new_path.join(" / ") : "Root";
    return (
      <div className="digest-detail-row">
        <span className="digest-detail-label">Moved</span>
        <span className="digest-trail">
          <span className="digest-trail-old">
            <span className="sr-only">from </span>
            {oldTrail}
          </span>
          <ArrowRight size={12} aria-hidden="true" className="digest-trail-arrow" />
          <span className="digest-trail-new">
            <span className="sr-only">to </span>
            {newTrail}
          </span>
        </span>
      </div>
    );
  }

  if ("Edit" in facet) {
    return <EditDetails edit={facet.Edit} />;
  }

  if ("Rescued" in facet) {
    const deletedName = resolveNodeTitle(tree, facet.Rescued.deleted_parent_id);
    const rescuedName = resolveNodeTitle(tree, facet.Rescued.rescued_parent_id);
    return (
      <div className="digest-anomaly-note">
        Rescued from deleted parent &ldquo;{deletedName}&rdquo; to{" "}
        <strong>{rescuedName}</strong>
      </div>
    );
  }

  const brokenName = resolveNodeTitle(
    tree,
    facet.CycleResolved.broken_parent_id
  );
  const reassignedName = resolveNodeTitle(
    tree,
    facet.CycleResolved.reassigned_parent_id
  );
  return (
    <div className="digest-anomaly-note">
      Cycle resolved: detached from &ldquo;{brokenName}&rdquo; to{" "}
      <strong>{reassignedName}</strong>
    </div>
  );
}

/** Unreviewed changes in a digest, a document rename included. */
export function digestCount(digest: DiffDigest | null): number {
  return digest ? digest.entries.length + (digest.document_rename ? 1 : 0) : 0;
}

export function ReviewDigestPanel({
  docId,
  digest,
  tree,
  overlay = false,
  onClose,
  onGoToSection,
  onInspectTombstone,
  onMarkReviewed,
  onSettleClash,
  onRefreshDigest,
}: ReviewDigestPanelProps) {
  const domId = usePaneDomId();
  const [prevDocId, setPrevDocId] = useState<DocumentId | null>(docId);
  const [activeFilter, setActiveFilter] = useState<DigestFilter>("All");
  const [marking, setMarking] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [settling, setSettling] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  /** Rows opened to show their details, by node id (or "document"). */
  const [openItems, setOpenItems] = useState<Set<string>>(() => new Set());

  const mountedRef = useRef(true);
  const activeDocIdRef = useRef<DocumentId | null>(docId);
  const markSeqRef = useRef(0);
  const refreshSeqRef = useRef(0);
  const settleSeqRef = useRef(0);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    activeDocIdRef.current = docId;
    markSeqRef.current += 1;
    refreshSeqRef.current += 1;
    settleSeqRef.current += 1;
  }, [docId]);

  if (docId !== prevDocId) {
    setPrevDocId(docId);
    if (prevDocId !== null) {
      setActiveFilter("All");
    }
    setMarking(false);
    setRefreshing(false);
    setSettling(false);
    setActionError(null);
    setOpenItems(new Set());
  }

  const entries = useMemo(() => digest?.entries ?? [], [digest]);
  const documentRename = digest?.document_rename ?? null;
  const itemCount = digestCount(digest);
  const filteredEntries = useMemo(
    () => entries.filter((entry) => matchesDigestFilter(entry, activeFilter)),
    [entries, activeFilter]
  );
  const showDocumentCard =
    documentRename !== null && matchesDocumentRenameFilter(documentRename, activeFilter);

  const filterCounts = useMemo(() => {
    const counts = new Map<DigestFilter, number>();
    for (const filter of DIGEST_FILTERS) {
      counts.set(
        filter,
        entries.reduce(
          (n, entry) => (matchesDigestFilter(entry, filter) ? n + 1 : n),
          documentRename && matchesDocumentRenameFilter(documentRename, filter) ? 1 : 0
        )
      );
    }
    return counts;
  }, [entries, documentRename]);

  const { openMenu, openOwner } = useContextMenu();

  function cardMenu(
    entry: DiffEntry,
    isTombstoned: boolean,
    tombstone: TombstoneRecord | null
  ): MenuEntry[] {
    const filters = DIGEST_FILTERS.filter(
      (filter) => filter !== "All" && matchesDigestFilter(entry, filter)
    );
    const items: MenuEntry[] = [
      isTombstoned
        ? {
            id: "inspect",
            label: "Inspect deleted section",
            icon: Trash2,
            onSelect: () => onInspectTombstone(entry, tombstone),
          }
        : {
            id: "go",
            label: "Go to section",
            icon: PanelLeft,
            onSelect: () => onGoToSection(entry.node_id),
          },
      {
        id: "copy-path",
        label: "Copy section path",
        icon: Copy,
        onSelect: () =>
          navigator.clipboard.writeText(
            [...entry.current_path, entry.display_title].join(" / ")
          ),
      },
    ];
    if (filters.length > 0) {
      items.push({ kind: "separator", id: "sep-filter" });
      for (const filter of filters) {
        items.push({
          id: `filter-${filter}`,
          label: `Show only ${filter === "Conflict" ? "conflicts" : `${filter.toLowerCase()} changes`}`,
          icon: Filter,
          checked: activeFilter === filter,
          onSelect: () => setActiveFilter(activeFilter === filter ? "All" : filter),
        });
      }
    }
    if (activeFilter !== "All") {
      items.push({
        id: "filter-all",
        label: "Show all changes",
        icon: ListFilter,
        onSelect: () => setActiveFilter("All"),
      });
    }
    return items;
  }

  function documentCardMenu(rename: DocumentRenameEntry): MenuEntry[] {
    const filters = DIGEST_FILTERS.filter(
      (filter) => filter !== "All" && matchesDocumentRenameFilter(rename, filter)
    );
    const items: MenuEntry[] = [
      {
        id: "copy-title",
        label: "Copy document title",
        icon: Copy,
        onSelect: () => navigator.clipboard.writeText(rename.new_title),
      },
      { kind: "separator", id: "sep-filter" },
    ];
    for (const filter of filters) {
      items.push({
        id: `filter-${filter}`,
        label: `Show only ${filter === "Conflict" ? "conflicts" : `${filter.toLowerCase()} changes`}`,
        icon: Filter,
        checked: activeFilter === filter,
        onSelect: () => setActiveFilter(activeFilter === filter ? "All" : filter),
      });
    }
    if (activeFilter !== "All") {
      items.push({
        id: "filter-all",
        label: "Show all changes",
        icon: ListFilter,
        onSelect: () => setActiveFilter("All"),
      });
    }
    return items;
  }

  function openDocumentCardMenu(
    event: ReactMouseEvent<HTMLElement>,
    rename: DocumentRenameEntry
  ) {
    if ((window.getSelection()?.toString() ?? "").trim() !== "") return;
    event.preventDefault();
    openMenu({
      label: "Document title change options",
      items: documentCardMenu(rename),
      owner: "card:document",
      ...menuPositionFromEvent(event, event.currentTarget),
    });
  }

  function openCardMenu(
    event: ReactMouseEvent<HTMLElement>,
    entry: DiffEntry,
    isTombstoned: boolean,
    tombstone: TombstoneRecord | null
  ) {
    if ((window.getSelection()?.toString() ?? "").trim() !== "") return;
    event.preventDefault();
    openMenu({
      label: `${entry.display_title} change options`,
      items: cardMenu(entry, isTombstoned, tombstone),
      owner: `card:${entry.node_id}`,
      ...menuPositionFromEvent(event, event.currentTarget),
    });
  }

  const canMarkReviewed = Boolean(
    docId && digest && digest.target_heads.length > 0 && itemCount > 0
  );

  async function handleMarkReviewed() {
    if (!docId || !digest || digest.target_heads.length === 0 || marking) return;
    const targetDocId = docId;
    const seq = ++markSeqRef.current;
    setMarking(true);
    setActionError(null);
    try {
      await onMarkReviewed(targetDocId, [...digest.target_heads]);
    } catch (err) {
      if (
        mountedRef.current &&
        activeDocIdRef.current === targetDocId &&
        markSeqRef.current === seq
      ) {
        setActionError(getErrorMessage(err, "Could not mark snapshot reviewed."));
      }
    } finally {
      if (
        mountedRef.current &&
        activeDocIdRef.current === targetDocId &&
        markSeqRef.current === seq
      ) {
        setMarking(false);
      }
    }
  }

  async function handleSettle(nodeId: NodeId, clash: TextClash, choice: ClashChoice) {
    if (!docId || settling) return;
    const seq = ++settleSeqRef.current;
    const current = () => mountedRef.current && settleSeqRef.current === seq;
    setSettling(true);
    setActionError(null);
    try {
      await onSettleClash(docId, nodeId, clash.id, choice);
    } catch (err) {
      if (current()) setActionError(getErrorMessage(err, "Could not keep that version."));
    } finally {
      if (current()) {
        setSettling(false);
        // The button that was pressed is gone; its row is still there.
        listRef.current
          ?.querySelector<HTMLButtonElement>(`[data-digest-node="${nodeId}"] > .digest-item-head`)
          ?.focus({ preventScroll: true });
      }
    }
  }

  async function handleRefresh() {
    if (!docId || !onRefreshDigest || refreshing) return;
    const targetDocId = docId;
    const seq = ++refreshSeqRef.current;
    setRefreshing(true);
    setActionError(null);
    try {
      await onRefreshDigest(targetDocId);
    } catch (err) {
      if (
        mountedRef.current &&
        activeDocIdRef.current === targetDocId &&
        refreshSeqRef.current === seq
      ) {
        setActionError(getErrorMessage(err, "Could not refresh digest."));
      }
    } finally {
      if (
        mountedRef.current &&
        activeDocIdRef.current === targetDocId &&
        refreshSeqRef.current === seq
      ) {
        setRefreshing(false);
      }
    }
  }

  const snapshotShort =
    digest && digest.target_heads.length > 0
      ? digest.target_heads.map((h) => h.slice(0, 8)).join(", ")
      : null;

  const visibleKeys = [
    ...(showDocumentCard ? ["document"] : []),
    ...filteredEntries.map((entry) => entry.node_id as string),
  ];
  const allOpen = visibleKeys.length > 0 && visibleKeys.every((key) => openItems.has(key));
  const visibleFilters = DIGEST_FILTERS.filter(
    (filter) => filter === "All" || filter === activeFilter || (filterCounts.get(filter) ?? 0) > 0
  );

  function toggleItem(key: string) {
    setOpenItems((prev) => {
      const next = new Set(prev);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  }

  function toggleAll() {
    setOpenItems((prev) => {
      const next = new Set(prev);
      for (const key of visibleKeys) {
        if (allOpen) next.delete(key);
        else next.add(key);
      }
      return next;
    });
  }

  return (
    <aside
      id={domId("review-drawer")}
      className="review-drawer"
      aria-label="Review digest"
      data-overlay={overlay ? "true" : undefined}
      onKeyDown={(event) => {
        if (overlay && event.key === "Escape") {
          event.stopPropagation();
          onClose?.();
        }
      }}
    >
      <div className="review-drawer-header">
        <h2 className="review-drawer-title">Review digest</h2>
        <div className="review-drawer-header-actions">
          {visibleKeys.length > 1 && (
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label={allOpen ? "Collapse all changes" : "Expand all changes"}
              data-tooltip={allOpen ? "Collapse all changes" : "Expand all changes"}
              onClick={toggleAll}
            >
              {allOpen ? (
                <ChevronsDownUp size={16} aria-hidden="true" />
              ) : (
                <ChevronsUpDown size={16} aria-hidden="true" />
              )}
            </button>
          )}
          {docId && onRefreshDigest && (
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Refresh digest"
              data-tooltip="Refresh digest"
              disabled={refreshing}
              onClick={() => void handleRefresh()}
            >
              <RefreshCw
                size={16}
                aria-hidden="true"
                className={refreshing ? "icon-spin" : undefined}
              />
            </button>
          )}
        </div>
      </div>

      <div className="review-drawer-body">
        {!docId || !digest ? (
          <div className="digest-empty-state">
            Open a document to see what collaborators changed since you last
            reviewed it.
          </div>
        ) : (
          <>
            <div className="digest-summary">
              {itemCount > 0 ? (
                <p className="digest-summary-count tabular-nums">
                  {itemCount} unreviewed {itemCount === 1 ? "change" : "changes"}
                </p>
              ) : (
                <p className="digest-reviewed-pill">
                  <CheckCheck size={14} aria-hidden="true" />
                  <span>All changes reviewed</span>
                </p>
              )}
              {itemCount > 0 && (
                <p className="digest-summary-sub">
                  Since your last review. Open a change to see what moved.
                </p>
              )}
            </div>

            {itemCount > 0 && (
              <div className="digest-toolbar">
                <div
                  className="digest-filter-bar"
                  role="group"
                  aria-label="Filter changes by facet"
                >
                  {visibleFilters.map((filter) => {
                    const count = filterCounts.get(filter) ?? 0;
                    return (
                      <button
                        key={filter}
                        type="button"
                        className="digest-filter-chip"
                        aria-pressed={activeFilter === filter}
                        onClick={() => setActiveFilter(filter)}
                      >
                        {filter}{" "}
                        {filter !== "All" && (
                          <span className="digest-filter-count">
                            {count}
                            <span className="sr-only">
                              {count === 1 ? " change" : " changes"}
                            </span>
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {actionError && (
              <div className="digest-error-banner" role="alert">
                <AlertCircle size={16} aria-hidden="true" />
                <span>{actionError}</span>
              </div>
            )}

            {itemCount === 0 ? (
              <div className="digest-empty-state">
                Nothing new from collaborators since your last review.
              </div>
            ) : filteredEntries.length === 0 && !showDocumentCard ? (
              <div className="digest-empty-state">
                <p className="digest-empty-text">
                  No changes match the {activeFilter} filter.
                </p>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setActiveFilter("All")}
                >
                  Show all
                </button>
              </div>
            ) : (
              <ul
                ref={listRef}
                className="digest-list"
                aria-label="Unreviewed changes"
                key={activeFilter}
                onKeyDown={handleListKeyDown}
              >
                {showDocumentCard && documentRename && (
                  <DigestItem
                    itemKey="document"
                    open={openItems.has("document")}
                    onToggle={() => toggleItem("document")}
                    menuOpen={openOwner === "card:document"}
                    onContextMenu={(event) => openDocumentCardMenu(event, documentRename)}
                    dataAttrs={{ "data-digest-document": "true" }}
                    stagger={0}
                    segments={[{ key: "rename" }]}
                    icon={<FileText size={14} aria-hidden="true" className="digest-item-icon" />}
                    title="Document title"
                    facets={DOCUMENT_RENAME_FACETS}
                    contributors={documentRename.contributors}
                    conflict={documentRename.is_conflict}
                  >
                    <FacetDetailBlock
                      facet={{
                        Rename: {
                          old_title: documentRename.old_title,
                          new_title: documentRename.new_title,
                        },
                      }}
                      tree={tree}
                    />
                    <DigestPeople contributors={documentRename.contributors} />
                    <DigestNotes rationales={documentRename.rationales} />
                  </DigestItem>
                )}
                {filteredEntries.map((entry, index) => {
                  const tombstone = tree?.tombstones[entry.node_id] ?? null;
                  const isTombstoned =
                    entry.is_tombstoned ||
                    (!tree?.nodes[entry.node_id] && tombstone !== null);
                  const key = entry.node_id as string;
                  const clashes = isTombstoned ? NO_CLASHES : clashesOf(entry);
                  // The path ends with the section itself; "In" names where it sits.
                  const parentPath =
                    entry.current_path[entry.current_path.length - 1] === entry.display_title
                      ? entry.current_path.slice(0, -1)
                      : entry.current_path;
                  const pathLabel = parentPath.length > 0 ? parentPath.join(" / ") : "Top level";

                  return (
                    <DigestItem
                      key={key}
                      itemKey={key}
                      open={openItems.has(key)}
                      onToggle={() => toggleItem(key)}
                      menuOpen={openOwner === `card:${entry.node_id}`}
                      onContextMenu={(event) =>
                        openCardMenu(event, entry, isTombstoned, tombstone)
                      }
                      dataAttrs={{ "data-digest-node": key }}
                      stagger={index + (showDocumentCard ? 1 : 0)}
                      segments={uniqueFacetSegments(entry.facets)}
                      icon={
                        isTombstoned ? (
                          <Trash2 size={14} aria-hidden="true" className="digest-item-icon" />
                        ) : undefined
                      }
                      title={entry.display_title}
                      titleClassName={isTombstoned ? "digest-item-title--deleted" : undefined}
                      facets={entry.facets}
                      contributors={entry.contributors}
                      conflict={entry.is_compound_or_conflict}
                      undecided={clashes.length > 0}
                    >
                      <p className="digest-node-path" data-truncate="">
                        <span className="digest-people-label">In</span> {pathLabel}
                      </p>
                      {clashes.length > 0 && (
                        <ClashList
                          clashes={clashes}
                          disabled={settling}
                          onSettle={(clash, choice) =>
                            void handleSettle(entry.node_id, clash, choice)
                          }
                        />
                      )}
                      {entry.facets.map((facet, idx) => (
                        <FacetDetailBlock
                          key={`${getFacetMeta(facet).key}-${idx}`}
                          facet={facet}
                          tree={tree}
                        />
                      ))}
                      <DigestPeople contributors={entry.contributors} />
                      <DigestNotes rationales={entry.rationales} />
                      <div className="digest-item-actions">
                        {isTombstoned ? (
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => onInspectTombstone(entry, tombstone)}
                          >
                            <Trash2 size={14} aria-hidden="true" />
                            <span>Inspect deleted section</span>
                          </button>
                        ) : (
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => onGoToSection(entry.node_id)}
                          >
                            <PanelLeft size={14} aria-hidden="true" />
                            <span>Go to section</span>
                          </button>
                        )}
                      </div>
                    </DigestItem>
                  );
                })}
              </ul>
            )}

            {digest.solo_local_nodes_excluded > 0 && (
              <p className="digest-footnote tabular-nums">
                {digest.solo_local_nodes_excluded}{" "}
                {digest.solo_local_nodes_excluded === 1 ? "section" : "sections"} with only
                your own edits {digest.solo_local_nodes_excluded === 1 ? "is" : "are"} not
                listed.
              </p>
            )}
          </>
        )}
      </div>

      {docId && digest && (
        <div className="review-drawer-footer">
          <p className="review-drawer-footer-note">
            {itemCount > 0 ? (
              <>
                Marks{" "}
                {snapshotShort ? (
                  <span className="mono-tabular" data-tooltip="Review snapshot (frozen target heads)">
                    snapshot {snapshotShort}
                  </span>
                ) : (
                  "this snapshot"
                )}{" "}
                as reviewed for you only. Peers are not notified.
              </>
            ) : (
              "Your review frontier is up to date."
            )}
          </p>
          <button
            type="button"
            className="btn btn-primary review-mark-btn"
            disabled={!canMarkReviewed || marking}
            onClick={() => void handleMarkReviewed()}
          >
            <CheckCheck size={16} aria-hidden="true" />
            <span>{marking ? "Marking reviewed…" : "Mark reviewed"}</span>
          </button>
        </div>
      )}
    </aside>
  );
}
