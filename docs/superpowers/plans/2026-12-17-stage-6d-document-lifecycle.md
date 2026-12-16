# Weft Stage 6d (Document Rename & Local Delete) Implementation Plan

> **For agentic workers:** Implement task by task on `stage-6d-document-lifecycle`. Steps use checkbox (`- [ ]`) syntax for tracking. Every commit updates the docs its change affects, in that same commit.

**Goal:** Let a user rename and delete whole documents. A rename is a real, synced, attributed edit of the shared title (`root.title`) that other members see in their review digest; a delete removes the document from this computer only, after a confirmation, and peers keep their copies.

**Architecture:** `weft-core` gains `WeftDocument::set_title`, `WeftService::rename_document`, `WeftService::delete_document` and `LocalStore::delete_document` (implemented by `FsLocalStore`, `InMemoryStore` and test stores). The semantic diff gains an optional document-level entry (`DiffDigest::document_rename`). `apps/desktop/src-tauri` exposes two new commands (`rename_document`, `delete_document`); the React shell adds `Rename…` / `Delete…` to the document row menus, `F2` and `Delete` keys, inline rename and a confirmation dialog. `weft-sync` and the `/weft/v1` protocol do not change. Decisions are recorded in [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]].

**Tech Stack:** unchanged from Stage 6c (`Cargo.lock` and `apps/desktop/pnpm-lock.yaml` stay byte-identical; no new crates or npm packages).

**Spec & Direction Authority:** user decisions of `2026-12-17` (recorded in [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]), [[Functional-Requirements]] (`FR-033`, `FR-034`), [[Use-Case-Catalogue]] (`UC-037`..`UC-039`), [[Acceptance-Criteria]] (`AC-045`..`AC-047`), `DESIGN.md`, `.impeccable/design.json`.

---

## Decisions (user, `2026-12-17`)

1. Stage 6c lands on `main` through PR #4 (merged by the user); Stage 6d is cut from the updated `main`.
2. **Rename is a synced edit:** the title lives at `root.title`; the write is attributed to the local author through the normal commit path; concurrent renames resolve last-writer-wins like section titles.
3. **Rename appears in review digests:** a document-level entry, shown only in `Review`, hidden in `SilentMerge`, never for the reviewer's own renames (`FR-025`), cleared by "Mark reviewed" (`FR-030`), with new diff-accuracy corpus scenarios.
4. **Delete is local only:** Delete first stops sharing the document over LAN, resolves any pending auto-commit, then removes it from this computer after a confirmation dialog. Peers keep their copies. The sync protocol does not change and `weft-sync` stays untouched.
5. **No deletion memory:** choosing Sync on a deleted document again from a peer's catalog downloads it as a fresh join (initial pull, `Synced`).
6. **Deleting the open document** opens the next document in the list (below, else above), or the empty state when none remain.
7. Stage 7 starts only after the user says everything is polished.

## Global Constraints

- `cargo tree -p weft-core --locked` stays free of `tauri`, `tokio`, `tungstenite`, `mdns-sd` (`NFR-008`).
- Errors and logs never include document titles (`NFR-010`, `IpcError` redaction).
- No new npm or Cargo dependencies; lockfiles unchanged; no downloads.
- [[Evaluation-Results]] stays `Pending Stage 7 Execution`; `spikes/` untouched.
- Commit per task; no `Co-Authored-By` trailer; do not push until the user says so; never merge.

---

### Task 1: Plan, requirements, ADR-0009 and planning docs

**Files:** this plan, `docs/02-requirements/*`, `docs/04-architecture/Architecture-Decisions/ADR-0009-Document-Lifecycle-Rename-and-Local-Delete.md`, `docs/04-architecture/Architecture-Overview.md`, `docs/03-planning/{Work-Breakdown-Structure,Milestones-and-Roadmap,Risk-Register}.md`, `docs/05-quality-and-evaluation/Test-Strategy.md`, `docs/00-project/{Documentation-Conventions,Change-Log}.md`, `docs/00-Home.md`, `docs/06-implementation/{Development-Log,Known-Limitations}.md`.

- [ ] Add `FR-033` (rename) and `FR-034` (local delete), `UC-037`..`UC-039`, `AC-045`..`AC-047`, and update counts in [[Requirements-Overview]], [[Requirements-Traceability-Matrix]] and [[Use-Case-Diagram]].
- [ ] Author [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]].
- [ ] Add `WBS-5.6`, milestone `M7a.1`, `RISK-13`, and planned `TEST-049`..`TEST-053`.
- [ ] Open the Stage 6d section in [[Development-Log]] and mark [[Known-Limitations]] §15 as in progress.

### Task 2: `weft-core` rename and local delete

**Files:** `crates/weft-core/src/{document,service,traits,fs_store,memory_store}.rs`, `crates/weft-core/tests/{document_lifecycle_tests,service_and_sync_tests}.rs`, architecture notes ([[Data-Model]], [[Component-Design]], [[Persistence-and-Transport]], [[Synchronization-Design]]).

- [ ] Failing tests first (`document_lifecycle_tests.rs`): rename attribution, blank title, no-op rename, concurrent rename convergence, list/summary after rename and delete, delete removes every file, deleting a shared document (inbound refused, outbound re-join), crash ordering (leftover `*.deleting.*` directory never listed and swept on restart; failed store delete keeps the document and its flushed edits).
- [ ] `WeftDocument::set_title`; `WeftService::rename_document` (trim, reject blank, flush pending edits, attributed commit, atomic save).
- [ ] `LocalStore::delete_document`; `FsLocalStore` renames `docs/<id>` to `docs/<id>.deleting.<pid>.<n>` (the commit point), then removes it; startup and `list_document_ids` sweep leftovers; `InMemoryStore` removes every map entry.
- [ ] `WeftService::delete_document` (unshare, flush pending auto-commit, store delete, then drop in-memory state).

### Task 3: Document-level digest entry and corpus

**Files:** `crates/weft-core/src/{types,diff,service}.rs`, `crates/weft-core/tests/semantic_diff_tests.rs`, `crates/weft-eval/src/diff_accuracy.rs`, `crates/weft-eval/tests/{diff_accuracy_eval,convergence_proptest}.rs`, [[Review-and-Semantic-Diff-Design]], [[Diff-Accuracy-Evaluation]], [[Correctness-Evaluation]].

- [ ] `DocumentRenameEntry` and `DiffDigest::document_rename`; detection of `root.title` writes in the causal delta, LWW conflict flag, `FR-025` exclusion, rationale matching; `ReviewState::Unreviewed` counts it.
- [ ] Corpus Category G (`SC-G01`..`SC-G04`) scored against a document target; proptest `RenameDocument` action.

### Task 4: Desktop IPC, client and preview mock

**Files:** `apps/desktop/src-tauri/src/{commands,lib,state}.rs`, `apps/desktop/src-tauri/tests/ipc_smoke_tests.rs`, `apps/desktop/src/{api/weftClient.ts,api/previewMock.ts,types/ipc.ts}`, [[Component-Design]] §5.

- [ ] `rename_document` and `delete_document` commands (cancel the debounce timer first; delete clears the active document), registered in `lib.rs`; `weftClient` wrappers; `previewMock` support including document-level digest entries.

### Task 5: Sidebar menus, inline rename, delete dialog and review card

**Files:** `apps/desktop/src/{App.tsx,components/WorkspaceSidebar.tsx,components/DeleteDocumentDialog.tsx,components/ReviewDigestPanel.tsx,styles/app.css}`, `apps/desktop/src/__tests__/{workspace,review_and_sync}.test.tsx`, `DESIGN.md`, `.impeccable/design.json`.

- [ ] `Rename…` / `Delete…` in the row right-click and `⋯` menus; `F2` renames the focused row; `Delete` opens the confirmation.
- [ ] Inline rename in the row (Enter saves, Escape cancels, blank refused with a message).
- [ ] Confirmation dialog naming the document, stating local-only removal, peers keep copies, cannot be undone, with "Export .weft first…".
- [ ] Deleting the open document opens the next one or the empty state; renamed titles update everywhere.
- [ ] Document-level rename card in the Review panel.

### Task 6: Gates, browser verification and new baseline

- [ ] All Rust, frontend, boundary, bench smoke, Impeccable and 21st `check` gates; browser preview verification with screenshots.
- [ ] Record the final code commit as the new frozen Stage 6 code baseline in [[Development-Log]], [[00-Home]] and [[Change-Log]], replacing `af009ac`.
