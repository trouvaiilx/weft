import { useCallback, useEffect, useRef, useState } from "react";
import type { DocumentId, DocumentSummary } from "../types/ipc";

/**
 * When each document was last opened on this device, for the home page. Only ids
 * and times are kept, in localStorage: never a title or any text, and nothing
 * is synced.
 */

export const RECENT_DOCUMENTS_STORAGE_KEY = "weft.recentDocuments";
const LIMIT = 20;

export interface RecentVisit {
  docId: DocumentId;
  atMs: number;
}

function readVisits(): RecentVisit[] {
  try {
    const value: unknown = JSON.parse(
      window.localStorage.getItem(RECENT_DOCUMENTS_STORAGE_KEY) ?? "[]"
    );
    if (!Array.isArray(value)) return [];
    return value
      .filter(
        (visit): visit is RecentVisit =>
          typeof visit?.docId === "string" && Number.isFinite(visit?.atMs)
      )
      .map(({ docId, atMs }) => ({ docId, atMs }))
      .slice(0, LIMIT);
  } catch {
    return [];
  }
}

function writeVisits(visits: RecentVisit[]) {
  try {
    if (visits.length === 0) window.localStorage.removeItem(RECENT_DOCUMENTS_STORAGE_KEY);
    else window.localStorage.setItem(RECENT_DOCUMENTS_STORAGE_KEY, JSON.stringify(visits));
  } catch {
    // Storage unavailable: the list still holds for this session.
  }
}

/** The visits, newest first; `openDocId` counts when it is opened and again when it is left. */
export function useRecentDocuments(openDocId: DocumentId | null) {
  const [visits, setVisits] = useState<RecentVisit[]>(readVisits);
  /** Deleted while open: leaving it is not a visit. */
  const forgotten = useRef(new Set<DocumentId>());

  useEffect(() => writeVisits(visits), [visits]);

  useEffect(() => {
    if (!openDocId) return;
    const visit = () =>
      setVisits((prev) =>
        [
          { docId: openDocId, atMs: Date.now() },
          ...prev.filter(({ docId }) => docId !== openDocId),
        ].slice(0, LIMIT)
      );
    forgotten.current.delete(openDocId);
    visit();
    return () => {
      if (!forgotten.current.has(openDocId)) visit();
    };
  }, [openDocId]);

  const forget = useCallback((docId: DocumentId) => {
    forgotten.current.add(docId);
    setVisits((prev) => prev.filter((visit) => visit.docId !== docId));
  }, []);

  return { visits, forget };
}

export interface RecentDocument {
  doc: DocumentSummary;
  /** `null` for one not opened here since this list began. */
  atMs: number | null;
}

/** The documents to offer: lately opened first, then others up to `limit`. */
export function recentDocuments(
  documents: readonly DocumentSummary[],
  visits: readonly RecentVisit[],
  limit: number
): RecentDocument[] {
  const byId = new Map(documents.map((doc) => [doc.doc_id, doc]));
  const recent: RecentDocument[] = [];
  for (const { docId, atMs } of visits) {
    const doc = byId.get(docId);
    if (!doc) continue;
    byId.delete(docId);
    recent.push({ doc, atMs });
  }
  return [...recent, ...[...byId.values()].map((doc) => ({ doc, atMs: null }))].slice(0, limit);
}

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** "Just now", "12 min ago", "3 hr ago", "Yesterday", "Monday", then a date. */
export function timeAgo(atMs: number, nowMs: number): string {
  const elapsed = Math.max(0, nowMs - atMs);
  if (elapsed < MINUTE) return "Just now";
  if (elapsed < 60 * MINUTE) return `${Math.floor(elapsed / MINUTE)} min ago`;

  const at = new Date(atMs);
  const midnight = new Date(nowMs);
  midnight.setHours(0, 0, 0, 0);
  if (atMs >= midnight.getTime()) return `${Math.floor(elapsed / (60 * MINUTE))} hr ago`;
  // Rounded, as a day is an hour longer or shorter when the clocks change.
  const atMidnight = new Date(atMs).setHours(0, 0, 0, 0);
  const days = Math.round((midnight.getTime() - atMidnight) / DAY);
  if (days === 1) return "Yesterday";
  if (days < 7) return at.toLocaleDateString(undefined, { weekday: "long" });
  const sameYear = at.getFullYear() === midnight.getFullYear();
  return at.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}
