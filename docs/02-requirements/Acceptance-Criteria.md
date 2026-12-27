---
title: Acceptance Criteria
status: Proposed
created: 2026-12-09
updated: 2026-12-27
tags:
  - weft
  - stage-2
  - acceptance-criteria
  - verification
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Acceptance Criteria

> **Status:** `Proposed` (Defines concrete `Given / When / Then` observable criteria `AC-001`..`AC-075` covering every requirement in [[Functional-Requirements]] and [[Non-Functional-Requirements]]; specific test cases and evaluation runs bind to these IDs in Stages 5–7.)

`AC-001`..`AC-032` verify `FR-001`..`FR-032` respectively; `AC-033`..`AC-044` verify `NFR-001`..`NFR-012` respectively. Stage 6d added `AC-045` and `AC-046` (verifying `FR-033`) and `AC-047` (verifying `FR-034`). Stage 6e amended `AC-006` and added `AC-048`..`AC-050` (verifying `FR-035`) and `AC-051` (verifying `FR-036`). Stage 6f added `AC-052`..`AC-061` (verifying `FR-037`..`FR-046` respectively) and `AC-062`..`AC-064` (verifying `NFR-013`..`NFR-015` respectively). The interface overhaul of `2026-12-22` added `AC-065` (verifying `FR-047`), and the user's review of it `AC-066`..`AC-070` (verifying `FR-048`..`FR-052` respectively) and amendments of `AC-029`, `AC-047`, `AC-051` and `AC-065`. `AC-071` and `AC-072` (verifying `FR-053` and `FR-054`) were added on `2026-12-23`. `AC-073`..`AC-075` (verifying `FR-055`..`FR-057` respectively) were added on `2026-12-25`.

---

## Part A: Functional Acceptance Criteria (`AC-001`..`AC-032`)

### AC-001: Create Local Hierarchical Document

- **Verifies:** `FR-001` (`UC-001`)
- **Given:** The local user (`ACT-1`) opens the Weft workspace with an initialized local directory (`ACT-3`).
- **When:** The user creates a new document named `"Architecture Notes"`.
- **Then:** The system assigns a unique local document identifier, initializes an Automerge document with an empty virtual root node list, and displays the empty document ready for node creation.
- **Verification Mode:** Automated `weft-core` unit/integration test + desktop UI smoke test.

### AC-002: Open Existing Local Document

- **Verifies:** `FR-002` (`UC-002`, `UC-011`)
- **Given:** A document with persisted Automerge state and external `last_seen_heads` exists in local storage (`ACT-3`).
- **When:** The user (`ACT-1`) selects that document from the workspace list or reopens the application.
- **Then:** The system loads the Automerge document without network access, materializes the current live node tree, restores the document's `last_seen_heads`, and displays any unreviewed status indicator accurately.
- **Verification Mode:** Automated `weft-core` persistence reload test + desktop integration test.

### AC-003: View and Navigate Hierarchical Document Tree

- **Verifies:** `FR-003` (`UC-003`)
- **Given:** An open document containing multi-level live nodes alongside at least one tombstoned node.
- **When:** The user (`ACT-1`) expands/collapses parent nodes and selects a nested node.
- **Then:** The tree renders only live nodes in deterministic sibling order, omits tombstoned subtrees, and displays the selected node's `title`, plain-text `body`, and ancestor path.
- **Verification Mode:** Automated tree-projection test in `weft-core` + desktop UI interaction check.

### AC-004: Multi-Document Workspace Isolation by `DocumentId`

- **Verifies:** `FR-004` (`UC-001`, `UC-002`, `UC-019`)
- **Given:** Two distinct documents `DocA` and `DocB` stored in the same local workspace.
- **When:** The user (`ACT-1`) adds nodes to `DocA`, synchronizes `DocA` with a peer (`ACT-2`), and advances `DocA`'s `last_seen_heads`.
- **Then:** `DocB`'s Automerge heads, node map, peer `sync::State`, and `last_seen_heads` remain completely unchanged.
- **Verification Mode:** Automated multi-document isolation test in `weft-core` / `weft-sync`.

### AC-005: Add Node at Root or Beneath Parent

- **Verifies:** `FR-005` (`UC-004`)
- **Given:** An open document with at least one existing live node `ParentA`.
- **When:** The user (`ACT-1`) adds a root node `R1` and a child node `C1` under `ParentA`.
- **Then:** Both `R1` (`parent_id = None`) and `C1` (`parent_id = Some(ParentA.id)`) receive distinct immutable UUID `NodeId` values, initialized Automerge `Text` `body` containers, `deleted = false`, and valid sibling positions, appearing immediately in the live tree.
- **Verification Mode:** Automated `weft-core` mutation test.

### AC-006: Edit Node Body Text via Automerge `Text`

- **Verifies:** `FR-006` (`UC-005`)
- **Given:** An open document containing live node `N1` with a plain `body` of several lines.
- **When:** The user (`ACT-1`) inserts, modifies, and deletes characters in `N1`'s `body` in the body editor, pastes multi-line text, and a peer's edit to `N1` arrives after `ACT-1`'s pending edit is saved.
- **Then:** Every character edit updates `N1`'s Automerge `Text` object while preserving `N1.id`, `N1.title`, and `N1`'s parent/sibling placement; each line of the body is one editor paragraph and the stored text keeps `\n` between lines; the peer's edit appears without moving `ACT-1`'s caret or clearing their undo history.
- **Verification Mode:** Automated `weft-core` `Text` mutation test + `apps/desktop` Vitest (`TEST-006`, `TEST-054`).
- **Amendment (`2026-12-21`, Stage 6e):** Given/When/Then extended for the TipTap body editor ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]); the original criterion (character edits on a plain-text body preserving id, title and placement) still holds.

### AC-007: Rename Node Title

- **Verifies:** `FR-007` (`UC-006`)
- **Given:** A live node `N1` with title `"Draft"`, non-empty `body`, and two child nodes.
- **When:** The user (`ACT-1`) renames `N1` to `"Specification"`.
- **Then:** `N1.title` becomes `"Specification"` while `N1.id`, `N1.body`, `N1.parent_id`, and child nodes remain unchanged.
- **Verification Mode:** Automated `weft-core` unit test.

### AC-008: Delete Node and Subtree via Tombstone

- **Verifies:** `FR-008` (`UC-007`)
- **Given:** A live parent node `P` with child `C` and grandchild `G`.
- **When:** The user (`ACT-1`) deletes `P`.
- **Then:** `P.deleted` is set to `true`, `P`, `C`, and `G` disappear from the live projected tree, and `P`'s `NodeId`, `title`, `body`, and prior parent reference remain preserved in Automerge storage for review inspection and concurrent conflict handling.
- **Verification Mode:** Automated `weft-core` tombstone projection test.

### AC-009: Move Node to Different Parent

- **Verifies:** `FR-009` (`UC-008`)
- **Given:** Live nodes `A` (with child `A1`) and `B` in the same document.
- **When:** The user (`ACT-1`) moves `A` under `B`, and separately attempts to move `A` under its own child `A1`.
- **Then:** The valid move reparents `A` (and attached child `A1`) under `B` while preserving `A.id`, `A.title`, and `A.body`, whereas the self-descendant move (`A` under `A1`) is rejected with zero state mutation.
- **Verification Mode:** Automated `weft-core` structural move and cycle-prevention test.

### AC-010: Reorder Sibling Nodes via Fractional `order_key`

- **Verifies:** `FR-010` (`UC-009`)
- **Given:** Three live siblings `[S1, S2, S3]` under the same parent.
- **When:** The user (`ACT-1`) moves `S3` between `S1` and `S2`.
- **Then:** Only `S3.order_key` updates to sort lexicographically between `S1.order_key` and `S2.order_key` (`S1 < S3 < S2`), leaving `S1` and `S2` unchanged in the CRDT map.
- **Verification Mode:** Automated `weft-core` fractional-ordering test.

### AC-011: Continuous Debounced Auto-Commit

- **Verifies:** `FR-011` (`UC-010`, `UC-024`)
- **Given:** An open local document with auto-commit active.
- **When:** The user (`ACT-1`) performs structural and plain-text edits and pauses beyond the debounce window without invoking any manual save button.
- **Then:** The local Automerge document automatically commits the pending changes, advancing local `current_heads` and recording the local installation's identity metadata on those commits.
- **Verification Mode:** Automated `weft-core` / desktop timer-debounce integration test.

### AC-012: Local Persistence Outside Network Dependency

- **Verifies:** `FR-012` (`UC-010`, `UC-011`)
- **Given:** A workstation with all network interfaces offline or disabled.
- **When:** The user (`ACT-1`) commits edits, updates actor profile, and advances `last_seen_heads`.
- **Then:** `ACT-3` writes Automerge document bytes, any existing peer `sync::State`, local actor metadata, and `last_seen_heads` to local storage with zero network sockets opened, and exporting/inspecting the raw Automerge document confirms `last_seen_heads` is absent from shared CRDT state.
- **Verification Mode:** Automated offline persistence and raw Automerge schema inspection test.

### AC-013: Non-Blocking Offline Peer Detection

- **Verifies:** `FR-013` (`UC-012`, `UC-013`)
- **Given:** A user (`ACT-1`) editing an open document while the target peer endpoint is closed or LAN connectivity is down.
- **When:** The user initiates a peer connection or sync request (`ACT-4`).
- **Then:** The system surfaces an explicit unreachable-peer status diagnostic within connection handling while the editor and local review panel remain responsive and unsaved edits remain intact.
- **Verification Mode:** Automated `weft-sync` timeout/refused-connection test + UI responsiveness check.

### AC-014: Safe Restart Reload and Storage-Error Recovery

- **Verifies:** `FR-014` (`UC-011`, `UC-015`)
- **Given:** A valid persisted document state on disk (`ACT-3`) followed by a simulated storage fault (read-only permission, disk-write failure, or truncated temp file) during a subsequent write.
- **When:** The system attempts to persist the update and the application restarts.
- **Then:** The failed write aborts atomically without corrupting the last valid persisted snapshot, surfaces an explicit storage error diagnostic, and reloads the last valid document, `sync::State`, and `last_seen_heads` cleanly on restart.
- **Verification Mode:** Automated fault-injection persistence test in `weft-core`.

### AC-015: Local `display_name` and `ActorId` Identity Configuration

- **Verifies:** `FR-015` (`UC-016`, `UC-028`)
- **Given:** A fresh local Weft installation (`ACT-1`).
- **When:** The user sets `display_name` to `"Alice"` and creates or edits a document.
- **Then:** The installation pairs `"Alice"` with a stable Automerge `ActorId`, records `"Alice"` in the document's `actors` directory, and tags subsequent local commits with that `ActorId`, or, in a document that arrived by import, join or sync, with the stable `ActorId` of that copy (amended `2026-12-22`), without external account registration.
- **Verification Mode:** Automated `weft-core` identity-binding test.

### AC-016: Direct LAN Peer Connection via Manual `IP:port`

- **Verifies:** `FR-016` (`UC-018`)
- **Given:** Two Weft instances (`ACT-1`, `ACT-2`) running on reachable LAN hosts or loopback ports with mDNS disabled.
- **When:** Instance A reads Instance B's displayed listening `IP:port` and connects manually using that address (`ACT-4`).
- **Then:** Both instances establish an active peer-to-peer session channel ready for catalog exchange and `sync::State` synchronization.
- **Verification Mode:** Automated `weft-sync` loopback/LAN integration test.

### AC-017: Optional mDNS LAN Peer Discovery

- **Verifies:** `FR-017` (`UC-017`)
- **Given:** Two Weft instances (`ACT-1`, `ACT-2`) on the same LAN subnet with optional mDNS discovery enabled, and a separate control run with mDNS disabled.
- **When:** Both instances advertise on the subnet, or when mDNS is toggled off; with the LAN Sync window open on one, the other turns discovery off and on again.
- **Then:** When enabled, each instance lists the discovered peer name and `IP:port` for selection, and the open window drops and lists the other again without a click; when disabled or blocked, manual `IP:port` connection (`AC-016`) and all local features operate normally without error.
- **Verification Mode:** Automated/controlled `weft-sync` mDNS toggle test + `apps/desktop` Vitest (`TEST-017`) + manual subnet smoke test.

### AC-018: Session-Shared Document Catalog Exchange and Initial Pull

- **Verifies:** `FR-018` (`UC-019`)
- **Given:** Peer A holds two workspace documents (`DocShared` marked shared for the session, `DocPrivate` unshared) and Peer B connects over LAN (`ACT-4`) without having `DocShared` locally.
- **When:** Peer B queries Peer A's session catalog and pulls `DocShared`.
- **Then:** Peer A's catalog exposes `DocShared` (`DocumentId` and title) while omitting `DocPrivate`, and Peer B receives the complete Automerge state of `DocShared` locally.
- **Verification Mode:** Automated `weft-sync` catalog-filtering and initial-pull test.

### AC-019: On-Demand Automerge `sync::State` Exchange and Convergence

- **Verifies:** `FR-019` (`UC-013`, `UC-020`)
- **Given:** Peer A and Peer B both hold `Doc1` and each authored distinct offline commits after diverging from a common ancestor.
- **When:** Peer A triggers an on-demand sync session with connected Peer B (`ACT-4`).
- **Then:** Both peers exchange Automerge `sync::State` messages until reaching identical `current_heads`, incorporating each other's changes immediately into their local replicas without staging gates.
- **Verification Mode:** Automated `weft-sync` two-peer divergence and sync test.

### AC-020: Interrupted Sync Transfer Persistence and Incremental Resume

- **Verifies:** `FR-020` (`UC-013`, `UC-014`)
- **Given:** Peer A and Peer B hold a multi-change divergence and begin exchanging Automerge sync messages (`ACT-4`).
- **When:** The transport connection drops mid-exchange after partial message delivery, and the peers reconnect later.
- **Then:** Persisted partial changes and encoded `sync::State` survive on disk across the drop, and reconnection resumes synchronization incrementally until both replicas converge to identical `current_heads` with zero duplicate or lost nodes.
- **Verification Mode:** Automated `weft-sync` mid-stream disconnect and reconnect convergence test.

### AC-021: Deterministic `Text` and Title Convergence

- **Verifies:** `FR-021` (`UC-021`)
- **Given:** Two replicas concurrently insert/delete text at overlapping offsets in `N1.body` and concurrently update `N1.title` offline.
- **When:** Replicas synchronize in `A -> B` order in one run and `B -> A` order in a mirrored run.
- **Then:** Both synchronization orders converge to byte-identical `N1.body` text and identical resolved `N1.title` values across both replicas.
- **Verification Mode:** Automated `weft-core` / `weft-eval` convergence test.

### AC-022: Deterministic Move-Cycle Resolution During Projection

- **Verifies:** `FR-022` (`UC-022`)
- **Given:** Peer A moves live node `X` under live node `Y` while Peer B concurrently moves `Y` under `X` offline.
- **When:** Both replicas synchronize in arbitrary order and execute tree projection.
- **Then:** Both replicas materialize the exact same cycle-free tree structure, neither `X` nor `Y` disappears, and the digest indicates the concurrent cyclic move resolution.
- **Verification Mode:** Automated `weft-core` and `weft-eval` `proptest` cycle-breaking invariant test.

### AC-023: Concurrent Delete and Child Rescue with Conflict Flagging

- **Verifies:** `FR-023` (`UC-023`, `UC-029`)
- **Given:** Peer A tombstones parent `P` (under surviving ancestor `RootA`) while Peer B concurrently adds a new child `C` (or moves an existing live node `M`) under `P`.
- **When:** Both replicas synchronize and project the live tree and semantic diff.
- **Then:** `P` and its non-concurrently-moved children are hidden as deleted, while live `C` / `M` is rescued beneath `RootA` (or document root if no surviving ancestor exists) and the review digest flags the delete-vs-child conflict explicitly.
- **Verification Mode:** Automated `weft-core` delete-vs-child rescue unit test + diff conflict assertion.

### AC-024: Local External `last_seen_heads` Tracking and First-Join Initialization

- **Verifies:** `FR-024` (`UC-019`, `UC-025`, `UC-031`)
- **Given:** Peer A creates a document with 20 historical nodes and shares it with joining Peer B (`ACT-1`, `ACT-2`).
- **When:** Peer B pulls the document for the first time.
- **Then:** Peer B initializes local external `last_seen_heads` to the fetched `current_heads` so the unreviewed catch-up backlog opens empty (0 false unread adds) while prior history remains inspectable on demand, and Peer A's `last_seen_heads` is unaffected.
- **Verification Mode:** Automated `weft-core` first-join checkpoint initialization test.

### AC-025: Exclusion of Solo Self-Authored Edits from Catch-Up Backlog

- **Verifies:** `FR-025` (`UC-025`, `UC-029`)
- **Given:** Local user `ACT-1` edits node `N1` offline (with zero peer commits to `N1`) and also edits `N2` concurrently with Peer B's remote edit to `N2`.
- **When:** The user synchronizes and opens the review digest since `last_seen_heads`.
- **Then:** `N1` does not appear in the unreviewed catch-up backlog, whereas `N2` appears with both local and remote author attributions flagged as a multi-author concurrent change.
- **Verification Mode:** Automated `weft-core` solo-vs-concurrent diff filtering test.

### AC-026: Optional Rationale Note Checkpointing for Local Edit Batches

- **Verifies:** `FR-026` (`UC-024`, `UC-028`)
- **Given:** Local user `ACT-1` completes a batch of local auto-committed edits across two nodes.
- **When:** The user invokes "Checkpoint / Add rationale note" with `"Reorganized architecture sections"` in Run 1, and skips adding a note in Run 2.
- **Then:** In Run 1, synced peers see `"Reorganized architecture sections"` attached to that edit batch in their digest; in Run 2, editing and syncing complete normally without prompting or blocking.
- **Verification Mode:** Automated `weft-core` rationale-checkpoint test + peer digest round-trip test.

### AC-027: Hybrid Semantic Diff Classification and Move-Path Context

- **Verifies:** `FR-027` (`UC-025`, `UC-026`, `UC-027`)
- **Given:** Between `last_seen_heads` and `target_heads`, a peer adds `N_add`, tombstones `N_del`, renames `N_ren`, edits text in `N_edit`, and moves `N_mov` from `Section A / Sub 1` to `Section B`.
- **When:** The system computes the semantic diff between `last_seen_heads` and `target_heads`.
- **Then:** The digest classifies `N_add` as `add`, `N_del` as `delete`, `N_ren` as `rename` (with old and new titles), `N_edit` as `edit` (with plain-text diff excerpt), and `N_mov` as `move` (displaying both `"Section A / Sub 1"` and `"Section B"` paths rather than `delete + add`).
- **Verification Mode:** Automated `weft-core` semantic-diff classification test suite.

### AC-028: Honest Actor Attribution, Missing-Note Indicators, and Compound Conflict Flagging

- **Verifies:** `FR-028` (`UC-028`, `UC-029`)
- **Given:** An unreviewed digest containing: (a) a change from an `ActorId` missing from the `actors` map, (b) two distinct `ActorId`s both named `"Sam"`, (c) a commit with no rationale note, and (d) a node both renamed by Peer A and moved/edited by Peer B.
- **When:** The digest renders these four cases.
- **Then:** Case (a) renders `Unknown actor (<short-id>)`; case (b) distinguishes both `"Sam"` entries with their short `ActorId` suffixes; case (c) explicitly renders `"No rationale note provided"`; and case (d) lists all contributing operations, both authors, and an explicit compound/multi-author conflict flag.
- **Verification Mode:** Automated `weft-core` attribution-edge-case and compound-conflict tests.

### AC-029: Digest-to-Node Navigation and Tombstoned Context Inspection

- **Verifies:** `FR-029` (`UC-030`)
- **Given:** An open review digest listing an `edit` entry for live node `N_live` and a `delete` entry for tombstoned node `N_dead`.
- **When:** The user (`ACT-1`) opens the `N_live` entry, chooses **Go to section** in it, then opens the `N_dead` entry and chooses **Inspect deleted section** (amended `2026-12-22`; before, opening an entry also went to the section).
- **Then:** Opening `N_live` shows its details and leaves the editor where it was; **Go to section** expands ancestors if needed and focuses `N_live` in the tree editor; **Inspect deleted section** displays preserved pre-deletion `title`, `body`, prior parent path, and deletion attribution without failing on missing live tree state.
- **Verification Mode:** Desktop UI / `weft-core` navigation state test.

### AC-030: Snapshot-Locked "Mark Reviewed" Action

- **Verifies:** `FR-030` (`UC-031`, `UC-032`)
- **Given:** User `ACT-1` opens a review digest frozen at `target_heads = H1` while local `last_seen_heads = H0`; before clicking "Mark reviewed", a background/manual sync imports newer remote commits reaching `current_heads = H2`.
- **When:** The user invokes "Mark reviewed" on the open `H1` digest.
- **Then:** Local `last_seen_heads` advances exclusively to `H1` (never `H2`), clearing changes in `[H0..H1]` while immediately showing changes in `[H1..H2]` as unreviewed in the next digest.
- **Verification Mode:** Automated `weft-core` snapshot-locking regression test.

### AC-031: Portable `.weft` Backup Export/Import and Silent-Merge Study Mode Toggle

- **Verifies:** `FR-031` (`UC-033`, `UC-034`, `UC-035`)
- **Given:** A workspace document with multi-node history and a desktop client configured for evaluation.
- **When:** (a) The user (`ACT-1`) exports the document to a `.weft` file and imports it into a clean workspace; and (b) the user toggles Silent-Merge Study Mode on and triggers LAN sync.
- **Then:** (a) The imported document reproduces identical Automerge heads and projected tree state; and (b) Silent-Merge Study Mode hides the review digest panel while preserving identical tree editing and on-demand LAN sync behavior.
- **Verification Mode:** Automated `.weft` archive round-trip test + desktop UI mode-toggle check.

### AC-032: Headless Evaluation and Scenario Runner API in `weft-core` / `weft-eval`

- **Verifies:** `FR-032` (`UC-036`)
- **Given:** The Rust workspace built without Tauri desktop packages (`cargo test -p weft-eval`).
- **When:** `ACT-5` invokes multi-replica scripted scenarios, `proptest` convergence checks, `criterion` scale sweeps, and diff-accuracy scoring.
- **Then:** All scenarios execute headlessly against `weft-core` and output structured convergence assertions, timing/memory/storage measurements, and precision/recall/F1 metrics.
- **Verification Mode:** Automated `cargo test -p weft-eval` and `cargo bench -p weft-eval` execution.

---

## Part B: Non-Functional Acceptance Criteria (`AC-033`..`AC-044`)

### AC-033: Arbitrary-Order CRDT Convergence Verification

- **Verifies:** `NFR-001` (`UC-021`, `UC-022`, `UC-023`, `UC-036`)
- **Given:** A `weft-eval` `proptest` suite configured with randomized multi-peer offline sequences of `add`, `edit`, `rename`, `delete`, and `move` operations.
- **When:** Replicas synchronize in distinct randomized pairwise orders (including duplicate sync rounds).
- **Then:** Every test case concludes with identical `current_heads` and byte-identical serialized projected trees across all participating replicas with zero counterexample failures.
- **Verification Mode:** `proptest` convergence suite in `weft-eval`.

### AC-034: Continuous Tree Structural Invariant Verification

- **Verifies:** `NFR-002` (`UC-003`, `UC-008`, `UC-009`, `UC-022`, `UC-023`, `UC-036`)
- **Given:** Any post-edit or post-sync Automerge snapshot generated across `proptest` shrinkable operation sequences.
- **When:** `weft-core` executes tree projection on that snapshot.
- **Then:** The invariant checker confirms zero cycles, zero dangling `parent_id` pointers among visible nodes, zero un-rescued visible descendants under tombstoned parents, and deterministic sibling sort order.
- **Verification Mode:** `proptest` structural invariant assertions in `weft-eval`.

### AC-035: Zero-Network Offline Execution Verification

- **Verifies:** `NFR-003` (`UC-001`..`UC-012`, `UC-024`..`UC-032`)
- **Given:** An execution environment with no active network transport or unreachable peer sockets.
- **When:** `ACT-1` creates, opens, edits, moves, deletes, restarts, reviews prior synced changes, and advances `last_seen_heads`.
- **Then:** All local operations complete cleanly without network-induced blocking, crashes, or outbound connection attempts.
- **Verification Mode:** Automated offline sandbox integration test suite.

### AC-036: Atomic Crash-Safe Persistence and Interrupted-Sync Convergence

- **Verifies:** `NFR-004` (`UC-011`, `UC-013`, `UC-014`, `UC-015`)
- **Given:** Simulated storage write failures and forced socket terminations during multi-round `sync::State` transfers.
- **When:** Failed writes roll back or abort and interrupted transfers later reconnect.
- **Then:** Prior valid local checkpoints remain intact and readable, and reconnected peers converge without lost updates or corrupted `last_seen_heads`.
- **Verification Mode:** Fault-injection persistence & transport tests in `weft-core` / `weft-sync`.

### AC-037: Graduated Workload Benchmark Matrix Completion

- **Verifies:** `NFR-005` (`UC-036`)
- **Given:** `weft-eval` `criterion` benchmark fixtures spanning `50`, `500`, and `2,000` nodes paired with `100`, `1,000`, and `10,000` accumulated changes.
- **When:** `ACT-5` executes the full 3x3 graduated benchmark suite on the target test machine.
- **Then:** The harness records reproducible sync time, tree-projection/diff time, peak RSS memory, and serialized byte sizes for every cell, validating or qualifying `ASM-01` empirically without invented pass/fail cutoffs.
- **Verification Mode:** `criterion` benchmark execution and Stage 7 empirical report tables.

### AC-038: Ground-Truth Semantic Diff Precision, Recall, and F1 Reporting

- **Verifies:** `NFR-006` (`UC-026`, `UC-027`, `UC-029`, `UC-036`)
- **Given:** Labeled ground-truth test corpora covering single `add`/`delete`/`rename`/`edit`/`move` operations, `move + edit`, `move + rename`, cyclic moves, and delete-vs-child rescues.
- **When:** `ACT-5` runs the `weft-eval` semantic diff oracle against the corpus.
- **Then:** The oracle outputs per-operation and aggregate precision, recall, F1, and conflict-flagging accuracy scores with explicit breakdown of any compound ambiguities.
- **Verification Mode:** Automated `weft-eval` diff-accuracy scoring harness.

### AC-039: Epistemic Attribution & Missing-Rationale Fallback Verification

- **Verifies:** `NFR-007` (`UC-016`, `UC-024`, `UC-028`, `UC-029`)
- **Given:** Synced change histories containing unmapped `ActorId`s, duplicate `display_name`s, and edits committed without rationale notes.
- **When:** `weft-core` generates the attributed change digest and the desktop UI renders it.
- **Then:** Output contains `Unknown actor (<short-id>)`, disambiguated short IDs, and `"No rationale note provided"`, with zero fabricated authors or inferred intent strings.
- **Verification Mode:** Automated unit/UI assertion tests + Stage 7 limitations review.

### AC-040: Zero Tauri Dependency Verification in `weft-core`

- **Verifies:** `NFR-008` (`UC-036`)
- **Given:** The Cargo workspace dependency graph (`crates/weft-core/Cargo.toml` and `Cargo.lock`).
- **When:** `ACT-5` runs `cargo tree -p weft-core` and compiles `weft-core` and `weft-eval` headlessly.
- **Then:** Dependency tree inspection shows zero `tauri`, `wry`, `tao`, or webview packages in `weft-core`, and all core/eval tests pass without desktop runtime targets.
- **Verification Mode:** CI/local `cargo tree` dependency check and headless `cargo test`.

### AC-041: Cross-Platform Build and Heterogeneous LAN Sync Verification

- **Verifies:** `NFR-009` (`UC-018`, `UC-020`)
- **Given:** Test builds of Weft deployed across Windows, macOS, and Linux hosts or virtual machines on a shared LAN.
- **When:** Peers on distinct operating systems connect via `IP:port`, execute `add`/`edit`/`rename`/`delete`/`move`, and synchronize.
- **Then:** Binaries build and launch on all three platforms and converge bidirectionally with identical semantic review digests across OS pairs.
- **Verification Mode:** Cross-platform build checklist and multi-OS LAN synchronization test log.

### AC-042: Zero Outbound Telemetry and Safe Log Redaction Verification

- **Verifies:** `NFR-010` (`UC-012`, `UC-015`, `UC-020`)
- **Given:** Standard application execution with diagnostic logging enabled during editing, offline failures, and LAN sync.
- **When:** Diagnostic logs and outbound socket connections are inspected.
- **Then:** Zero network connections occur to non-user-selected external addresses, other than the daily look at Weft's release page while it is on (`FR-057`), and default diagnostic logs contain IDs, `ChangeHash` prefixes, and operation counts without printing raw node `title` or `body` text.
- **Verification Mode:** Automated log-redaction test + network endpoint audit.

### AC-043: Seeded Deterministic Replay and Locked Dependency Verification

- **Verifies:** `NFR-011` (`UC-036`)
- **Given:** Committed `Cargo.lock`, `pnpm-lock.yaml`, and a fixed RNG seed passed to `weft-eval`.
- **When:** `ACT-5` runs `weft-eval` convergence and diff-accuracy suites across two separate invocations.
- **Then:** Both runs execute identical operation traces, emit identical failure counterexamples (if injected) and metrics, and embed OS, toolchain, and Automerge version metadata in the output artifact.
- **Verification Mode:** Repeat-run determinism check in `weft-eval`.

### AC-044: Ethics-Gated Within-Subjects Usability Study Execution

- **Verifies:** `NFR-012` (`UC-025`, `UC-026`, `UC-028`, `UC-035`)
- **Given:** Written university/supervisor ethics clearance (`OQ-05`), informed participant consent forms, and counterbalanced task scripts comparing Review Mode vs. Silent-Merge Mode across `~8–12` volunteers.
- **When:** Participants perform change-identification tasks after simulated offline peer sync in both modes.
- **Then:** Each participant session records elapsed identification time and structured accuracy scores (`what`, `where`, `who`, and supplied `why`) under both conditions without collecting unauthorized personal data, ready for paired analysis in Stage 7.
- **Verification Mode:** Ethics-gated Stage 5/7 usability study protocol and raw anonymized study log verification.

---

## Stage 6d Document Lifecycle Criteria (`AC-045`..`AC-047`)

### AC-045: Attributed, Synced Document Rename and Last-Writer-Wins Convergence

- **Verifies:** `FR-033` (`UC-037`)
- **Given:** Document `"Draft"` open on Peer A (profile `"Alice"`) with an uncommitted body edit, and a copy of the same document on Peer B.
- **When:** Alice renames it to `"  Plan  "`, then tries `"   "`, then renames it to `"Plan"` again; separately, Peer A and Peer B rename the document concurrently and sync in either order.
- **Then:** The pending body edit is committed first and the title becomes `"Plan"` in a separate change authored by Alice's `ActorId` (present in `root.actors`), `doc.automerge` is persisted, and the document list, title bar and LAN shared catalog show `"Plan"`; the blank title is rejected with `InvalidOperation` and leaves heads unchanged; the repeated `"Plan"` commits nothing; after concurrent renames both peers show the same title.
- **Verification Mode:** `weft-core` integration tests + `apps/desktop` Vitest.

### AC-046: Document Rename in Peers' Review Digest

- **Verifies:** `FR-033` (`UC-038`)
- **Given:** Peer B in `Review` mode has reviewed Doc1 at `H0`; Peer A renames Doc1 (with or without a rationale note) and Peer B syncs.
- **When:** Peer B opens the review digest.
- **Then:** The digest holds exactly one document-level entry showing the old and new title attributed to Peer A with the rationale note or `"No rationale note provided"`, and Doc1 is `Unreviewed` with the entry counted; concurrent renames by Peer A and Peer B set the conflict flag and list both authors; a rename made only by Peer B produces no entry; after "Mark reviewed" the entry no longer appears; in `SilentMerge` no review panel or badge shows it.
- **Verification Mode:** `weft-core` unit tests, `weft-eval` diff-accuracy corpus Category G, and `apps/desktop` Vitest.

### AC-047: Local-Only Document Delete with Crash-Safe Ordering

- **Verifies:** `FR-034` (`UC-039`)
- **Given:** Doc1 stored locally with `doc.automerge`, `last_seen.json` and two `sync_states/*.bin` files, shared in the LAN session, open with an uncommitted edit, alongside Doc2.
- **When:** `ACT-1` presses the confirming button at once, moves the pointer off it and back, rests on it until it is full, and presses it (amended `2026-12-22`).
- **Then:** Nothing is deleted by the early press, by leaving and returning, or by the button being full; the press on the full button deletes, and the same holds with keyboard focus in place of the pointer. Doc1 is unshared (an inbound `SyncStart` is refused), its pending edit is flushed before removal, `docs/<doc_id>/` no longer exists, the document list omits it, and Doc2 is untouched; peers' copies are unchanged; an interruption after the commit-point directory rename leaves no listable Doc1 and the leftover is swept on the next start, while a failure before it leaves Doc1 fully loadable with the flushed edit; choosing Sync on Doc1 from a peer's catalog later re-downloads it as `Synced`. If the copy that comes back, by sync, live join or import, lacks edits this computer had sent, Doc1 can still be edited here and syncs with every peer afterwards, and edits from before and after count as this user's own (amended `2026-12-22`).
- **Verification Mode:** `weft-core` integration and fault-injection tests + `apps/desktop` Vitest.

---

## Stage 6e Rich Section Text Criteria (`AC-048`..`AC-051`)

### AC-048: Formatting Stored as Native Automerge Marks and Block Markers

- **Verifies:** `FR-035` (`UC-040`)
- **Given:** Live node `N1` whose `body` is the plain text `"Intro\nFirst\nSecond"`.
- **When:** `ACT-1` turns `Intro` into a level-2 heading, bolds `First`, makes `First` and `Second` a bulleted list, indents `Second` under `First`, and the document is saved, closed and reopened.
- **Then:** `N1.body_blocks` reads back `heading(level 2) "Intro"`, `unordered-list-item "First"` with `bold` over `First`, and `unordered-list-item "Second"` with `parents = ["unordered-list-item"]`; `N1.body` (the plain projection) is still `"Intro\nFirst\nSecond"`; the formatting is held as Automerge block markers and marks in `N1`'s existing `Text` object, attributed to `ACT-1`; a block list with a heading level of `4`, more than `6` parents or an unknown mark is rejected with `InvalidOperation` and writes nothing. A table with a header row reads back with the same rows and cells, two tables next to each other stay two, and a table inside a list, a quote or another table is rejected the same way (amended `2026-12-27`).
- **Verification Mode:** `weft-core` integration tests (`TEST-055`) + `apps/desktop` Vitest (`TEST-058`).

### AC-049: Plain Until Formatted, and Concurrent Formatting Converges

- **Verifies:** `FR-035` (`UC-040`); `NFR-001`
- **Given:** A document created before Stage 6e with plain bodies, open on Peers A and B.
- **When:** Peer A opens every section and types in `N1` without formatting; then, offline, Peer A bolds a word in `N2` while Peer B inserts a sentence in the same paragraph of `N2` and turns another paragraph of `N2` into a quote; the peers sync in either order.
- **Then:** Opening sections writes no operation, and Peer A's typing in `N1` writes only text operations (`N1.body_blocks` stays `None`); after sync both peers hold identical `N2.body` and `N2.body_blocks`, containing Peer A's bold word, Peer B's sentence and Peer B's quote; `edit_node_body` with a plain string on `N2` is rejected with `InvalidOperation`. When one peer adds a row to a table and the other a column or text in a cell, both peers end with the same table and no text is lost (amended `2026-12-27`).
- **Verification Mode:** `weft-core` integration tests (`TEST-055`) + `weft-eval` convergence proptest with formatting actions (`TEST-056`).

### AC-050: Links Accept Only Web and Mail Addresses and Open Outside the App

- **Verifies:** `FR-035` (`UC-041`)
- **Given:** Live node `N1` open in the body editor.
- **When:** `ACT-1` links a word to `https://example.org`, tries `javascript:alert(1)`, `file:///C:/` and `example org`, plain-clicks the link, then Ctrl+clicks it (Cmd+click on macOS).
- **Then:** The `https` link is stored as a `link` mark; the other three are refused in the link field with a message and, if sent directly, by `weft-core` with `InvalidOperation`; the plain click only places the caret; the Ctrl+click calls the opener with `https://example.org` and the app window does not navigate; the desktop capability allows the opener only for `http://*`, `https://*` and `mailto:*`.
- **Verification Mode:** `weft-core` unit tests + `apps/desktop` Vitest + capability file inspection (`TEST-059`).

### AC-051: Formatting Changes in Peers' Review Digest

- **Verifies:** `FR-036` (`UC-042`)
- **Given:** Peer B in `Review` mode has reviewed Doc1 at `H0`.
- **When:** Peer A (a) bolds a word in `N1`, (b) turns a paragraph of `N2` into a heading and edits a word in it, (c) types a new bold sentence in `N3`, (d) deletes a bold word in `N4`, and Peer B syncs; separately, Peer B formats `N5` themself.
- **Then:** Peer B's digest has `edit` entries for `N1`..`N4` attributed to Peer A; `N1` and `N2` carry `formatting_changed = true` (shown as "Formatting changed"), `N3` and `N4` carry `false`; `N1`'s before and after excerpts are equal plain text; the details of `N1` name the word and "Bold added", and those of `N2` name the paragraph and "Paragraph → Heading" (amended `2026-12-22`); there is no entry for `N5`; no new category appears and "Mark reviewed" clears the entries.
- **Verification Mode:** `weft-core` semantic-diff unit tests + `weft-eval` diff-accuracy corpus Category H (`TEST-057`) + `apps/desktop` Vitest (`TEST-058`).

---

## Stage 6f Live Collaboration Criteria (`AC-052`..`AC-064`)

### AC-052: Going Live Sends Each Change to Every Member, and Only After Opt-In

- **Verifies:** `FR-037` (`UC-043`, `UC-045`)
- **Given:** Peers A, B and C with display names; A has Doc1 and no live document; on-demand LAN sharing of Doc2 is active.
- **When:** A starts the app, edits Doc1, then puts Doc1 live; B and C join from A's invite; each of A, B and C edits a different section; then C goes offline, edits, and reconnects.
- **Then:** No live endpoint exists and no live connection is opened before A goes live; after the joins every peer holds the same Doc1 with all three edits; C's offline edits are kept while offline and reach A and B after reconnecting; Doc2's on-demand sharing behaves as before; Doc1 remains a complete local document on every peer.
- **Verification Mode:** `weft-sync` loopback tests (`TEST-061`) + desktop command tests (`TEST-062`); the offline-and-reconnect step by the manual two-computer check ([[Test-Strategy]] §Stage 6f).

### AC-053: Invite Codes Admit Only Holders of the Current Secret

- **Verifies:** `FR-038` (`UC-043`, `UC-044`, `UC-050`); `NFR-013`
- **Given:** A has Doc1 live with invite `I1`.
- **When:** B previews `I1`; B joins with `I1`; D joins with `I1` altered to carry another secret; A chooses New invite (`I2`); E joins with `I1`; F joins with `I2`; A pastes `I2` into their own Join dialog; someone pastes `"hello"`; G, who joined with `I1` and stopped live before the reset, goes live again; A stops live and H joins with `I2`.
- **Then:** The preview shows Doc1's title and A's name without any connection being made; B joins and receives all of Doc1; D is refused and no Doc1 directory remains on D's computer; after the reset B's link closes, B hears that A uses a new code and, with no one left on `I1`, that the code no longer works; E is refused with that reason, F joins; A's own invite is refused; `"hello"` is reported as not a Weft invite code; G is told the code no longer works and that A has the new one, keeps their copy, and can enter the new code or start a session of their own; H is told the document is not live right now, not that the code is bad.
- **Verification Mode:** `weft-sync` loopback tests (`TEST-061`) + desktop command tests (`TEST-062`).

### AC-054: The Open Document Catches Up Without a Manual Sync

- **Verifies:** `FR-039` (`UC-045`, `UC-049`)
- **Given:** A and B have Doc1 live; B has Doc1 open in `Review` mode with `N1` selected.
- **When:** A edits `N2`'s body and adds a node.
- **Then:** Without B fetching a catalog or syncing, B's outline shows the new node, `N2` shows A's text, B's digest lists A's changes once changes pause, and the document list's review badge updates; the frontend fetches the projected tree per change and the full workspace snapshot never; in `SilentMerge` mode no digest is computed.
- **Verification Mode:** desktop command tests (`TEST-062`) + `apps/desktop` Vitest (`TEST-065`).

### AC-055: Carets Carry First Names, Follow the Text, and Fade When Idle

- **Verifies:** `FR-040` (`UC-046`)
- **Given:** A (`"Noor Haddad"`) and B (`"Kai"`) in live Doc1; Noor's caret is after `"Pizza"` in `N1`'s body, Kai selects `"Pizza"` in `N2`.
- **When:** A third member inserts `"Hot "` at the start of `N1`'s body; then neither Noor nor Kai acts for 4 seconds; then Noor types.
- **Then:** Each viewer sees Noor's caret labelled `Noor` and Kai's selection labelled `Kai`, each in a colour that is the same on every computer; Noor's caret stays after `"Pizza"`; after 4 seconds both are semi-transparent; when Noor types her caret is opaque again; carets are hidden from assistive technology, are not part of the document text, and undo does not touch them; the local caret is sent at most once per 50 ms.
- **Verification Mode:** `weft-core` cursor test (`TEST-060`), `weft-sync` presence test (`TEST-061`), `apps/desktop` Vitest (`TEST-063`, `TEST-064`).

### AC-056: Outline Presence and Following

- **Verifies:** `FR-041` (`UC-046`, `UC-047`)
- **Given:** Live Doc1 where Kai is in `N3` (child of collapsed `N2`) and Noor is typing in `N1`.
- **When:** The viewer looks at the outline, then chooses Follow for Kai; Kai moves to `N4`; the viewer then types.
- **Then:** `N2` shows Kai's dot and `N1` a pulsing dot for Noor; outline rows re-render only when someone changes section or typing state; following selects `N3`, then `N4`, with a "Following Kai" banner; typing stops following; following also stops if Kai leaves.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-063`, `TEST-065`).

### AC-057: People Count and Connection Details

- **Verifies:** `FR-042` (`UC-048`)
- **Given:** Live Doc1 with Noor on the local network (3 ms, typing) and Kai through a relay (84 ms, idle); the viewer has 2 changes no one has confirmed.
- **When:** The viewer looks at the title bar and opens its people panel; later 4 more people join.
- **Then:** The title bar shows 3 people (including the viewer) with Noor's and Kai's avatars; the panel lists `Local network · 3 ms · typing` for Noor and `Relay · 84 ms · idle` for Kai and says 2 edits are waiting to send; when Kai stops live or closes Weft the count drops to 2 and Kai is gone from the panel, while if Kai's network drops Kai stays, as reconnecting, for at most 2 minutes; with 6 collaborators the title bar shows four avatars and `+2`; the document list marks Doc1 as live.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-065`) + browser preview (`?live=demo`); the `+N` overflow by inspection.

### AC-058: Notices, and Checkpoint Notes in Every Digest

- **Verifies:** `FR-043` (`UC-049`)
- **Given:** A, B and C in live Doc1; B in `Review` mode with Doc1 open.
- **When:** A edits `N1` and saves a checkpoint with the note `"Budget agreed"`; D joins; C leaves.
- **Then:** B sees notices `"A saved a checkpoint"` with `"Budget agreed"` and a Review button, `"D joined"`, and `"C left"`, each disappearing on its own unless hovered or focused; B's digest entry for `N1` carries the note `"Budget agreed"` attributed to A, without a catalog fetch or sync; at most four notices are shown at once.
- **Verification Mode:** `weft-sync` loopback tests (`TEST-061`) + desktop command tests (`TEST-062`) + `apps/desktop` Vitest (`TEST-065`).

### AC-059: A Stale Editor Does Not Undo a Collaborator's Edit

- **Verifies:** `FR-044` (`UC-045`)
- **Given:** `N1`'s body is `"Pizza"` on A and B; B's editor shows `"Pizza"`.
- **When:** A's change to `"Pizza for 40"` reaches B; then B, whose editor still started from `"Pizza"`, types `", vegan"`.
- **Then:** `N1`'s body becomes `"Pizza for 40, vegan"` on both; B's save returns that merged body and B's editor shows it once B's save has settled; a save whose base equals the stored body returns nothing to apply.
- **Verification Mode:** `weft-core` integration tests (`TEST-060`) + desktop command tests (`TEST-062`) + `apps/desktop` Vitest (`TEST-066`).

### AC-060: An Inbound On-Demand Sync Refreshes the Receiving Window

- **Verifies:** `FR-045` (`UC-051`)
- **Given:** B shares Doc1 over the LAN (not live) and has it open in `Review` mode.
- **When:** A fetches B's catalog and syncs Doc1 with a new edit.
- **Then:** B's window receives a `weft://sync-applied` event for Doc1, reloads its outline and digest, and shows A's edit in the digest without B fetching A's catalog or syncing; when Doc1 is not open, only B's document list is refreshed.
- **Verification Mode:** desktop command tests (`TEST-062`) + `apps/desktop` Vitest (`TEST-065`).

### AC-061: Stop, Persist and Resume

- **Verifies:** `FR-046` (`UC-050`)
- **Given:** A has Doc1 live with B connected.
- **When:** A restarts the app; then chooses Stop live, restarts, and goes live again; then B stops live and goes live again; then A deletes Doc2, which is also live.
- **Then:** After the restart Doc1 is live again with the same endpoint id, address and secret and B reconnects with the old invite; after Stop live A is gone from B's list, B stays live, Doc1 is still editable and shareable on demand on A's computer, and does not go live by itself at the next start; going live again uses the same code and A and B are connected without either entering it; B's own return uses A's code, shows no code of B's, and says so; Doc2 stops being live before it is deleted and `rooms.json` no longer lists it; no log line or error message contains an invite code or secret.
- **Verification Mode:** desktop command tests (`TEST-062`) + inspection.

### AC-062: Encrypted, Proven, Unpublished

- **Verifies:** `NFR-013` (`UC-043`, `UC-044`, `UC-050`)
- **Given:** The live endpoint configuration and the error mapping of the desktop shell.
- **When:** The configuration and error paths are inspected and the wrong-secret and reset tests run.
- **Then:** Every live connection is iroh QUIC with TLS 1.3; the room proof is keyed by the secret and bound to the connection's exported keying material; the endpoint uses the minimal preset with no address lookup publishing; room secrets and the identity key are stored only under `<workspace>/live/`; error messages and logs contain no invite code, secret, title, body or note.
- **Verification Mode:** Inspection + `weft-sync` loopback tests (`TEST-061`) + desktop command tests (`TEST-062`).

### AC-063: Propagation Latency Is Characterized per Path

- **Verifies:** `NFR-014` (`UC-045`)
- **Given:** Rooms of 2, 3 and 10 members on one LAN, on different networks with a direct path, and through a relay.
- **When:** Scripted edits are timestamped at commit on the sender and at arrival on each receiver.
- **Then:** The Stage 7 report gives median and 95th-percentile propagation per path and room size, with environment metadata; as a regression guard, an edit on loopback reaches the other peer in under 600 ms in the automated test.
- **Verification Mode:** Stage 7 measurement ([[Performance-Evaluation]]) + desktop command tests (`TEST-062`).

### AC-064: Traffic and Rendering Stay Proportional

- **Verifies:** `NFR-015` (`UC-045`, `UC-046`, `UC-048`)
- **Given:** Rooms of 2, 3 and 10 members, idle and with one or several people typing.
- **When:** Traffic, CPU and memory are recorded per member, and the frontend's render and IPC calls are counted.
- **Then:** Each change is sent once per link and not forwarded; an idle room sends one heads frame per link every 5 seconds and presence only on change; the frontend fetches the projected tree per incoming change, computes the digest only after changes pause and only in `Review`, and re-renders outline rows only on section or typing changes; documents that are not live do no live work; the Stage 7 report gives the recorded figures without a threshold fixed before measurement.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-063`, `TEST-065`) + inspection + Stage 7 measurement ([[Performance-Evaluation]]).

---

## Workspace Criteria (`AC-065`..`AC-070`)

### AC-065: Panes Stay Independent, Bounded and Restorable

- **Verifies:** `FR-047` (`UC-052`)
- **Given:** Two documents, one with unreviewed changes, and one pane open in `Review`.
- **When:** The user drags a section onto a side of the pane, opens the other document with **Open in Split View**, selects sections, collapses one digest, resizes a digest and a divider, moves and closes panes, tries a fifth pane, cancels a drag with `Esc`, deletes a document that is on screen, and restarts Weft.
- **Then:** Each new pane appears where the indicator showed it, with the dragged item; selections, expansion, history and open digests differ per pane, and each digest is that of its pane's document; every digest has the same width; an edit shows in the other panes on that document; editors keep their DOM node, caret and undo when other panes change; the fifth pane is refused with a reason; a cancelled drag leaves no trace; panes of the deleted document close; after the restart the home page offers the panes and brings them back when asked (amended `2026-12-22`); and in `SilentMerge` the panes are the same without digests.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-067`..`TEST-069`) + desktop command test (`TEST-069`) + browser preview inspection.

### AC-066: Changes Are Marked Where They Are

- **Verifies:** `FR-048` (`UC-030`, `UC-042`)
- **Given:** A digest in `Review` with a section whose text, formatting and title a peer changed, one that is new and one that moved.
- **When:** The user chooses **Go to section** on each, then presses `Esc`; does so again and types, goes to another section, or marks the changes reviewed; and does so once more on a body that has changed since the digest was computed.
- **Then:** New text, reformatted text and places with removed text are marked in the body, a new title and a new parent at their fields, and a new section whole; a key names each kind in words; every one of those actions puts the marks away; no text is marked in the changed body; neither the document nor its undo history has an entry for a mark.
- **Verification Mode:** `weft-core` semantic diff tests + `apps/desktop` Vitest (`TEST-071`) + browser preview inspection.

### AC-067: Full Screen and Finding Again

- **Verifies:** `FR-049` (`UC-054`)
- **Given:** A window of normal size, two panes, and a finished search with the find bar closed.
- **When:** The user presses `F11` twice, also over an open dialog; then `Ctrl+G` and `Ctrl+Shift+G`, in the pane of the search and in the other one.
- **Then:** The window fills the screen without its buttons and a line says how to leave; the second press brings both back; each find press selects the next or previous match of the same words in the pane in use, scrolled into view, starting from its open section. With nothing searched for yet, the find bar opens instead.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-073`) + browser preview inspection; the desktop window by hand.

### AC-068: Browser Shortcuts Do Nothing

- **Verifies:** `FR-050` (`UC-054`)
- **Given:** The app window with a section open.
- **When:** The user presses `Ctrl+J`, `Ctrl+P`, `Ctrl+S`, `Ctrl+U`, `Ctrl+R`, `F5`, `F12`, `Ctrl+Shift+I`, `Ctrl+Shift+J` and `Ctrl+Shift+C`; then types, copies, pastes, undoes, zooms and uses Weft's shortcuts.
- **Then:** None of the first group opens, reloads or saves anything; all of the second work as before.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-073`) + configuration check (`browserAcceleratorKeys` and `devtools` off in both Tauri configurations); the desktop window by hand.

### AC-069: Shortcuts Can Be Looked Up

- **Verifies:** `FR-051` (`UC-054`)
- **Given:** A document open in one pane.
- **When:** The user presses `Ctrl+/`, searches for "split", for "ctrl g" and by pressing `Ctrl+G`; closes the page; then presses `Alt+↓`, `Alt+↑`, `Ctrl+Shift+Enter`, `Ctrl+O` and `Ctrl+N`.
- **Then:** The page opens with its search field focused; each search lists the matching shortcuts and no others, and pressing the keys does not run the shortcut; no two shortcuts share keys; the section after and before opens, with the caret still in the text if it was there; the add form opens under the section, the import dialog and the home page open; none of them acts behind an open dialog.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-074`) + browser preview inspection.

### AC-070: Home Is Where Weft Starts

- **Verifies:** `FR-052` (`UC-053`, `UC-001`, `UC-002`)
- **Given:** Several documents, two panes open when Weft was last closed.
- **When:** The user starts Weft; opens a recent document; chooses New document and then Back; creates a document with a name and the Project plan sections, and tries one with a blank name; repeats the start in `SilentMerge`.
- **Then:** Weft starts on the home page with a greeting that fits the clock, ready for a name; New document is marked as current only while the page shows; Back returns to the same section; the document has the plan's sections in order and the blank name creates nothing; the page offers the last split view until a document is opened; recent documents are newest first and only ids and times are stored; in `SilentMerge` the page differs only in the missing unreviewed counts.
- **Verification Mode:** `apps/desktop` Vitest (`TEST-070`) + browser preview inspection.

---

## Clashing Edit Criteria (`AC-071`, `AC-072`)

### AC-071: The Review Asks About the Words That Clash

- **Verifies:** `FR-053` (`UC-055`)
- **Given:** Peers A and B hold the same section and have not heard from each other; a third person has reviewed it.
- **When:** A and B each change it: the same number, the same word, the same misspelling, the mark at the end, one removing a sentence the other extends, one adding "not" beside the other's addition; and in another section A and B correct different letters of one word, change different words and each add a sentence. All three then sync, and the third person opens the review.
- **Then:** The entry lists each clash once with its kind, the words before and now, and each version with its author; the changes that fit together are not listed; A, B and the third person find the same clashes; after **Mark reviewed** they do not return; `SilentMerge` shows none of this and holds the same text.
- **Verification Mode:** `weft-core` clash tests, `weft-eval` corpus Category I and property test, and `apps/desktop` Vitest (`TEST-075`) + browser preview inspection.

### AC-072: A Kept Version Ends the Clash

- **Verifies:** `FR-054` (`UC-055`)
- **Given:** A clash in the review, with the section open in the editor.
- **When:** The user keeps one version; in another clash keeps both; in a third keeps the sentence as it is; two people keep a version of the same clash before they sync; and the user chooses after someone changed the words.
- **Then:** The text holds the chosen words and nothing else changed; the open editor shows them; after syncing nobody is asked about them again, except that two people who kept the same version at once may find it there twice and are then asked once more, with one version and **Keep one**; the late choice writes nothing and the review says that the words have changed.
- **Verification Mode:** `weft-core` clash tests and property test, desktop command test, and `apps/desktop` Vitest (`TEST-075`) + browser preview inspection.

---

## Installing and Updating Criteria (`AC-073`..`AC-075`)

### AC-073: Installing and Removing Leaves Documents Alone

- **Verifies:** `FR-055` (`UC-056`)
- **Given:** A computer without Weft, and a package for its system and processor.
- **When:** The user installs it, writes something, installs a newer version while Weft is open with text typed a moment ago, and removes Weft; and on Windows removes it once more with the box for the documents ticked, first answering No and then Yes.
- **Then:** Windows asks for no administrator; Weft is in the menu of the system; the newer version has the text; an older version does not install over it; after removing, the program, its entries and its shortcuts are gone and the documents are there; they go only after the box and a Yes.
- **Verification Mode:** `scripts/test-windows-installer.ps1`, `scripts/test-linux-package.sh` and `scripts/test-macos-app.sh` (`TEST-077`), and looking at every page of the installer.

### AC-074: A `.weft` File Opens in Weft

- **Verifies:** `FR-056` (`UC-057`)
- **Given:** An installed Weft, and a `.weft` file.
- **When:** The user opens the file with Weft closed, with Weft open, and again after changing the document; opens a damaged file; and installs Weft where another program already opens `.weft` files.
- **Then:** The document opens each time, in the window that is there; the second time their changed copy opens with a line that says it was already here; the damaged file is refused with a message; the other program still opens `.weft` files, and Weft is among the choices.
- **Verification Mode:** Unit and desktop tests (`TEST-078`), the package scripts of `AC-073`.

### AC-075: Only a Genuine Update Is Installed

- **Verifies:** `FR-057` (`UC-058`)
- **Given:** An installed Weft, and a release page that offers in turn: the same version, an older one, none, a broken answer, a newer one with a damaged file, one signed with another key, one whose signature names another version, one that breaks off, and a good one.
- **When:** The day's look runs, or the user looks for updates in **Settings → About**, agrees to what is offered, cancels once, and turns the daily look off.
- **Then:** Without a newer version nothing appears and the daily look stays silent about errors; every bad file is refused with a reason and the installed Weft goes on; cancelling leaves everything as it was; the good one is installed, Weft starts again as the new version, and text typed just before is there; with the daily look off, nothing is asked of GitHub until the user does.
- **Verification Mode:** `apps/desktop` Vitest and Rust unit tests (`TEST-079`), and the installed app against a server that gives each of these answers.
