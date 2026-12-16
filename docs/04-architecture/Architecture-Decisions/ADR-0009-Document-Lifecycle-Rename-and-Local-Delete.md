---
title: "ADR-0009: Document Lifecycle — Attributed Rename and Local-Only Delete"
status: Proposed
created: 2026-12-17
updated: 2026-12-17
tags:
  - weft
  - stage-6
  - stage-6d
  - architecture
  - adr
  - document-lifecycle
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[Functional-Requirements]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Acceptance-Criteria]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Persistence-and-Transport]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Known-Limitations]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
---

# ADR-0009: Document Lifecycle — Attributed Rename and Local-Only Delete

## Status

`Proposed` — User decisions of `2026-12-17` for Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]]); realizes `FR-033` and `FR-034` ([[Functional-Requirements]]) and replaces the "deferred past Stage 7" note in [[Known-Limitations]] §15.

---

## Context & Problem

Through Stage 6c the desktop shell could create, open, import, export and share documents but could not rename or delete one. Two facts made this more than a UI change:

1. The document title is shared CRDT state (`root.title`, `TITLE_KEY` in `crates/weft-core/src/document.rs`) written only by `create_document`. Every peer that holds the document holds the same title.
2. A document on disk is more than its Automerge bytes: `docs/<doc_id>/` also holds the private `last_seen.json` frontier and one `sync_states/<peer_key_hex>.bin` per peer ([[ADR-0005-Local-Persistence-and-Crash-Recovery]]). The `LocalStore` trait had no delete.

The questions were: is a rename a local label or a shared edit, and does it reach review digests? What does delete remove, and what happens to LAN sharing, stored sync state and peers that still hold copies? What happens if the user later syncs the deleted document again? How does a crash partway through a delete leave the store?

---

## Decision Drivers

- **One shared truth (`NFR-001`):** every replica must show the same title after sync.
- **Honest attribution (`NFR-007`, `FR-028`):** a title change by a peer is a change like any other and must be attributable, with `"Unknown actor (<short-id>)"` and missing-rationale fallbacks intact.
- **Review parity (`FR-025`, `FR-030`, `FR-031`):** the reviewer's own edits stay out of the digest, "Mark reviewed" clears what was reviewed, and `SilentMerge` hides the review layer.
- **Local-first ownership:** a user can remove a document from their own computer without any action on, or protocol message to, peers.
- **Crash safety (`NFR-004`, `ADR-0005`):** no interruption may leave a partly deleted, half-loadable document.
- **Privacy (`NFR-010`):** titles never appear in errors or logs.

---

## Alternatives Considered

### Rename

- **Option R1: UI-only label stored outside the CRDT.** Simple, but peers would disagree about a document's name, catalogs (`SharedDocSummary.title`) would show the creator's title, and `.weft` exports would carry a stale name. Rejected.
- **Option R2: Synced, attributed `root.title` write with a document-level digest entry (Chosen).** `WeftService::rename_document` writes `root.title` through the normal commit path under the local `ActorId`, so it syncs, is attributed through `root.actors`, and resolves concurrent renames by Automerge last-writer-wins exactly like section titles (`FR-021`).

### Delete

- **Option D1: Shared tombstone (`root.deleted = true`) synced to peers.** Would delete the document for everyone and needs new protocol semantics, a peer-side UI for "deleted by X", and a way to undo. Rejected by the user: peers keep their copies.
- **Option D2: Local-only removal with a persisted deletion list.** Remembers deleted ids so a later sync can warn or refuse. Adds a persisted file and a `LocalStore` method for a case the user controls anyway. Rejected (`2026-12-17`).
- **Option D3: Local-only removal, no deletion memory (Chosen).** Unshare, resolve pending edits, then remove every file of the document. A later explicit sync re-downloads it as a fresh join.

---

## Decision

### 1. Rename (`FR-033`, `UC-037`, `UC-038`)

- `WeftDocument::set_title(&mut self, title: &str)` trims the title, rejects a blank one with `WeftError::InvalidOperation("document title cannot be blank")`, and writes `root.title` only when the trimmed value differs.
- `WeftService::rename_document(doc_id, title)` validates the title before touching the document, requires the local profile (`MissingLocalProfile`), flushes pending debounced edits so the rename is its own change, writes the title, upserts the local actor in `root.actors`, commits and persists `doc.automerge` atomically. Renaming to the current title commits nothing.
- **Concurrency:** concurrent renames are concurrent writes to one map key; every replica converges to the same Automerge LWW winner (`NFR-001`).

### 2. Document-level digest entry (`FR-033`, `UC-038`, `AC-046`)

- `DiffDigest` gains `document_rename: Option<DocumentRenameEntry>` with `old_title`, `new_title`, `contributors`, `is_conflict` and `rationales`. Section entries (`DiffEntry`) are unchanged.
- **Detection:** the causal delta `Ancestors(target) \ Ancestors(last_seen)` is inspected for operations on `ROOT` with key `title`. The entry appears when the title at `last_seen_heads` differs from the title at `target_heads`, or when the delta touched the title while `root.title` holds concurrent values at `target_heads`, or when the title was renamed and renamed back inside the window (shown as `old → intermediate`, flagged).
- **Conflict flag:** `is_conflict` is true when more than one author renamed the document in the window, when concurrent title values exist at `target_heads`, or on rename-and-revert churn ([[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] §3 rules applied to the document title).
- **Own edits (`FR-025`):** when every author of the title writes in the window is a local actor, no entry is produced.
- **Rationale:** a rationale checkpoint by the same author whose range covers the title change attaches to the entry; otherwise `"No rationale note provided"`.
- **Review state:** `ReviewState::Unreviewed { unreviewed_change_count }` counts the document entry alongside section entries. "Mark reviewed" advances `last_seen_heads` (`FR-030`), which removes the entry from the next digest. `SilentMerge` unmounts the review panel, so the entry is never shown there.

### 3. Local-only delete (`FR-034`, `UC-039`, `AC-047`)

`WeftService::delete_document(doc_id)` runs, under the service lock:

1. Returns `DocumentNotFound` if the document is not stored locally.
2. **Unshares** it (`session_shared` entry removed), so inbound `SyncStart` requests are refused with `"document not shared"` from this point on.
3. **Resolves pending auto-commit:** if the open document has uncommitted operations, they are committed and `doc.automerge` is saved, so a failed delete loses no edits.
4. Calls `LocalStore::delete_document(doc_id)`.
5. Only after the store delete succeeds, drops the in-memory document, its checkpoint baseline and its `synced` marker. An in-flight sync session for the document then fails with `DocumentNotFound` on its next step and writes nothing (`finish_sync_session` returns early when the document is gone).

The desktop command cancels the document's debounce timer before the call and clears the active-document slot when the deleted document was open.

### 4. Store-level crash ordering (`LocalStore::delete_document`)

`FsLocalStore::delete_document` makes deletion all-or-nothing from a reader's view, following the atomic-rename principle of [[ADR-0005-Local-Persistence-and-Crash-Recovery]] §2:

1. Under the store write lock, atomically rename `docs/<doc_id>/` to `docs/<doc_id>.deleting.<pid>.<counter>/` (bounded Windows retry on transient `PermissionDenied`, as for file renames). **This rename is the commit point.** A directory whose name is not a bare UUID is never listed by `list_document_ids`, and `load_doc_bytes(doc_id)` finds nothing. On Unix the `docs/` directory is synced after the rename.
2. Remove the renamed directory (`doc.automerge`, `last_seen.json` for every local user, every `sync_states/*.bin`). This step is best-effort.
3. `FsLocalStore::new` and `list_document_ids` sweep any `docs/*.deleting.*` directory left by a crash between steps 1 and 2.

| Interruption point | State after restart |
|---|---|
| Before step 1 (rename failed or crash) | Document fully present and loadable; pending edits already flushed (service step 3). |
| After step 1, before or during step 2 | Document absent; leftover `*.deleting.*` directory swept on next start. |
| After step 2 | Document absent; nothing to sweep. |

`InMemoryStore::delete_document` removes the document's bytes, every `last_seen` entry and every `sync_state` entry for the id. Deleting an absent id at store level succeeds (idempotent).

### 5. Re-sync after delete

LAN sync only runs when the user fetches a peer's catalog and chooses Sync on one document ([[Synchronization-Design]]). If the user chooses Sync on a document they deleted, `open_outbound_sync_session` finds no local bytes and no `last_seen`, stages `WeftDocument::empty_for_sync`, and the session completes as an initial pull: full history returns and `last_seen_heads` is initialized to the pulled heads (`FR-024`, state `Synced`). Changes made by peers before the re-download are therefore not shown as unreviewed. No deletion list is kept, the `/weft/v1` protocol is unchanged and `weft-sync` is untouched.

---

## Consequences

- **Positive:**
  - Every replica agrees on a document's name; peers see who renamed it and why (when a rationale note exists).
  - Delete needs no protocol change and cannot destroy anyone else's copy.
  - No crash leaves a half-loadable document or orphaned sync state that could confuse a later re-download.
- **Negative / Costs:**
  - A deleted document cannot be restored from this computer; the confirmation dialog offers "Export .weft first…", and a peer that still shares it can be synced again.
  - A re-download after delete starts a fresh review frontier, so earlier peer changes are not listed as unreviewed.
  - The diff-accuracy corpus scores document renames against a document target, which extends the `(NodeId, FacetLabel)` scheme ([[Diff-Accuracy-Evaluation]]).
- **Risks & Mitigations:**
  - *Accidental deletion* (`RISK-13`): explicit confirmation naming the document, local-only wording, export option, and keyboard focus that never lands on the destructive button by default.

---

## Verification Plan

- `crates/weft-core/tests/document_lifecycle_tests.rs`: rename attribution, blank and no-op titles, concurrent rename convergence, list and summaries after rename and delete, every file removed, shared-document delete (inbound refused, outbound re-join), crash ordering (`TEST-049`, `TEST-050`, `TEST-052`).
- `crates/weft-core/tests/semantic_diff_tests.rs` and `weft-eval` corpus Category G (`TEST-051`).
- `apps/desktop` IPC smoke and Vitest suites for menus, keys, inline rename, the dialog and deleting the open document (`TEST-053`).
