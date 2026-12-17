import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent as ReactMouseEvent,
} from "react";
import {
  AlertCircle,
  AlertTriangle,
  ArrowRight,
  CheckCheck,
  Copy,
  FileText,
  Filter,
  GitCommitHorizontal,
  HelpCircle,
  ListFilter,
  PanelLeft,
  PanelRightClose,
  PanelRightOpen,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { getErrorMessage } from "../api/weftClient";
import type {
  ContributorInfo,
  DiffDigest,
  DiffEntry,
  DocumentId,
  DocumentRenameEntry,
  NodeId,
  ProjectedTree,
  RationaleStatus,
  SemanticFacet,
  TombstoneRecord,
} from "../types/ipc";
import { menuPositionFromEvent, useContextMenu, type MenuEntry } from "./ContextMenu";
import { getFacetMeta, uniqueFacetSegments } from "./DocumentTree";
import { whenExitAnimationsEnd } from "./Presence";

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
  collapsed: boolean;
  onToggleCollapsed: () => void;
  onSelectNode: (nodeId: NodeId) => void;
  onInspectTombstone: (
    entry: DiffEntry,
    tombstone: TombstoneRecord | null
  ) => void;
  onMarkReviewed: (docId: DocumentId, targetHeads: string[]) => Promise<void>;
  onRefreshDigest?: (docId: DocumentId) => Promise<void>;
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

function resolveNodeTitle(
  tree: ProjectedTree | null,
  nodeId: NodeId | null
): string {
  if (!nodeId) return "Root";
  return (
    tree?.nodes[nodeId]?.title ??
    tree?.tombstones[nodeId]?.title ??
    nodeId.slice(0, 8)
  );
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
          title={`Actor ID ${contributor.actor_id_hex}`}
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
          <span className="mono-tabular digest-trail-old">
            <span className="sr-only">from </span>
            {oldTrail}
          </span>
          <ArrowRight size={12} aria-hidden="true" className="digest-trail-arrow" />
          <span className="mono-tabular digest-trail-new">
            <span className="sr-only">to </span>
            {newTrail}
          </span>
        </span>
      </div>
    );
  }

  if ("Edit" in facet) {
    return (
      <div className="digest-excerpts">
        <div className="digest-excerpt digest-excerpt--before">
          <span className="digest-excerpt-tag">Before</span>
          <p className="digest-excerpt-text">
            {facet.Edit.before_excerpt || "(empty)"}
          </p>
        </div>
        <div className="digest-excerpt digest-excerpt--after">
          <span className="digest-excerpt-tag">After</span>
          <p className="digest-excerpt-text">
            {facet.Edit.after_excerpt || "(empty)"}
          </p>
        </div>
      </div>
    );
  }

  if ("Rescued" in facet) {
    const deletedName = resolveNodeTitle(tree, facet.Rescued.deleted_parent_id);
    const rescuedName = resolveNodeTitle(tree, facet.Rescued.rescued_parent_id);
    return (
      <div className="digest-anomaly-note">
        Rescued from deleted parent &ldquo;{deletedName}&rdquo; to{" "}
        <span className="mono-tabular">{rescuedName}</span>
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
      <span className="mono-tabular">{reassignedName}</span>
    </div>
  );
}

export function ReviewDigestPanel({
  docId,
  digest,
  tree,
  collapsed,
  onToggleCollapsed,
  onSelectNode,
  onInspectTombstone,
  onMarkReviewed,
  onRefreshDigest,
}: ReviewDigestPanelProps) {
  const [prevDocId, setPrevDocId] = useState<DocumentId | null>(docId);
  const [activeFilter, setActiveFilter] = useState<DigestFilter>("All");
  const [marking, setMarking] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const mountedRef = useRef(true);
  const activeDocIdRef = useRef<DocumentId | null>(docId);
  const markSeqRef = useRef(0);
  const refreshSeqRef = useRef(0);

  // Collapsing slides the drawer out first, then the column narrows; focus
  // follows the toggle to its counterpart (Collapse ↔ Expand).
  const [closing, setClosing] = useState(false);
  const drawerRef = useRef<HTMLElement>(null);
  const collapseBtnRef = useRef<HTMLButtonElement>(null);
  const expandBtnRef = useRef<HTMLButtonElement>(null);
  const focusToggleRef = useRef(false);
  const onToggleCollapsedRef = useRef(onToggleCollapsed);
  onToggleCollapsedRef.current = onToggleCollapsed;

  useEffect(() => {
    if (!closing) return;
    const finish = () => {
      setClosing(false);
      onToggleCollapsedRef.current();
    };
    const drawer = drawerRef.current;
    if (!drawer) {
      finish();
      return;
    }
    return whenExitAnimationsEnd(drawer, finish, { subtree: false });
  }, [closing]);

  useLayoutEffect(() => {
    if (!focusToggleRef.current) return;
    focusToggleRef.current = false;
    (collapsed ? expandBtnRef : collapseBtnRef).current?.focus({ preventScroll: true });
  }, [collapsed]);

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
  }, [docId]);

  if (docId !== prevDocId) {
    setPrevDocId(docId);
    if (prevDocId !== null) {
      setActiveFilter("All");
    }
    setMarking(false);
    setRefreshing(false);
    setActionError(null);
  }

  const entries = useMemo(() => digest?.entries ?? [], [digest]);
  const documentRename = digest?.document_rename ?? null;
  const itemCount = entries.length + (documentRename ? 1 : 0);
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
            onSelect: () => onSelectNode(entry.node_id),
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

  if (collapsed) {
    return (
      <aside
        className="review-drawer review-drawer--collapsed"
        aria-label="Review digest"
      >
        <button
          ref={expandBtnRef}
          type="button"
          className="icon-btn"
          aria-label="Expand review digest"
          onClick={() => {
            focusToggleRef.current = true;
            onToggleCollapsed();
          }}
        >
          <PanelRightOpen size={16} aria-hidden="true" />
        </button>
        {itemCount > 0 && (
          <span
            className="digest-collapsed-count tabular-nums"
            title={`${itemCount} unreviewed ${itemCount === 1 ? "change" : "changes"}`}
          >
            {itemCount}
          </span>
        )}
      </aside>
    );
  }

  const snapshotShort =
    digest && digest.target_heads.length > 0
      ? digest.target_heads.map((h) => h.slice(0, 8)).join(", ")
      : "initial";

  return (
    <aside
      ref={drawerRef}
      className="review-drawer"
      aria-label="Review digest"
      data-closing={closing ? "true" : undefined}
      inert={closing}
    >
      <div className="review-drawer-header">
        <h2 className="review-drawer-title">Review digest</h2>
        <div className="review-drawer-header-actions">
          {docId && onRefreshDigest && (
            <button
              type="button"
              className="icon-btn icon-btn--square"
              aria-label="Refresh digest"
              title="Refresh digest"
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
          <button
            ref={collapseBtnRef}
            type="button"
            className="icon-btn icon-btn--square"
            aria-label="Collapse review digest"
            title="Collapse"
            onClick={() => {
              focusToggleRef.current = true;
              setClosing(true);
            }}
          >
            <PanelRightClose size={16} aria-hidden="true" />
          </button>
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
            <div className="digest-summary-strip">
              <div className="digest-summary-main">
                {itemCount > 0 ? (
                  <span className="review-drawer-summary-pill tabular-nums">
                    {itemCount} unreviewed{" "}
                    {itemCount === 1 ? "change" : "changes"}
                  </span>
                ) : (
                  <span className="digest-reviewed-pill">
                    <CheckCheck size={14} aria-hidden="true" />
                    <span>All changes reviewed</span>
                  </span>
                )}

                <span
                  className="digest-snapshot-meta mono-tabular"
                  title="Review snapshot (frozen target heads)"
                >
                  Snapshot {snapshotShort}
                </span>
              </div>

              {digest.solo_local_nodes_excluded > 0 && (
                <span className="digest-solo-excluded tabular-nums">
                  {digest.solo_local_nodes_excluded} solo local{" "}
                  {digest.solo_local_nodes_excluded === 1 ? "node" : "nodes"}{" "}
                  excluded (only your own edits)
                </span>
              )}
            </div>

            {itemCount > 0 && (
              <div
                className="digest-filter-bar"
                role="group"
                aria-label="Filter changes by facet"
              >
                {DIGEST_FILTERS.map((filter) => {
                  const count = filterCounts.get(filter) ?? 0;
                  return (
                    <button
                      key={filter}
                      type="button"
                      className="digest-filter-chip"
                      aria-pressed={activeFilter === filter}
                      data-empty={count === 0 ? "true" : undefined}
                      title={`${count} ${count === 1 ? "change" : "changes"}`}
                      onClick={() => setActiveFilter(filter)}
                    >
                      {filter}
                      <span className="digest-filter-count" aria-hidden="true">
                        {count}
                      </span>
                    </button>
                  );
                })}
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
              <div className="digest-card-list" key={activeFilter}>
                {showDocumentCard && documentRename && (
                  <article
                    className="digest-card digest-card--document"
                    data-digest-document="true"
                    data-menu-open={openOwner === "card:document" ? "true" : undefined}
                    style={{ "--stagger": 0 } as CSSProperties}
                    onContextMenu={(event) => openDocumentCardMenu(event, documentRename)}
                  >
                    <div className="digest-thread-rail" aria-hidden="true">
                      <span className="digest-thread-seg provenance-seg--rename" />
                    </div>
                    <div className="digest-card-content">
                      <div className="digest-card-header">
                        <h3 className="digest-document-heading">
                          <FileText size={14} aria-hidden="true" />
                          <span>Document title</span>
                        </h3>
                      </div>
                      <DigestBadgeRow
                        facets={DOCUMENT_RENAME_FACETS}
                        isCompoundOrConflict={documentRename.is_conflict}
                      />
                      <FacetDetailBlock
                        facet={{
                          Rename: {
                            old_title: documentRename.old_title,
                            new_title: documentRename.new_title,
                          },
                        }}
                        tree={tree}
                      />
                      <DigestContributorList contributors={documentRename.contributors} />
                      <DigestRationaleList rationales={documentRename.rationales} />
                    </div>
                  </article>
                )}
                {filteredEntries.map((entry, cardIndex) => {
                  const staggerIndex = cardIndex + (showDocumentCard ? 1 : 0);
                  const segments = uniqueFacetSegments(entry.facets);
                  const tombstone = tree?.tombstones[entry.node_id] ?? null;
                  const isTombstoned =
                    entry.is_tombstoned ||
                    (!tree?.nodes[entry.node_id] && tombstone !== null);

                  return (
                    <article
                      key={entry.node_id}
                      className="digest-card"
                      data-digest-node={entry.node_id}
                      data-menu-open={
                        openOwner === `card:${entry.node_id}` ? "true" : undefined
                      }
                      style={{ "--stagger": Math.min(staggerIndex, 5) } as CSSProperties}
                      onContextMenu={(event) =>
                        openCardMenu(event, entry, isTombstoned, tombstone)
                      }
                    >
                      <div className="digest-thread-rail" aria-hidden="true">
                        {segments.map((seg) => (
                          <span
                            key={seg.key}
                            className={`digest-thread-seg provenance-seg--${seg.key}`}
                          />
                        ))}
                      </div>

                      <div className="digest-card-content">
                        <div className="digest-card-header">
                          <button
                            type="button"
                            className="digest-node-trigger"
                            data-truncate-host=""
                            onClick={() => {
                              if (isTombstoned) {
                                onInspectTombstone(entry, tombstone);
                              } else {
                                onSelectNode(entry.node_id);
                              }
                            }}
                          >
                            {isTombstoned && <Trash2 size={14} aria-hidden="true" />}
                            <span className="digest-node-title" data-truncate="">
                              {entry.display_title}
                            </span>
                            {isTombstoned && (
                              <span className="digest-tombstone-tag">
                                Tombstoned
                              </span>
                            )}
                          </button>

                          <div className="digest-node-path" data-truncate="">
                            {entry.current_path.length > 0
                              ? entry.current_path.join(" / ")
                              : "Root"}
                          </div>
                        </div>

                        <DigestBadgeRow
                          facets={entry.facets}
                          isCompoundOrConflict={entry.is_compound_or_conflict}
                        />

                        {entry.facets.map((facet, idx) => {
                          const meta = getFacetMeta(facet);
                          return (
                            <FacetDetailBlock
                              key={`${meta.key}-${idx}`}
                              facet={facet}
                              tree={tree}
                            />
                          );
                        })}

                        <DigestContributorList
                          contributors={entry.contributors}
                        />

                        <DigestRationaleList rationales={entry.rationales} />
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </>
        )}
      </div>

      {docId && digest && (
        <div className="review-drawer-footer">
          <p className="review-drawer-footer-note">
            {itemCount > 0
              ? "Moves only your own review frontier to this snapshot. Peers are not notified."
              : "Your review frontier is up to date."}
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
