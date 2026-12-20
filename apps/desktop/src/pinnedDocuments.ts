import { useCallback, useEffect, useState } from "react";
import type { DocumentId, DocumentSummary } from "./types/ipc";

/**
 * Pinned documents: a per-device preference, kept in localStorage and never
 * synced. Pinned documents sit in their own group at the top of the sidebar,
 * in the same order as the full list.
 */

export const PINNED_DOCUMENTS_STORAGE_KEY = "weft.pinnedDocuments";

function readPinned(): DocumentId[] {
  try {
    const raw = window.localStorage.getItem(PINNED_DOCUMENTS_STORAGE_KEY);
    if (!raw) return [];
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) return [];
    return [...new Set(value.filter((id): id is string => typeof id === "string"))];
  } catch {
    return [];
  }
}

function writePinned(ids: DocumentId[]) {
  try {
    if (ids.length === 0) window.localStorage.removeItem(PINNED_DOCUMENTS_STORAGE_KEY);
    else window.localStorage.setItem(PINNED_DOCUMENTS_STORAGE_KEY, JSON.stringify(ids));
  } catch {
    // Storage unavailable: pins still hold for this session.
  }
}

export function usePinnedDocuments() {
  const [pinned, setPinned] = useState<DocumentId[]>(readPinned);

  useEffect(() => {
    writePinned(pinned);
  }, [pinned]);

  const togglePin = useCallback((docId: DocumentId) => {
    setPinned((prev) =>
      prev.includes(docId) ? prev.filter((id) => id !== docId) : [...prev, docId]
    );
  }, []);

  const unpin = useCallback((docId: DocumentId) => {
    setPinned((prev) => (prev.includes(docId) ? prev.filter((id) => id !== docId) : prev));
  }, []);

  return { pinned, togglePin, unpin };
}

/** Splits the list into pinned and other documents, each in the list's own order. */
export function splitPinnedDocuments(
  documents: DocumentSummary[],
  pinned: readonly DocumentId[]
): { pinnedDocs: DocumentSummary[]; otherDocs: DocumentSummary[] } {
  const pinnedSet = new Set(pinned);
  const pinnedDocs: DocumentSummary[] = [];
  const otherDocs: DocumentSummary[] = [];
  for (const doc of documents) {
    (pinnedSet.has(doc.doc_id) ? pinnedDocs : otherDocs).push(doc);
  }
  return { pinnedDocs, otherDocs };
}
