---
title: Use-Case Catalogue
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-2
  - use-cases
  - requirements
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Documentation-Conventions]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Diagram]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Use-Case Catalogue

> **Status:** `Proposed` (Five purely core authoring/CRDT-convergence use cases—`UC-004`..`UC-007` and `UC-021`—reflect `Approved` [[Project-Charter]] mandates and `[User decision]` rules with zero `Proposed` dependencies; all remaining use cases carry `Proposed` status because they rely on `Proposed` requirements, `Proposed` system actors `ACT-3`/`ACT-4`, or unresolved Stage 3–7 open questions `OQ-01`..`OQ-08` per [[Requirements-Overview]] §6.)

This catalogue defines **58 distinct, non-duplicative actor-goal use cases (`UC-001`..`UC-058`)** aligned with [[Stakeholders-and-Actors]] (`ACT-1`..`ACT-5`), [[Functional-Requirements]] (`FR-001`..`FR-057`), [[Non-Functional-Requirements]] (`NFR-001`..`NFR-015`), and [[Acceptance-Criteria]] (`AC-001`..`AC-075`). Domain 6 (`UC-037`..`UC-039`) was added in Stage 6d (`2026-12-17`), Domain 7 (`UC-040`..`UC-042`) in Stage 6e (`2026-12-21`), Domain 8 (`UC-043`..`UC-051`) in Stage 6f (`2026-12-21`), Domain 9 (`UC-052`..`UC-054`) with the interface overhaul (`2026-12-22`), Domain 10 (`UC-055`) on `2026-12-23` and Domain 11 (`UC-056`..`UC-058`) on `2026-12-25`. Visual system-boundary grouping appears in [[Use-Case-Diagram]], and forward traceability is compiled in [[Requirements-Traceability-Matrix]].

---

## Use-Case Index (`UC-001`..`UC-058`)

| Domain | ID Range | Count | Focus & Primary Actors |
|---|---|---|---|
| **1. Hierarchical Document Work** | `UC-001`..`UC-009` | 9 | Document creation/opening, tree navigation, and core operations (`add`, `edit`, `rename`, `delete`, `move`, sibling reorder) (`ACT-1`, `ACT-3`) |
| **2. Offline & Local-First Resilience** | `UC-010`..`UC-015` | 6 | Offline authoring durability, restart reload, non-blocking disconnect handling, sync resume, transfer recovery, storage fault safety (`ACT-1`..`ACT-4`) |
| **3. Peer Sync & Structural Convergence** | `UC-016`..`UC-023` | 8 | Local identity, optional mDNS, manual `IP:port` connection, session catalog pull, on-demand sync, CRDT text/cycle/rescue convergence (`ACT-1`..`ACT-5`) |
| **4. Review, `last-seen` & Attribution** | `UC-024`..`UC-032` | 9 | Optional rationale notes, unreviewed catch-up view, semantic diff, move paths, honest attribution, compound conflicts, navigation, snapshot-locked "Mark reviewed" (`ACT-1`..`ACT-4`) |
| **5. Data Portability & Evaluation Support** | `UC-033`..`UC-036` | 4 | `.weft` local backup export/import, Silent-Merge Study Mode toggle, headless `weft-eval` verification suites (`ACT-1`, `ACT-3`, `ACT-5`) |
| **6. Document Lifecycle Maintenance** | `UC-037`..`UC-039` | 3 | Attributed document rename, reviewing a peer's document rename, and local-only document delete (`ACT-1`..`ACT-4`) |
| **7. Rich Section Text** | `UC-040`..`UC-042` | 3 | Formatting a section body, adding and opening links, and reviewing a peer's formatting change (`ACT-1`..`ACT-3`) |
| **8. Live Collaboration** | `UC-043`..`UC-051` | 9 | Going live and inviting, joining, real-time co-editing, carets and outline presence, following, connection details, activity and checkpoint notices, stop/re-invite/resume, and seeing a peer's on-demand sync (`ACT-1`..`ACT-4`) |
| **9. Workspace** | `UC-052`..`UC-054` | 3 | Working in several panes at once: splitting, moving, resizing, closing and restoring; starting from the home page; working by keyboard and looking shortcuts up (`ACT-1`, `ACT-3`) |
| **10. Clashing Edits** | `UC-055` | 1 | Choosing which version of words to keep when several people changed them at once (`ACT-1`, `ACT-2`) |
| **11. Installing and Updating** | `UC-056`..`UC-058` | 3 | Installing and removing Weft, opening a `.weft` file from the file manager, installing a newer version (`ACT-1`, `ACT-3`) |

---

## Domain 1: Hierarchical Document Work (`UC-001`..`UC-009`)

### UC-001: Create a new local hierarchical document

- **1. ID and Name:** `UC-001` — Create a new local hierarchical document
- **2. Goal and Description:** Allow `ACT-1` to initialize a brand-new local hierarchical document backed by an isolated Automerge container and virtual root namespace without network access.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` gives a new document a name on the home page (`UC-053`), where Weft starts and where "New document" leads (`2026-12-22`).
- **5. Preconditions:** The Weft application is running with an accessible local workspace storage directory managed by `ACT-3`.
- **6. Main Success Flow:**
  1. `ACT-1` invokes document creation and provides a non-empty document name.
  2. `weft-core` allocates a unique `DocumentId` isolated from any existing documents in the workspace.
  3. `weft-core` initializes an empty Automerge document with a flat `nodes` map, an `actors` directory, and a virtual root namespace (`parent_id = None`).
  4. `ACT-3` writes the new document entry into local storage without opening any network socket.
  5. The desktop UI opens the document, with the sections `ACT-1` chose to start with or none, ready for node authoring (`UC-004`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Blank or whitespace-only name:* The system rejects creation with a validation prompt requiring a valid document name and creates no workspace artifacts.
  - `7b.` *Existing workspace documents present (`FR-004`):* `ACT-3` isolates the new `DocumentId` container so existing documents' heads, sync states, and `last_seen_heads` remain unaffected.
  - `7c.` *Local storage write failure:* `ACT-3` aborts initialization atomically without leaving partial files and surfaces a storage diagnostic (`UC-015`).
- **8. Postconditions:** A new local document with unique `DocumentId` and valid empty root tree is open and persisted locally; no remote peer state is contacted.
- **9. Related FR and NFR:** `FR-001`, `FR-004`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP` single-document creation via `FR-001`); `Should` (`Evaluation / Extended` multi-document isolation via `FR-004`) | Status: `Proposed` (`FR-001` and `NFR-003` are `Approved`; `FR-004` and `ACT-3` persistence boundary are `Proposed` pending `OQ-03`)
- **11. Acceptance Criteria:** `AC-001`, `AC-004`, `AC-035`
- **12. Notes and Assumptions:** Document creation requires zero cloud registration or external server allocation ([[Scope-and-Boundaries]]).

### UC-002: Open an existing local document from workspace

- **1. ID and Name:** `UC-002` — Open an existing local document from workspace
- **2. Goal and Description:** Allow `ACT-1` to select an existing local document from the workspace list, load its Automerge history and live tree, and restore its independent review status completely offline.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` selects a document entry from the workspace switcher or document list.
- **5. Preconditions:** At least one document was previously created (`UC-001`), pulled (`UC-019`), or imported (`UC-034`) and persisted by `ACT-3`.
- **6. Main Success Flow:**
  1. `ACT-1` selects the target document by title/`DocumentId` in the workspace view.
  2. `ACT-3` reads the document's Automerge bytes, per-peer `sync::State`, and local `last_seen_heads` isolated by `DocumentId`.
  3. `weft-core` loads the Automerge replica, computes deterministic tree projection for `current_heads`, and compares `last_seen_heads` against `current_heads`.
  4. The UI renders the document tree and accurately displays whether unreviewed remote changes exist.
- **7. Alternate and Exception Flows:**
  - `7a.` *Switching from another open document (`FR-004`):* Pending local debounced edits on the prior document are flushed before switching; `DocumentId` isolation prevents state leakage between documents.
  - `7b.` *Corrupted or unreadable payload:* `ACT-3` halts loading of the damaged artifact without mutating surviving documents and surfaces a recovery diagnostic (`UC-015`).
- **8. Postconditions:** The selected document is active in the editor with accurate materialized tree state and local `last_seen_heads`.
- **9. Related FR and NFR:** `FR-002`, `FR-004`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP` via `FR-002`); `Should` (`Evaluation / Extended` multi-document isolation via `FR-004`) | Status: `Proposed` (`FR-002` depends on `FR-012` and `OQ-03`)
- **11. Acceptance Criteria:** `AC-002`, `AC-004`, `AC-035`
- **12. Notes and Assumptions:** Assumes local workspace storage structure finalized in Stage 3 Persistence ADR (`OQ-03`).

### UC-003: View and navigate the hierarchical document tree

- **1. ID and Name:** `UC-003` — View and navigate the hierarchical document tree
- **2. Goal and Description:** Allow `ACT-1` to expand, collapse, and select nodes across arbitrary nesting levels to inspect each node's `title`, plain-text `body`, and ancestor path.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** A document is opened (`UC-002`) or modified, or `ACT-1` expands, collapses, or clicks a node in the tree outline.
- **5. Preconditions:** An active local document is loaded in memory (`UC-001` or `UC-002`).
- **6. Main Success Flow:**
  1. `weft-core` runs deterministic tree projection over the Automerge `nodes` map, excluding tombstoned (`deleted = true`) nodes and their un-rescued subtrees.
  2. The UI renders live nodes grouped under their projected `parent_id` and sorted deterministically by sibling `order_key`.
  3. `ACT-1` expands or collapses parent subtrees and selects a target node.
  4. The editor pane displays the selected node's `title`, plain-text `body`, and breadcrumb ancestor path.
- **7. Alternate and Exception Flows:**
  - `7a.` *Empty document:* The tree renders an explicit empty-document state prompting `ACT-1` to add a root node (`UC-004`).
  - `7b.` *Tombstoned nodes present in Automerge history:* Tombstoned nodes are omitted from the live navigation tree while remaining inspectable through the review digest (`UC-030`).
- **8. Postconditions:** `ACT-1` inspects the live hierarchical structure and selected node contents consistent with tree structural invariants (`NFR-002`).
- **9. Related FR and NFR:** `FR-003`; `NFR-002`, `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`FR-003` and `NFR-003` are `Approved`; projection invariant `NFR-002` is `Proposed` pending `OQ-01` and `OQ-04`)
- **11. Acceptance Criteria:** `AC-003`, `AC-034`, `AC-035`
- **12. Notes and Assumptions:** Assumes in-memory projection and React tree rendering remain responsive below ~2,000 nodes (`ASM-01`), to be tested empirically in `UC-036`.

### UC-004: Add a node at root or beneath a parent

- **1. ID and Name:** `UC-004` — Add a node at root or beneath a parent
- **2. Goal and Description:** Allow `ACT-1` to create a new titled plain-text node either at the document root (`parent_id = None`) or as a child beneath an existing live parent node.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` invokes "Add Root Node" or "Add Child Node" on a selected live parent.
- **5. Preconditions:** An active local document is open; if adding a child node, the chosen parent node exists and is not tombstoned (`deleted = false`).
- **6. Main Success Flow:**
  1. `ACT-1` requests creation of a new node at root or beneath a selected parent node and supplies an initial `title` (or accepts a default title).
  2. `weft-core` generates a new immutable UUID `NodeId`.
  3. `weft-core` writes the node record into the Automerge `nodes` map with `parent_id`, initial sibling position, `title`, an empty Automerge `Text` object for `body`, and `deleted = false`.
  4. The live projected tree refreshes immediately to display and focus the new node for editing.
- **7. Alternate and Exception Flows:**
  - `7a.` *Target parent concurrently tombstoned in memory:* If the parent is marked `deleted = true`, the UI rejects child creation beneath the deleted node and prompts `ACT-1` to choose a live parent or root.
- **8. Postconditions:** A new live node with unique `NodeId` and initialized Automerge `Text` `body` exists in the document tree.
- **9. Related FR and NFR:** `FR-005`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Approved` (Grounded directly in `FR-005`, `NFR-003`, and `ACT-1`; debounced persistence of edits is covered under `UC-010`)
- **11. Acceptance Criteria:** `AC-005`, `AC-035`
- **12. Notes and Assumptions:** Single-type titled plain-text nodes (`ASM-03`) avoid folder-vs-page splits per [[2026-12-09-weft-design]] §5.1.

### UC-005: Edit a node's body text

- **1. ID and Name:** `UC-005` — Edit a node's body text (originally "Edit a node's plain-text body content"; renamed by the Stage 6e amendment of `2026-12-21`)
- **2. Goal and Description:** Allow `ACT-1` to insert, replace, and delete text characters in a live node's `body` backed by an Automerge `Text` CRDT object.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` types, pastes, or deletes characters inside the active node's body editor (TipTap on ProseMirror since Stage 6e).
- **5. Preconditions:** A live (non-tombstoned) node is selected in an open local document (`UC-003`, `UC-004`).
- **6. Main Success Flow:**
  1. `ACT-1` modifies text at one or more character offsets within the selected node's body.
  2. `weft-core` translates character splice operations (`update_text`, or `update_spans` for a formatted body, `FR-035`) onto that node's Automerge `Text` CRDT object.
  3. The node retains its immutable `NodeId`, `title`, `parent_id`, and sibling position.
  4. The editor displays the updated text immediately without network dependencies.
- **7. Alternate and Exception Flows:**
  - `7a.` *Formatted content pasted from clipboard:* Formatting the body supports (`FR-035`) is kept; anything else (images, colours, unsupported block types) is reduced to text. *(Tables are supported as of `2026-12-26` under `UC-040`; originally superseded `2026-12-21`: "Formatting attributes are stripped or normalized to plain text consistent with the plain-text node model".)*
  - `7b.` *Node became tombstoned via prior sync:* Editing a tombstoned node is blocked in the live editor; tombstoned content remains read-only in review inspection (`UC-030`).
  - `7c.` *A peer's edit arrives while `ACT-1` is in the editor:* Once `ACT-1`'s pending edit is saved, the merged body is applied to the editor as one minimal replace step; the caret and `ACT-1`'s undo history are kept ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §1).
- **8. Postconditions:** The node's Automerge `Text` `body` reflects `ACT-1`'s character mutations while structural attributes remain unchanged.
- **9. Related FR and NFR:** `FR-006`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Approved` (Grounded in `FR-006`, `NFR-003`, and `ACT-1`; debounced auto-commit persistence is tracked in `UC-010` / `FR-011`)
- **11. Acceptance Criteria:** `AC-006`, `AC-035`
- **12. Notes and Assumptions:** Formatting is `UC-040`; binary attachments stay excluded per [[Scope-and-Boundaries]]. (Superseded `2026-12-21`: *"Rich-text formatting and binary attachments are excluded"*.)

### UC-006: Rename a node's title

- **1. ID and Name:** `UC-006` — Rename a node's title
- **2. Goal and Description:** Allow `ACT-1` to update a live node's `title` string while preserving its `NodeId`, `body` text, parent link, and child subtree.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` edits the heading/title field of a selected node or triggers inline rename in the tree view.
- **5. Preconditions:** The target node exists and has `deleted = false`.
- **6. Main Success Flow:**
  1. `ACT-1` enters a new non-empty `title` for the selected live node.
  2. `weft-core` updates only the `title` field in the node's Automerge map entry.
  3. The tree outline and node editor reflect the updated title while keeping `NodeId`, `body`, `parent_id`, sibling position, and all child attachments intact.
- **7. Alternate and Exception Flows:**
  - `7a.` *Empty title submitted:* The UI prevents committing an empty title and reverts the input field to the prior valid `title`.
  - `7b.` *Title equals existing value:* No redundant mutation is recorded in Automerge state.
- **8. Postconditions:** The node displays the new `title` with full structural and body continuity preserved.
- **9. Related FR and NFR:** `FR-007`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Approved`
- **11. Acceptance Criteria:** `AC-007`, `AC-035`
- **12. Notes and Assumptions:** Explicit `title` updates enable semantic diff classification as `rename` distinct from body `edit` or structural `move` (`FR-027`).

### UC-007: Delete a node and its subtree

- **1. ID and Name:** `UC-007` — Delete a node and its subtree
- **2. Goal and Description:** Allow `ACT-1` to tombstone a selected node (`deleted = true`), removing it and its descendants from the live tree while preserving metadata for review inspection and concurrent conflict handling.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` invokes "Delete Node" on a selected live node in the tree outline.
- **5. Preconditions:** The selected node exists and currently has `deleted = false`.
- **6. Main Success Flow:**
  1. `ACT-1` initiates deletion on the target node (confirming if the node has live descendants).
  2. `weft-core` sets `deleted = true` on that node's Automerge record without erasing its `NodeId`, `title`, `body`, or prior `parent_id`.
  3. Deterministic tree projection omits the tombstoned node and its entire descendant subtree from the live visible tree.
  4. If the deleted node was active in the editor, the UI clears or shifts selection to an adjacent live node or empty state.
- **7. Alternate and Exception Flows:**
  - `7a.` *User cancels confirmation on a non-empty subtree:* No Automerge field is modified and the subtree remains live.
  - `7b.` *Concurrent peer later adds or moves a child beneath the tombstoned node:* Rescued during projection and flagged for review (`UC-023`).
- **8. Postconditions:** The node is marked `deleted = true`, hidden along with its subtree from live navigation, and retained in Automerge history for peer catch-up inspection (`UC-030`).
- **9. Related FR and NFR:** `FR-008`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Approved`
- **11. Acceptance Criteria:** `AC-008`, `AC-035`
- **12. Notes and Assumptions:** Subtree tombstone semantics reflect the `[User decision]` recorded in [[2026-12-09-weft-design]] §5.6.

### UC-008: Move a node to a different parent

- **1. ID and Name:** `UC-008` — Move a node to a different parent
- **2. Goal and Description:** Allow `ACT-1` to reparent a live node (with its attached subtree) beneath another live node or the document root while preventing local parent-child cycles.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` drags or invokes "Move to..." to place a live node under a different parent or at root.
- **5. Preconditions:** Both the moved node and target parent (unless `parent_id = None` for root) exist and are live (`deleted = false`).
- **6. Main Success Flow:**
  1. `ACT-1` selects the source node and specifies a destination parent (`Some(target_parent_id)` or `None` for root).
  2. `weft-core` validates that the target parent is neither the source node itself nor any live descendant of the source node.
  3. `weft-core` updates `parent_id` and assigns an `order_key` at the destination sibling position while leaving `NodeId`, `title`, `body`, and child links untouched.
  4. The projected tree immediately reflects the relocated subtree under its new parent.
- **7. Alternate and Exception Flows:**
  - `7a.` *Self-move or move under own descendant:* `weft-core` rejects the operation with zero Automerge mutation and displays a cycle-prevention warning.
  - `7b.` *Move to same parent without parent change:* Handled as sibling reordering (`UC-009`) if position changes, or no-op if unchanged.
- **8. Postconditions:** The node and its descendants appear under the new valid parent with `NodeId` and content preserved, maintaining acyclicity (`NFR-002`).
- **9. Related FR and NFR:** `FR-009`; `NFR-002`, `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`FR-009` and `NFR-003` are `Approved`; `NFR-002` tree-projection invariants depend on `OQ-01` and `OQ-04`)
- **11. Acceptance Criteria:** `AC-009`, `AC-034`, `AC-035`
- **12. Notes and Assumptions:** Concurrent cross-replica cycles that bypass single-replica validation are resolved deterministically in `UC-022`.

### UC-009: Reorder a node among its siblings

- **1. ID and Name:** `UC-009` — Reorder a node among its siblings
- **2. Goal and Description:** Allow `ACT-1` to adjust a live node's position among siblings sharing the same parent by updating only that node's fractional `order_key`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` reorders a node before, between, or after sibling nodes under the same parent via drag-and-drop or keyboard move command.
- **5. Preconditions:** A live document contains at least two live siblings under the same `parent_id` (including root `None`).
- **6. Main Success Flow:**
  1. `ACT-1` indicates a new sibling slot (before first sibling, between two adjacent siblings, or after last sibling).
  2. `weft-core` computes a new fractional `order_key` sorting lexicographically between the adjacent siblings' `order_key` values.
  3. `weft-core` updates only the moved node's `order_key` without modifying any sibling node records in the Automerge map.
  4. The tree view re-renders siblings in the updated deterministic order.
- **7. Alternate and Exception Flows:**
  - `7a.` *Adjacent siblings temporarily share an identical `order_key` from prior concurrent inserts:* `weft-core` resolves display order via deterministic tie-breaking (`OQ-04`) and computes a valid separated key for the reordered node.
  - `7b.` *Dropped back into original slot:* No mutation occurs.
- **8. Postconditions:** Only the reordered node's `order_key` updates; sibling nodes remain untouched and sort deterministically.
- **9. Related FR and NFR:** `FR-010`; `NFR-002`, `NFR-003`
- **10. Priority and Release:** `Should` (`Evaluation / Extended` via `FR-010`, governed by `MVP` invariants `NFR-002` and `NFR-003`) | Status: `Proposed` (`OQ-04`)
- **11. Acceptance Criteria:** `AC-010`, `AC-034`, `AC-035`
- **12. Notes and Assumptions:** Fractional indexing algorithm and collision-free key growth bounds are resolved in Stage 3 Data-Model ADR (`OQ-04`).

---

## Domain 2: Offline & Local-First Resilience (`UC-010`..`UC-015`)

### UC-010: Author and restructure a document offline

- **1. ID and Name:** `UC-010` — Author and restructure a document offline
- **2. Goal and Description:** Enable `ACT-1` to perform full local authoring (`add`, `edit`, `rename`, `delete`, `move`) with debounced auto-commits and local persistence even when all network interfaces are down.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` edits or restructures nodes in an open document while offline (no peer connection active).
- **5. Preconditions:** An open local document exists (`UC-001` or `UC-002`); local storage managed by `ACT-3` is writable.
- **6. Main Success Flow:**
  1. `ACT-1` executes one or more node operations (`UC-004`..`UC-009`) over an arbitrary offline interval.
  2. Following the configured debounce window, `weft-core` automatically commits pending mutations to the local Automerge replica tagged with the local `ActorId`, advancing local `current_heads` without manual save commands.
  3. `ACT-3` persists updated Automerge document bytes, local actor metadata, and unmodified `last_seen_heads` strictly in local storage without network activity.
  4. Local `last_seen_heads` remains outside the shared Automerge CRDT state and advances zero steps from self-edits.
- **7. Alternate and Exception Flows:**
  - `7a.` *User closes application or triggers sync before debounce timer expires:* Pending buffered mutations are flushed immediately into an Automerge commit and persisted via `ACT-3` before close or sync.
  - `7b.` *Storage write fails during auto-commit persistence:* `ACT-3` aborts atomically and reports an explicit diagnostic without discarding prior valid state (`UC-015`).
- **8. Postconditions:** All offline authoring work is committed locally to Automerge history and durably saved by `ACT-3` with zero network calls.
- **9. Related FR and NFR:** `FR-011`, `FR-012`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`FR-011` depends on `OQ-02`; `FR-012` and `ACT-3` depend on `OQ-03`)
- **11. Acceptance Criteria:** `AC-011`, `AC-012`, `AC-035`
- **12. Notes and Assumptions:** Debounced commit grouping interacts with optional rationale checkpointing (`UC-024`, `OQ-02`).

### UC-011: Reopen persisted documents and review state after restart

- **1. ID and Name:** `UC-011` — Reopen persisted documents and review state after restart
- **2. Goal and Description:** Restore persisted Automerge documents, per-peer `sync::State`, local identity metadata, and per-`(DocumentId, LocalUserId)` `last_seen_heads` intact across application restarts.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` relaunches the Weft desktop application after a normal shutdown or unexpected process exit.
- **5. Preconditions:** Prior workspace documents, peer `sync::State` records, and `last_seen_heads` checkpoints were persisted by `ACT-3`.
- **6. Main Success Flow:**
  1. `ACT-1` starts Weft; `ACT-3` enumerates persisted workspace entries completely offline.
  2. `ACT-3` loads each document's Automerge bytes, encoded per-peer `sync::State`, and external `last_seen_heads`.
  3. `weft-core` reconstructs the projected tree and recalculates unreviewed status between `last_seen_heads` and `current_heads`.
  4. `ACT-1` sees the exact prior tree state, unreviewed review indicators, and local identity profile intact.
- **7. Alternate and Exception Flows:**
  - `7a.` *Prior session crashed mid-write:* Atomic persistence boundaries preserve the last complete valid snapshot; `ACT-3` discards incomplete temporary artifacts and reloads the valid checkpoint (`UC-015`).
  - `7b.` *Restart occurred mid-review (before "Mark reviewed"):* Because `last_seen_heads` advances only on explicit acknowledgement (`UC-031`), unreviewed entries remain available upon reopening.
- **8. Postconditions:** All persisted documents, sync states, and review checkpoints match the last valid pre-exit state without data loss.
- **9. Related FR and NFR:** `FR-002`, `FR-012`, `FR-014`; `NFR-003`, `NFR-004`
- **10. Priority and Release:** `Must` (`MVP` restart recovery via `FR-002`, `FR-012`, `FR-014`); `Should` (`Evaluation / Extended` atomic crash-safety validation via `NFR-004`) | Status: `Proposed` (`OQ-03`)
- **11. Acceptance Criteria:** `AC-002`, `AC-012`, `AC-014`, `AC-035`, `AC-036`
- **12. Notes and Assumptions:** Flush ordering and atomic write implementation are governed by Stage 3 Persistence ADR (`OQ-03`).

### UC-012: Detect unavailable peer or LAN connectivity without blocking editing

- **1. ID and Name:** `UC-012` — Detect unavailable peer or LAN connectivity without blocking editing
- **2. Goal and Description:** Detect unreachable LAN peers or inactive network interfaces during discovery or sync attempts and display clear status diagnostics without freezing or interrupting local work.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` initiates peer discovery, opens a manual `IP:port` connection, or triggers sync while the peer is offline or the LAN interface is unavailable.
- **5. Preconditions:** Weft is open with an active local document; target peer endpoint is unreachable or local LAN interface is down.
- **6. Main Success Flow:**
  1. `ACT-4` executes connection or discovery asynchronously on background transport tasks.
  2. Connection attempt fails with refusal, timeout, or unreachable network interface error.
  3. `ACT-4` logs structured diagnostics (document/peer IDs and error class without printing node `title` or `body` text per `NFR-010`) and reports an explicit unreachable-peer status to the UI.
  4. `ACT-1` continues editing nodes, inspecting previously synced diffs, and advancing local review checkpoints without UI freeze or edit loss.
- **7. Alternate and Exception Flows:**
  - `7a.` *User cancels connection attempt mid-timeout:* `ACT-4` aborts the pending socket handshake immediately and marks the peer disconnected.
  - `7b.` *Multicast/mDNS blocked on subnet (`FR-017`):* Discovery reports zero discovered peers gracefully while manual `IP:port` entry (`UC-018`) and local workflows remain unaffected.
- **8. Postconditions:** Explicit offline/unreachable peer status is shown; editor responsiveness and local unsaved/auto-committed work remain intact.
- **9. Related FR and NFR:** `FR-013`; `NFR-003`, `NFR-010`
- **10. Priority and Release:** `Must` (`MVP` via `FR-013` and `NFR-003`); `Should` (`Evaluation / Extended` log redaction via `NFR-010`) | Status: `Proposed` (`FR-013` and `NFR-003` are `Approved`, while `NFR-010` and `ACT-4` transport details are `Proposed`)
- **11. Acceptance Criteria:** `AC-013`, `AC-035`, `AC-042`
- **12. Notes and Assumptions:** Async transport execution must remain decoupled from the UI thread and pure `weft-core` logic (`NFR-008`).

### UC-013: Resume synchronization after connectivity returns

- **1. ID and Name:** `UC-013` — Resume synchronization after connectivity returns
- **2. Goal and Description:** Allow `ACT-1` to reconnect to a previously unreachable peer (`ACT-2`) once LAN connectivity is restored and incrementally converge accumulated offline edits.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` re-initiates peer connection or triggers sync after previously observing an unreachable peer (`UC-012`) or offline period (`UC-010`).
- **5. Preconditions:** Both peers hold diverged or partially synced local replicas of the same `DocumentId` and encoded per-peer `sync::State` (if previously paired); LAN connectivity is now available.
- **6. Main Success Flow:**
  1. `ACT-1` connects to `ACT-2` via manual `IP:port` (`UC-018`) or discovered peer entry (`UC-017`) and triggers sync (`UC-020`).
  2. `ACT-3` loads stored per-peer `sync::State` (or initializes fresh state if none exists) for that `DocumentId`.
  3. `ACT-4` exchanges Automerge `sync::State` messages between `ACT-1` and `ACT-2` until both replicas reach identical `current_heads`.
  4. `ACT-3` saves updated Automerge document bytes and updated `sync::State`; remote changes since `last_seen_heads` appear in the review digest (`UC-025`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Previous attempt dropped mid-transfer:* Resumes incrementally from saved partial state without duplicate or lost nodes (`UC-014`).
  - `7b.` *Peer still offline on retry:* `ACT-4` reports unreachable status cleanly without blocking local authoring (`UC-012`).
- **8. Postconditions:** Both peers converge to identical `current_heads` and `ACT-1` sees newly merged peer changes flagged relative to `last_seen_heads`.
- **9. Related FR and NFR:** `FR-013`, `FR-019`, `FR-020`; `NFR-004`
- **10. Priority and Release:** `Must` (`MVP` reconnect & sync via `FR-013`/`FR-019`); `Should` (`Evaluation / Extended` interrupted-state persistence via `FR-020`/`NFR-004`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-013`, `AC-019`, `AC-020`, `AC-036`
- **12. Notes and Assumptions:** Synchronization remains explicitly user-triggered ([[2026-12-09-weft-design]] §5.7) so reconnection never alters text silently mid-keystroke.

### UC-014: Recover from an interrupted synchronization transfer

- **1. ID and Name:** `UC-014` — Recover from an interrupted synchronization transfer
- **2. Goal and Description:** Ensure a mid-session LAN disconnect or closed peer window leaves local Automerge state, `sync::State`, and `last_seen_heads` valid on disk and enables clean incremental resume on reconnection.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-4` detects unexpected connection termination, socket timeout, or peer exit mid-way through a multi-message Automerge `sync::State` exchange.
- **5. Preconditions:** An on-demand sync session (`UC-020`) is actively exchanging multiple Automerge sync messages between `ACT-1` and `ACT-2`.
- **6. Main Success Flow:**
  1. `ACT-4` processes incoming sync frames applied to the in-memory Automerge replica prior to the drop and detects transport termination.
  2. `ACT-3` atomically persists the partially synchronized Automerge document bytes and encoded `sync::State` (`encode`) while preserving `last_seen_heads` untouched.
  3. The UI notifies `ACT-1` that synchronization was interrupted and indicates any partially received unreviewed changes safely.
  4. When `ACT-1` later reconnects to `ACT-2` (`UC-013`), `ACT-3` decodes the saved `sync::State` (`decode`) and `ACT-4` completes convergence incrementally with zero duplicate or lost nodes.
- **7. Alternate and Exception Flows:**
  - `7a.` *Storage fault occurs while persisting partial transfer:* `ACT-3` rolls back the failing write atomically so the prior pre-sync checkpoint remains intact (`UC-015`).
  - `7b.` *Corrupted encoded `sync::State` detected on reload:* `ACT-3` discards the corrupted peer sync cache and re-initializes a fresh `sync::State` handshake without losing document history.
- **8. Postconditions:** Neither replica suffers torn checkpoints, corrupted documents, or duplicated nodes; subsequent reconnect converges to identical `current_heads`.
- **9. Related FR and NFR:** `FR-020`; `NFR-004`
- **10. Priority and Release:** `Should` (`Evaluation / Extended`) | Status: `Proposed` (`OQ-03`)
- **11. Acceptance Criteria:** `AC-020`, `AC-036`
- **12. Notes and Assumptions:** `automerge v0.12.0` `sync::State::encode`/`decode` APIs verified in Stage 1 ([[Source-Register]] `SRC-17`).

### UC-015: Handle local storage failure safely without corruption

- **1. ID and Name:** `UC-015` — Handle local storage failure safely without corruption
- **2. Goal and Description:** Protect persisted Automerge documents, `sync::State`, and `last_seen_heads` from corruption by aborting failing writes atomically and presenting a clear, privacy-safe recovery diagnostic.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-3` encounters a filesystem permission error, exhausted disk space, I/O error, or malformed stored payload during a save, checkpoint update, or document read.
- **5. Preconditions:** A valid prior persisted state exists (for writes) or workspace storage contains an unreadable/corrupted file (for reads), and an authoring, sync, or review operation triggers `ACT-3`.
- **6. Main Success Flow:**
  1. `ACT-3` executes writes against a temporary or transactional boundary before committing the replacement.
  2. The underlying filesystem or storage backend raises a write or read fault.
  3. `ACT-3` aborts the failing write atomically without overwriting the last valid Automerge document, `sync::State`, or `last_seen_heads`.
  4. The system emits a diagnostic log containing error metadata (omitting node `title` and `body` text per `NFR-010`) and presents an explicit recovery banner to `ACT-1`.
- **7. Alternate and Exception Flows:**
  - `7a.` *`ACT-1` frees space or fixes permissions and retries:* `ACT-3` persists the pending in-memory Automerge changes cleanly and clears the diagnostic banner.
  - `7b.` *User exports emergency backup while workspace path is degraded:* `ACT-1` exports the live in-memory replica to an alternate writable `.weft` path (`UC-033`).
- **8. Postconditions:** Prior valid persisted checkpoints remain intact and readable; no partial or torn writes corrupt workspace state.
- **9. Related FR and NFR:** `FR-014`; `NFR-004`, `NFR-010`
- **10. Priority and Release:** `Must` (`MVP` via `FR-014`); `Should` (`Evaluation / Extended` atomic fault validation and log redaction via `NFR-004`, `NFR-010`) | Status: `Proposed` (`OQ-03`)
- **11. Acceptance Criteria:** `AC-014`, `AC-036`, `AC-042`
- **12. Notes and Assumptions:** Exact transactional flush strategy (atomic temp-file rename vs. SQLite transaction) is resolved in Stage 3 Persistence ADR (`OQ-03`).

---

## Domain 3: Peer Sync & Structural Convergence (`UC-016`..`UC-023`)

### UC-016: Configure local display name and peer identity

- **1. ID and Name:** `UC-016` — Configure local display name and peer identity
- **2. Goal and Description:** Allow `ACT-1` to configure a local `display_name` paired with their installation's Automerge `ActorId` and record that profile in the in-document `actors` directory without registration or central identity accounts.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` sets or edits their local `display_name` on initial launch or in local workspace profile settings.
- **5. Preconditions:** Weft installation is initialized locally; `ACT-3` can persist local actor profile metadata.
- **6. Main Success Flow:**
  1. `ACT-1` enters a non-empty local `display_name` (for example, `"Alice"`).
  2. `weft-core` pairs `display_name` with the installation's persistent Automerge `ActorId`.
  3. `ACT-3` persists the local actor profile outside any network dependency.
  4. When `ACT-1` creates, joins, or commits to a document, `weft-core` records or updates the entry in that document's in-document `actors` directory (`ActorId -> ActorProfile`) and tags local commits with that `ActorId`. A document that arrived by import, join or sync has an `ActorId` of its own for this (`2026-12-22`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Blank `display_name` submitted:* The UI rejects the blank entry and retains the prior profile or prompts for a valid non-empty string.
  - `7b.` *Two peers independently choose the same `display_name` (e.g., `"Sam"`):* Both distinct `ActorId`s persist cleanly in `actors`; review digests disambiguate them via short `ActorId` suffixes (`UC-028`, `NFR-007`).
- **8. Postconditions:** Local commits carry a stable `ActorId` mapped in the in-document `actors` directory without centralized credentials ([[Stakeholders-and-Actors]] §4).
- **9. Related FR and NFR:** `FR-015`; `NFR-007`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-07`)
- **11. Acceptance Criteria:** `AC-015`, `AC-039`
- **12. Notes and Assumptions:** Self-asserted local names over trusted LAN (`ASM-02`) provide collaborative visibility rather than cryptographic authorship verification (`NFR-007`).

### UC-017: Discover peers on LAN via optional mDNS

- **1. ID and Name:** `UC-017` — Discover peers on LAN via optional mDNS
- **2. Goal and Description:** Allow `ACT-1` to optionally enable mDNS service advertisement and discovery on the local subnet so nearby active Weft instances (`ACT-2`) appear automatically for selection alongside manual `IP:port` entry.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` enables mDNS discovery in the LAN Sync panel or opens peer selection with mDNS active.
- **5. Preconditions:** `ACT-1` and one or more `ACT-2` instances are running on the same local subnet with mDNS enabled (`ACT-4` listener bound).
- **6. Main Success Flow:**
  1. `ACT-4` registers Weft's local mDNS service advertisement including peer display name and listening port, and browses for matching services on the subnet.
  2. Remote `ACT-2` instances advertise on the same subnet.
  3. `ACT-4` populates a selectable list of discovered peers with resolved LAN `IP:port` endpoints.
  4. `ACT-1` selects a discovered peer to initiate connection (`UC-018` / `UC-020`).
- **7. Alternate and Exception Flows:**
  - `7a.` *mDNS toggled off by user:* `ACT-4` stops mDNS advertisement/browsing cleanly with zero errors; manual `IP:port` connection (`UC-018`) and local authoring continue normally.
  - `7b.` *Multicast traffic blocked by OS firewall, VM NAT, or campus Wi-Fi:* Discovery yields an empty list without blocking; `ACT-1` connects directly via manual `IP:port` (`UC-018`).
- **8. Postconditions:** Discovered LAN peers are listed for selection when available, or mDNS remains cleanly bypassed without degrading core sync (`FR-016`).
- **9. Related FR and NFR:** `FR-017`; NFR: None directly bound
- **10. Priority and Release:** `Could` (`Evaluation / Extended`) | Status: `Proposed` (`FR-017` convenience capability backed by `FR-016`)
- **11. Acceptance Criteria:** `AC-017`
- **12. Notes and Assumptions:** Stage 1 verification identified `mdns-sd v0.22.1` as candidate crate ([[Open-Questions-and-Assumptions]] `OQ-06`); operates safely without degrading offline availability (`NFR-003`).

### UC-018: Connect directly to a peer via manual IP and port

- **1. ID and Name:** `UC-018` — Connect directly to a peer via manual IP and port
- **2. Goal and Description:** Allow `ACT-1` to establish a direct peer-to-peer LAN session with `ACT-2` by entering the peer's displayed listening `IP:port` address, independent of mDNS availability or operating system.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` reads `ACT-2`'s listening `IP:port` indicator and submits that address in the direct-connect field.
- **5. Preconditions:** `ACT-4` has bound an active LAN transport listener on `ACT-2` displaying its listening address/port; both peers share a reachable LAN or loopback path.
- **6. Main Success Flow:**
  1. `ACT-2`'s `ACT-4` listener binds a local TCP/WebSocket port and displays its reachable `IP:port`.
  2. `ACT-1` enters `ACT-2`'s `IP:port` and clicks "Connect".
  3. `ACT-4` opens a direct bidirectional peer-to-peer transport channel between `ACT-1` and `ACT-2`.
  4. Both UIs display the connected peer status and unlock catalog browsing (`UC-019`) and on-demand sync (`UC-020`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Malformed `IP:port` syntax entered:* Client validation rejects the input immediately and explains expected `host:port` formatting.
  - `7b.` *Host unreachable, firewall blocked, or port closed:* `ACT-4` surfaces a non-blocking unreachable diagnostic (`UC-012`).
  - `7c.` *Cross-OS peer pairing (`NFR-009`):* `ACT-1` on one OS (e.g., Windows) connects identically to `ACT-2` on macOS or Linux.
- **8. Postconditions:** An active direct P2P LAN session channel connects `ACT-1` and `ACT-2` without central relay servers.
- **9. Related FR and NFR:** `FR-016`; `NFR-009`
- **10. Priority and Release:** `Must` (`MVP` via `FR-016`); `Should` (`Evaluation / Extended` cross-OS build/interop matrix via `NFR-009`) | Status: `Proposed` (`FR-016` and `NFR-009` are `Approved`; `ACT-4` WebSocket/TCP transport realization is `Proposed`)
- **11. Acceptance Criteria:** `AC-016`, `AC-041`
- **12. Notes and Assumptions:** Guarantees reliable pairing on multicast-restricted networks and heterogeneous VMs (`ASM-05`).

### UC-019: Browse and pull a session-shared document from a connected LAN peer

- **1. ID and Name:** `UC-019` — Browse and pull a session-shared document from a connected LAN peer
- **2. Goal and Description:** Allow `ACT-1` to view the catalog of workspace documents `ACT-2` has explicitly shared for the current LAN session, pull a new document locally for initial collaboration, and initialize local `last_seen_heads` to the fetched `current_heads`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` requests the connected peer's shared document catalog and selects an unowned document to pull locally.
- **5. Preconditions:** `ACT-1` is connected to `ACT-2` (`UC-018`); `ACT-2` has marked at least one workspace document as shared for the session.
- **6. Main Success Flow:**
  1. `ACT-2`'s `ACT-4` service sends a filtered catalog containing only session-shared `DocumentId` and title pairs (omitting unshared local documents).
  2. `ACT-1` selects a shared document (`DocShared`) that does not yet exist in `ACT-1`'s workspace.
  3. `ACT-4` transfers `DocShared`'s Automerge state to `ACT-1` isolated under `DocShared`'s `DocumentId` (`FR-004`).
  4. `weft-core` initializes `ACT-1`'s local external `last_seen_heads` equal to the fetched `current_heads` (`FR-024`) while keeping full document change history inspectable on demand.
  5. `ACT-3` persists `DocShared` and its initial `last_seen_heads` locally without affecting `ACT-2`'s checkpoints or other documents in `ACT-1`'s workspace.
- **7. Alternate and Exception Flows:**
  - `7a.` *No documents marked shared by `ACT-2`:* The catalog displays an explicit empty-shared-list state; unshared documents remain private on `ACT-2`.
  - `7b.` *`DocShared` already exists in `ACT-1`'s workspace:* The system offers incremental on-demand synchronization (`UC-020`) rather than overwriting or duplicating the workspace document.
  - `7c.` *Transfer drops before completion:* `ACT-3` discards incomplete first-join setup safely or preserves partial transfer state cleanly (`UC-014`, `UC-015`).
- **8. Postconditions:** `ACT-1` holds an isolated local replica of `DocShared` with `last_seen_heads = current_heads` (zero false unread backlog on initial join).
- **9. Related FR and NFR:** `FR-004`, `FR-018`, `FR-024`; NFR: None directly bound
- **10. Priority and Release:** `Should` (`Evaluation / Extended` for catalog exchange `FR-018` and isolation `FR-004`; relies on `MVP` `FR-024` first-join initialization) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-004`, `AC-018`, `AC-024`
- **12. Notes and Assumptions:** Portable `.weft` file export/import (`UC-033`, `UC-034`) provides an offline fallback for initial sharing.

### UC-020: Trigger an on-demand synchronization session

- **1. ID and Name:** `UC-020` — Trigger an on-demand synchronization session
- **2. Goal and Description:** Allow `ACT-1` to explicitly initiate a bidirectional Automerge `sync::State` exchange for a shared document with connected peer `ACT-2`, converging both replicas immediately to identical `current_heads`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` clicks "Sync Now" for an open document with an active peer session (`UC-018`).
- **5. Preconditions:** Both `ACT-1` and `ACT-2` hold replicas of the same `DocumentId`; pending local mutations have been committed (`UC-010`); an active `ACT-4` session connects both peers.
- **6. Main Success Flow:**
  1. `ACT-1` invokes on-demand synchronization for the active document.
  2. `ACT-3` supplies the document's Automerge state and stored per-peer `sync::State`.
  3. `ACT-4` runs iterative `SyncDoc::generate_sync_message` / `receive_sync_message` exchanges between `ACT-1` and `ACT-2` until both sides report no remaining messages and hold identical `current_heads`.
  4. Incoming remote commits merge directly into `ACT-1`'s local Automerge document (without staging branches) while keeping `ACT-1`'s `last_seen_heads` unchanged.
  5. `ACT-3` persists updated Automerge bytes and encoded `sync::State`; `ACT-4` logs safe summary diagnostics (hashes/counts without node text per `NFR-010`); the UI enters `Unreviewed` status if remote commits or multi-author conflicts entered (`UC-025`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Peers already share identical `current_heads`:* One sync-state verification handshake completes immediately with zero new changes and no false unreviewed entries.
  - `7b.` *Connection drops mid-exchange:* Partial Automerge changes and updated `sync::State` persist safely for subsequent resume (`UC-014`).
  - `7c.` *Silent-Merge Study Mode active (`UC-035`):* Convergence and tree projection execute identically while the review digest panel stays hidden.
- **8. Postconditions:** Both peers hold identical Automerge `current_heads`; remote commits are locally persisted and queued for catch-up review relative to `last_seen_heads`.
- **9. Related FR and NFR:** `FR-019`; `NFR-009`, `NFR-010`
- **10. Priority and Release:** `Must` (`MVP` via `FR-019`); `Should` (`Evaluation / Extended` cross-OS interop and diagnostic redaction via `NFR-009`, `NFR-010`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-019`, `AC-041`, `AC-042`
- **12. Notes and Assumptions:** On-demand sync cadence is an explicit `[User decision]` ([[2026-12-09-weft-design]] §5.7) preventing cursor disruption and keeping study comparisons clean.

### UC-021: Converge concurrent plain-text edits across offline replicas

- **1. ID and Name:** `UC-021` — Converge concurrent plain-text edits across offline replicas
- **2. Goal and Description:** Guarantee that concurrent offline plain-text `body` edits (`FR-006`) and concurrent `title` updates (`FR-007`) authored on disconnected replicas converge to identical canonical values across all replicas once synchronized, regardless of message delivery order.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User), `ACT-2` (Collaborating LAN Peer); Supporting: `ACT-5` (Test Harness / Evaluator, verifying convergence invariants headlessly)
- **4. Trigger:** Diverged replicas containing concurrent offline edits to the same node's `body` or `title` merge their Automerge histories (via LAN sync or headless scenario execution).
- **5. Preconditions:** Two or more replicas share a common ancestor document containing live node `N1`, and at least two peers independently mutated `N1.body` and/or `N1.title` while offline.
- **6. Main Success Flow:**
  1. Peers exchange Automerge change histories in arbitrary order (`A -> B` or `B -> A`, including duplicate rounds).
  2. Automerge merges character-level CRDT operations in `N1.body` (`Text`) and resolves concurrent scalar writes on `N1.title` deterministically.
  3. All synchronized replicas reach byte-identical `current_heads`, identical `N1.body` plain text, and identical canonical `N1.title`.
- **7. Alternate and Exception Flows:**
  - `7a.` *Overlapping character insertions/deletions at identical offset:* Automerge `Text` resolves deterministic sequence ordering identically on every replica without diverging text.
  - `7b.` *Concurrent scalar `rename` conflict on `title`:* Automerge deterministic tie-break selects one canonical `title` across all peers while retaining conflicting peer values in change history (`get_at` / `conflicts` inspection).
- **8. Postconditions:** All replicas share identical `current_heads`, `N1.body`, and `N1.title` independent of sync arrival order (`NFR-001`).
- **9. Related FR and NFR:** `FR-021`; `NFR-001`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Approved` (Core Automerge CRDT convergence mandate per `FR-021` and `NFR-001`; operational LAN delivery `UC-020`/`FR-019`, optional conflict review `UC-029`, and headless evaluation harness `UC-036`/`FR-032` carry `Proposed` status and are not required for core convergence)
- **11. Acceptance Criteria:** `AC-021`, `AC-033`
- **12. Notes and Assumptions:** Verified systematically across randomized `proptest` schedules in `weft-eval` (`UC-036`). As an optional `Proposed` tie-in when review digests inspect conflicts, `UC-029` preserves and surfaces both peers' concurrent contributions.

### UC-022: Resolve concurrent move cycles deterministically during projection

- **1. ID and Name:** `UC-022` — Resolve concurrent move cycles deterministically during projection
- **2. Goal and Description:** Break parent-pointer cycles introduced by concurrent offline `move` operations deterministically during tree projection so every converged replica renders an identical, cycle-free tree with zero vanished nodes and flags the conflict for review.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User), `ACT-5` (Test Harness / Evaluator); Supporting: `ACT-2` (Collaborating LAN Peer)
- **4. Trigger:** Merged Automerge `nodes` map state contains a parent-pointer cycle after two or more peers concurrently reparented ancestor/descendant nodes offline (e.g., `ACT-1` moved `X` under `Y` while `ACT-2` moved `Y` under `X`).
- **5. Preconditions:** Two diverged replicas executed conflicting `move` operations (`UC-008`) that individually passed local cycle checks (`FR-009`) and then merged into identical Automerge `current_heads`.
- **6. Main Success Flow:**
  1. `weft-core` runs pure deterministic tree projection over the converged Automerge `nodes` map.
  2. Cycle detection identifies any strongly connected parent loop (such as `X -> Y -> X`).
  3. The deterministic total-order cycle-breaking projection rule (`OQ-01`) selects the winning edge and detaches/breaks the losing cycle edge consistently across all replicas without mutating CRDT history destructively.
  4. All replicas project the exact same acyclic tree with both `X` and `Y` preserved and reachable from root, and the semantic diff layer flags the cyclic move resolution for review (`UC-029`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Three-or-more-node concurrent move cycle (`X -> Y -> Z -> X`):* The total-order tie-breaker resolves the full cycle in deterministic order so zero nodes become detached from root.
  - `7b.` *Cycle combined with concurrent `rename` or `edit`:* Surviving projected nodes preserve all `Text` and `title` updates while retaining cycle-conflict flags.
- **8. Postconditions:** Projected tree contains zero cycles, zero unreachable live nodes, identical structure across all converged replicas, and explicit conflict markers (`NFR-002`).
- **9. Related FR and NFR:** `FR-022`; `NFR-001`, `NFR-002`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-01`)
- **11. Acceptance Criteria:** `AC-022`, `AC-033`, `AC-034`
- **12. Notes and Assumptions:** Exact total-order tie-breaking projection rule vs. Kleppmann undo/redo log ([[Literature-Review]] §4) is resolved via Stage 3 technical spike and ADR (`OQ-01`).

### UC-023: Rescue a concurrently added or moved child under a deleted parent

- **1. ID and Name:** `UC-023` — Rescue a concurrently added or moved child under a deleted parent
- **2. Goal and Description:** Prevent silent loss of concurrent collaborator work when one peer tombstones parent `P` while another peer concurrently adds or moves a live child `C` under `P`, by rescuing `C` deterministically under `P`'s nearest surviving ancestor (or root) and surfacing the conflict in the digest.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User), `ACT-5` (Test Harness / Evaluator); Supporting: `ACT-2` (Collaborating LAN Peer)
- **4. Trigger:** Tree projection encounters a live node (`deleted = false`) whose `parent_id` points to a tombstoned (`deleted = true`) parent node after merging concurrent offline edits.
- **5. Preconditions:** One peer deleted `P` (`UC-007`) while a concurrent peer created `C` (`UC-004`) or moved `M` (`UC-008`) under `P` before synchronizing.
- **6. Main Success Flow:**
  1. `weft-core` evaluates each live node's ancestry during deterministic tree projection (`NFR-002`).
  2. Finding `C` / `M` live (`deleted = false`) beneath tombstoned `P` (`deleted = true`), projection distinguishes concurrently parented children from pre-existing descendants of `P` per `OQ-01`.
  3. Projection hides `P` and `P`'s non-concurrent descendants, while re-parenting `C` / `M` deterministically beneath `P`'s nearest surviving live ancestor (or document root `None` if no live ancestor survives).
  4. Semantic diff emits an explicit delete-vs-child rescue conflict entry in the review digest (`UC-029`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Entire ancestor chain above `P` was also concurrently deleted:* `C` / `M` is rescued directly at the document root (`parent_id = None`).
  - `7b.` *Multiple siblings concurrently added under deleted `P`:* All concurrently added/moved children are rescued in deterministic sibling order beneath the surviving ancestor.
- **8. Postconditions:** Live concurrent child work remains visible and reachable in identical projected positions across all replicas, paired with an explicit review conflict warning (`NFR-002`).
- **9. Related FR and NFR:** `FR-023`; `NFR-001`, `NFR-002`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-01`)
- **11. Acceptance Criteria:** `AC-023`, `AC-033`, `AC-034`
- **12. Notes and Assumptions:** Implements the `[User decision]` in [[2026-12-09-weft-design]] §5.6 balancing nested-page deletion with anti-silent-loss protection.

---

## Domain 4: Review, `last-seen` & Attribution (`UC-024`..`UC-032`)

### UC-024: Attach an optional rationale note to a recent local edit batch

- **1. ID and Name:** `UC-024` — Attach an optional rationale note to a recent local edit batch
- **2. Goal and Description:** Allow `ACT-1` to optionally invoke "Checkpoint / Add rationale note" to attach a brief explicit rationale string explaining a recent batch of local auto-committed edits without interrupting editing flow or forcing mandatory commit prompts.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` selects "Checkpoint / Add rationale note" after completing a logical group of local auto-committed edits (`UC-010`).
- **5. Preconditions:** Local edits have occurred since the previous checkpoint or session start (`FR-011`); local storage managed by `ACT-3` is writable.
- **6. Main Success Flow:**
  1. `ACT-1` opens the optional checkpoint dialog and enters a short rationale note (for example, `"Reorganized architecture sections"`).
  2. `weft-core` flushes any buffered local mutations (`FR-011`) and records the explicit rationale note bound to that recent local commit span (`OQ-02`) tagged with `ACT-1`'s `ActorId`.
  3. `ACT-3` persists the updated Automerge state offline.
  4. When synced later, collaborating peers inspect the rationale note alongside the attributed diff entries (`UC-028`).
- **7. Alternate and Exception Flows:**
  - `7a.` *`ACT-1` never clicks "Checkpoint / Add rationale note":* Auto-committed edits remain fully persisted and sync normally without prompting or blocking; peer digests render `"No rationale note provided"` (`NFR-007`).
  - `7b.` *User cancels checkpoint dialog or submits blank text:* No rationale record is added; local edits remain intact.
- **8. Postconditions:** The explicit rationale note is stored in Automerge history for peer inspection while remaining strictly optional for author workflow.
- **9. Related FR and NFR:** `FR-011`, `FR-026`; `NFR-003`, `NFR-007`
- **10. Priority and Release:** `Should` (`Evaluation / Extended` via `FR-026`; builds on `MVP` auto-commit `FR-011` and `NFR-003`, `NFR-007`) | Status: `Proposed` (`OQ-02`, `OQ-07`)
- **11. Acceptance Criteria:** `AC-011`, `AC-026`, `AC-035`, `AC-039`
- **12. Notes and Assumptions:** Exact Automerge `v0.12.0` checkpoint-batch storage (`[start_heads..end_heads]` record vs. transaction deferral) is resolved in Stage 3 Rationale ADR (`OQ-02`).

### UC-025: View unreviewed remote changes since local `last-seen` checkpoint

- **1. ID and Name:** `UC-025` — View unreviewed remote changes since local `last-seen` checkpoint
- **2. Goal and Description:** Allow `ACT-1` to open the catch-up review digest anchored to a locked snapshot `target_heads`, displaying remote peer changes (and multi-author concurrent conflicts) occurring since local `last_seen_heads` while filtering out solo self-authored local commits.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` opens the review digest panel after synchronization (`UC-020`) or upon reopening a document with unreviewed changes (`UC-002`, `UC-011`).
- **5. Preconditions:** An open document exists locally with persisted `last_seen_heads` (`ACT-3`); Silent-Merge Study Mode (`UC-035`) is off.
- **6. Main Success Flow:**
  1. `weft-core` reads local `last_seen_heads` from `ACT-3` and pins the digest view to `target_heads = current_heads`.
  2. `weft-core` projects trees at `last_seen_heads` and `target_heads`, walks `get_changes` across the delta, and excludes nodes modified solely by `ACT-1`'s own local commits (`FR-025`).
  3. Any node touched solely by remote peers, or concurrently modified by both `ACT-1` and a remote peer, enters the semantic diff digest (`FR-027`).
  4. The UI displays the categorized unreviewed change list alongside the `target_heads` indicator and "Mark reviewed" control (`UC-031`).
- **7. Alternate and Exception Flows:**
  - `7a.` *`last_seen_heads` equals `target_heads` or only solo local edits exist:* The review panel renders an explicit caught-up state (zero unreviewed remote entries) while preserving on-demand access to full prior document history (`FR-024`).
  - `7b.` *First-join document pull (`UC-019`):* Because `last_seen_heads` initialized to fetched `current_heads`, the digest opens with zero false historical unread entries.
- **8. Postconditions:** `ACT-1` sees an accurate catch-up digest locked to `target_heads`; `last_seen_heads` remains unchanged until `UC-031` is invoked.
- **9. Related FR and NFR:** `FR-024`, `FR-025`, `FR-027`; `NFR-003`, `NFR-012`
- **10. Priority and Release:** `Must` (`MVP`; comparative usability evaluation `NFR-012` is `Evaluation / Extended`) | Status: `Proposed` (`OQ-07`, `OQ-08`)
- **11. Acceptance Criteria:** `AC-024`, `AC-025`, `AC-027`, `AC-035`, `AC-044`
- **12. Notes and Assumptions:** Keeps `last_seen_heads` strictly outside shared Automerge CRDT state (`FR-012`) so one reviewer's progress never affects collaborators.

### UC-026: Inspect semantic diff details for add, delete, rename, edit, and move

- **1. ID and Name:** `UC-026` — Inspect semantic diff details for add, delete, rename, edit, and move
- **2. Goal and Description:** Allow `ACT-1` to inspect node-level semantic diff classifications (`add`, `delete`, `rename`, `edit`, `move`) and concrete detail previews (old/new titles, plain-text diffs, move paths) between `last_seen_heads` and `target_heads`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` views or expands entries in the open review digest (`UC-025`).
- **5. Preconditions:** An unreviewed digest is open (`UC-025`) with at least one classified change between `last_seen_heads` and `target_heads`.
- **6. Main Success Flow:**
  1. `weft-core` aligns nodes between the projected trees at `last_seen_heads` and `target_heads` using immutable `NodeId`.
  2. Each changed node is classified accurately as `add` (new live node), `delete` (newly tombstoned node), `rename` (changed `title` showing old and new title), `edit` (changed `body` showing plain-text diff excerpt), and/or `move` (changed parent/position).
  3. `ACT-1` expands a digest entry to read the semantic details directly within the review panel.
- **7. Alternate and Exception Flows:**
  - `7a.` *Node both moved and edited (`move + edit`):* `weft-core` preserves `NodeId` continuity rather than misreporting `delete + add`, showing both the `move` and plain-text `edit` details (`UC-029`).
  - `7b.` *Large text edit inside `body`:* The review card renders a concise contextual plain-text diff excerpt with option to expand or jump to the node (`UC-030`).
- **8. Postconditions:** `ACT-1` identifies *what* changed structurally and textually per affected `NodeId` (`NFR-006`).
- **9. Related FR and NFR:** `FR-027`; `NFR-003`, `NFR-006`, `NFR-012`
- **10. Priority and Release:** `Must` (`MVP`; comparative study measurement `NFR-012` is `Evaluation / Extended`) | Status: `Proposed` (`OQ-08`)
- **11. Acceptance Criteria:** `AC-027`, `AC-035`, `AC-038`, `AC-044`
- **12. Notes and Assumptions:** Semantic diff accuracy (`precision`, `recall`, `F1`) is benchmarked against labeled corpora in `UC-036`.

### UC-027: Inspect old and new tree paths for a moved node

- **1. ID and Name:** `UC-027` — Inspect old and new tree paths for a moved node
- **2. Goal and Description:** Allow `ACT-1` to examine both the prior ancestor path (at `last_seen_heads`) and new ancestor path (at `target_heads`) for any `move` digest entry so relocation context is immediately clear.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` inspects a `move` entry in the open review digest (`UC-025`, `UC-026`).
- **5. Preconditions:** A live or moved node exists in both `last_seen_heads` and `target_heads` with differing projected parent or sibling placement.
- **6. Main Success Flow:**
  1. `weft-core` resolves the node's full ancestor breadcrumb at `last_seen_heads` (for example, `"Section A / Sub 1"`).
  2. `weft-core` resolves the node's full ancestor breadcrumb at `target_heads` (for example, `"Section B"`).
  3. The digest entry renders both prior and destination paths clearly alongside any sibling reorder note and preserves `NodeId` identity.
- **7. Alternate and Exception Flows:**
  - `7a.` *Ancestor node along old or new path was itself renamed in the same interval:* Breadcrumbs label old path using `last_seen_heads` titles and new path using `target_heads` titles accurately.
  - `7b.` *Move resulted from deterministic cycle breaking (`UC-022`) or delete-vs-child rescue (`UC-023`):* The path display pairs with an explicit conflict badge explaining the deterministic re-parenting (`UC-029`).
- **8. Postconditions:** `ACT-1` understands *where* the moved subtree originated and *where* it now resides without searching the entire document tree manually.
- **9. Related FR and NFR:** `FR-027`; `NFR-003`, `NFR-006`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-08`)
- **11. Acceptance Criteria:** `AC-027`, `AC-035`, `AC-038`
- **12. Notes and Assumptions:** Directly addresses the move-blindness gap identified in [[Related-Systems-Review]] §4 (`SRC-10`).

### UC-028: Inspect author attribution and optional rationale note

- **1. ID and Name:** `UC-028` — Inspect author attribution and optional rationale note
- **2. Goal and Description:** Allow `ACT-1` to inspect *who* authored each change in the digest and read any explicit rationale note recorded by that author—or an explicit `"No rationale note provided"` indicator—with honest handling of missing or duplicate names.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer, as remote contributor)
- **4. Trigger:** `ACT-1` inspects attribution details on an entry in the review digest (`UC-025`).
- **5. Preconditions:** An open review digest contains one or more entries derived from Automerge change history (`get_changes`).
- **6. Main Success Flow:**
  1. `weft-core` extracts all `ActorId`s touching each changed `NodeId` across `[last_seen_heads..target_heads]` and looks up `display_name` in the in-document `actors` directory (`FR-015`).
  2. `weft-core` retrieves any explicit author rationale note recorded for those commits (`UC-024`, `FR-026`).
  3. The digest displays contributor `display_name` (disambiguated with short `ActorId` suffix if multiple peers share a name), timestamp metadata, and the recorded rationale note.
- **7. Alternate and Exception Flows:**
  - `7a.` *No rationale note was recorded for the commit:* The digest explicitly renders `"No rationale note provided"` rather than fabricating or guessing author intent (`NFR-007`).
  - `7b.` *`ActorId` missing from the in-document `actors` map:* The UI explicitly displays `Unknown actor (<short-id>)`.
  - `7c.` *Duplicate `display_name` across two distinct `ActorId`s (e.g., two `"Sam"` peers):* Both contributors render with distinct short `ActorId` suffixes (`FR-028`).
- **8. Postconditions:** `ACT-1` inspects truthful contributor attribution and explicit rationale availability without fabricated intent or silent identity merging (`NFR-007`).
- **9. Related FR and NFR:** `FR-015`, `FR-026`, `FR-028`; `NFR-003`, `NFR-007`, `NFR-012`
- **10. Priority and Release:** `Must` (`MVP` via `FR-015`, `FR-028`, `NFR-007`; optional rationale creation `FR-026` and usability study `NFR-012` are `Evaluation / Extended`) | Status: `Proposed` (`OQ-07`, `OQ-02`)
- **11. Acceptance Criteria:** `AC-015`, `AC-026`, `AC-028`, `AC-035`, `AC-039`, `AC-044`
- **12. Notes and Assumptions:** Attribution honesty reflects unauthenticated LAN trust boundaries documented in [[Stakeholders-and-Actors]] §4 and `ASM-02`.

### UC-029: Inspect compound or multi-author conflicting changes on a node

- **1. ID and Name:** `UC-029` — Inspect compound or multi-author conflicting changes on a node
- **2. Goal and Description:** Surface all contributing semantic operation facets, all contributing authors, and explicit conflict flags whenever a single node undergoes compound operations or multi-author concurrent conflicts within a review interval.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer)
- **4. Trigger:** `ACT-1` inspects a digest entry where multiple operations or multiple authors modified the same `NodeId` between `last_seen_heads` and `target_heads` (including local+remote concurrency, `rename + move`, cyclic moves, or delete-vs-child rescues).
- **5. Preconditions:** The review window `[last_seen_heads..target_heads]` contains compound changes or concurrent multi-author collisions on at least one `NodeId`.
- **6. Main Success Flow:**
  1. `weft-core` aggregates all structural and content deltas per `NodeId` (`OQ-08`) rather than dropping secondary operations under a single arbitrary label.
  2. When both `ACT-1` and `ACT-2` (or multiple peers) touched the node, or when projection resolved a move cycle (`UC-022`) or delete-vs-child rescue (`UC-023`), `weft-core` attaches an explicit compound/conflict flag and lists every author and facet.
  3. `ACT-1` opens the flagged entry to review each operation facet, each contributor's attribution/rationale (`UC-028`), and the converged resulting state.
- **7. Alternate and Exception Flows:**
  - `7a.` *Delete-vs-child rescue conflict (`FR-023`):* The entry flags the tombstoned parent deletion alongside the rescued child link and survivor destination.
  - `7b.` *Concurrent `edit` + `delete` on same node:* Both the remote/local `edit` facet and the `delete` tombstone remain visible via preserved tombstoned content (`UC-030`).
- **8. Postconditions:** `ACT-1` sees un-flattened compound facets and multi-author conflicts transparently (`NFR-006`, `NFR-007`).
- **9. Related FR and NFR:** `FR-023`, `FR-025`, `FR-028`; `NFR-003`, `NFR-006`, `NFR-007`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-01`, `OQ-07`, `OQ-08`)
- **11. Acceptance Criteria:** `AC-023`, `AC-025`, `AC-028`, `AC-035`, `AC-038`, `AC-039`
- **12. Notes and Assumptions:** Compound facet aggregation and ground-truth multi-label scoring rules are finalized in Stage 3 Semantic Diff ADR (`OQ-08`).

### UC-030: Navigate from a digest entry to the affected node or tombstoned context

- **1. ID and Name:** `UC-030` — Navigate from a digest entry to the affected node or tombstoned context
- **2. Goal and Description:** Allow `ACT-1` to click any change entry in the review digest to jump directly to that node inside the live tree editor, or open a preserved read-only inspection view when the target node has been tombstoned.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: None
- **4. Trigger:** `ACT-1` chooses **Go to section** or **Inspect deleted section** in an opened digest entry or its menu (`UC-025`). Opening the entry alone only shows its details (`2026-12-22`).
- **5. Preconditions:** A review digest entry exists targeting a `NodeId` present in the document's live or tombstoned `nodes` map.
- **6. Main Success Flow:**
  1. `ACT-1` chooses **Go to section** on an entry referencing a live node (`deleted = false`).
  2. The desktop UI automatically expands any collapsed ancestor branches along the node's current path (`FR-029`).
  3. The tree focuses and scrolls to the node and opens its `title` and `body` in the editor pane, with new text, changed formatting, places where text was removed, a new title and a new parent marked, and a key to the marks at the foot of the pane (`FR-048`).
  4. `ACT-1` hides the marks with `Esc` or the key's button; writing, leaving the section or marking the changes reviewed also puts them away.
- **7. Alternate and Exception Flows:**
  - `7a.` *Target node is tombstoned (`deleted = true`):* Because deleted nodes are omitted from the live tree (`FR-008`), clicking the entry opens a dedicated read-only tombstone inspection view displaying preserved pre-deletion `title`, `body`, prior ancestor path, and deletion attribution without failing on missing live tree state.
  - `7b.` *Live node moved since `last_seen_heads`:* Navigation expands and focuses the node at its current projected path while keeping the old-vs-new path comparison visible (`UC-027`).
  - `7c.` *The section changed again since the digest was computed:* Its text is shown without marks, since they would be in the wrong places.
- **8. Postconditions:** `ACT-1` lands directly on the affected live node or inspects the preserved pre-deletion state of a tombstoned node.
- **9. Related FR and NFR:** `FR-029`, `FR-048`; `NFR-003`, `NFR-008`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`FR-029` depends on `FR-027` and `OQ-08`)
- **11. Acceptance Criteria:** `AC-029`, `AC-035`, `AC-066`
- **12. Notes and Assumptions:** Preserves reviewability of deletions without forcing awkward ghost nodes into the main editing tree ([[2026-12-09-weft-design]] §5.6).

### UC-031: Mark reviewed changes to advance local `last-seen` to the reviewed snapshot

- **1. ID and Name:** `UC-031` — Mark reviewed changes to advance local `last-seen` to the reviewed snapshot
- **2. Goal and Description:** Allow `ACT-1` to explicitly acknowledge the currently inspected review digest by clicking "Mark reviewed", advancing local external `last_seen_heads` solely to the digest's pinned `target_heads` snapshot.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` finishes inspecting the open review digest and activates the "Mark reviewed" action.
- **5. Preconditions:** A review digest is open and pinned to `target_heads` (`UC-025`), with `last_seen_heads != target_heads`.
- **6. Main Success Flow:**
  1. `ACT-1` clicks "Mark reviewed" in the review digest header.
  2. `weft-core` updates local `last_seen_heads` exclusively to the open digest's `target_heads` for `(DocumentId, LocalUserId)`.
  3. `ACT-3` persists the updated `last_seen_heads` locally outside the shared Automerge document without network traffic (`FR-012`).
  4. Provided `current_heads == target_heads`, the unreviewed digest clears and the document transitions from `Unreviewed` to `Reviewed` state ([[2026-12-09-weft-design]] §5.3).
- **7. Alternate and Exception Flows:**
  - `7a.` *Newer remote commits arrived during review (`current_heads != target_heads`):* Local `last_seen_heads` advances only to `target_heads` and immediately surfaces `[target_heads..current_heads]` as unreviewed (`UC-032`).
  - `7b.` *Storage write error when persisting `last_seen_heads`:* `ACT-3` aborts atomically, leaves prior `last_seen_heads` intact, and surfaces a diagnostic (`UC-015`).
- **8. Postconditions:** Local `last_seen_heads` equals `target_heads` in external local persistence (`ACT-3`); shared Automerge CRDT state and collaborator checkpoints remain untouched.
- **9. Related FR and NFR:** `FR-024`, `FR-030`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`OQ-03`)
- **11. Acceptance Criteria:** `AC-024`, `AC-030`, `AC-035`
- **12. Notes and Assumptions:** Explicit user action is mandatory; `last_seen_heads` never advances automatically during sync or restart (`FR-024`).

### UC-032: Preserve mid-review newly arrived changes as unreviewed after advancing `last-seen`

- **1. ID and Name:** `UC-032` — Preserve mid-review newly arrived changes as unreviewed after advancing `last-seen`
- **2. Goal and Description:** Guarantee that if remote commits arrive via sync while `ACT-1` is actively reviewing an earlier snapshot `target_heads = H1`, clicking "Mark reviewed" advances `last_seen_heads` only to `H1` so newer commits `[H1..H2]` are never silently skipped.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` invokes "Mark reviewed" on an open digest locked to `H1` after a mid-review sync brought `current_heads` to `H2` (`H2 != H1`).
- **5. Preconditions:** Digest opened with `last_seen_heads = H0` and locked `target_heads = H1`; prior to "Mark reviewed", another sync (`UC-020`) via `ACT-4` merged new commits from `ACT-2` advancing `current_heads` to `H2`.
- **6. Main Success Flow:**
  1. While `ACT-1` inspects the `H1` digest, the new sync leaves the open digest pinned to `H1` (while optionally notifying that newer changes `H2` are queued).
  2. `ACT-1` clicks "Mark reviewed" on the `H1` digest.
  3. `weft-core` advances local `last_seen_heads` strictly to `H1` (never blindly to `current_heads = H2`).
  4. `ACT-3` persists `last_seen_heads = H1` atomically.
  5. The UI immediately recalculates the unreviewed range `[H1..H2]` and keeps the newly arrived remote changes flagged as `Unreviewed` in the next digest (`UC-025`).
- **7. Alternate and Exception Flows:**
  - `7a.` *No newer changes arrived during review (`H2 == H1`):* Collapses cleanly into standard completion (`UC-031`) with zero remaining unreviewed entries.
  - `7b.` *Only self-authored local commits occurred between `H1` and `H2`:* Solo self-edits are excluded from the new backlog (`FR-025`), unless concurrently touched by `ACT-2`.
- **8. Postconditions:** Changes in `[H0..H1]` are cleared as reviewed; every remote change in `[H1..H2]` remains unreviewed and inspectable without silent omission.
- **9. Related FR and NFR:** `FR-030`; `NFR-003`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed` (`FR-030` depends on `FR-024`, `FR-027`, `FR-028`)
- **11. Acceptance Criteria:** `AC-030`, `AC-035`
- **12. Notes and Assumptions:** Protects catch-up integrity against race conditions between review completion and concurrent synchronization ([[2026-12-09-weft-design]] §5.3).

---

## Domain 5: Data Portability & Evaluation Support (`UC-033`..`UC-036`)

### UC-033: Export a local document to a portable `.weft` backup file

- **1. ID and Name:** `UC-033` — Export a local document to a portable `.weft` backup file
- **2. Goal and Description:** Allow `ACT-1` to export an entire workspace document (including Automerge binary history and document metadata) to a self-contained `.weft` local archive for offline backup or peer exchange outside LAN discovery.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` invokes "Export `.weft` Backup" on an open or workspace-listed document and picks a destination file path.
- **5. Preconditions:** The target document exists in the local workspace; destination directory is writable by `ACT-3`.
- **6. Main Success Flow:**
  1. `ACT-1` chooses "Export `.weft`" and specifies an output path.
  2. `weft-core` flushes pending auto-committed edits (`FR-011`) and serializes the Automerge document state and package metadata into a portable `.weft` payload.
  3. `ACT-3` writes the `.weft` file atomically to the user-chosen local path without network calls.
  4. The UI confirms export completion while leaving the live workspace document unchanged.
- **7. Alternate and Exception Flows:**
  - `7a.` *Destination write fails (permission denied or disk full):* `ACT-3` aborts cleanly without partial corrupt `.weft` output and reports a clear diagnostic (`UC-015`).
  - `7b.` *User cancels native save dialog:* No file is written.
- **8. Postconditions:** A valid, self-contained `.weft` archive resides at the chosen path capable of faithful restoration (`UC-034`).
- **9. Related FR and NFR:** `FR-031`; NFR: None directly bound
- **10. Priority and Release:** `Should` (`Evaluation / Extended`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-031`
- **12. Notes and Assumptions:** Operates locally without network dependency (`FR-012`), serving both local-first user data portability (`[SRC-01]`) and offline document handoff when LAN pairing is impractical ([[2026-12-09-weft-design]] §5.2).

### UC-034: Import or restore a document from a local `.weft` backup file

- **1. ID and Name:** `UC-034` — Import or restore a document from a local `.weft` backup file
- **2. Goal and Description:** Allow `ACT-1` to load a `.weft` archive file into the local workspace, restoring the exact Automerge `current_heads`, history, and projected tree while isolating its workspace entry and initializing local `last_seen_heads`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` invokes "Import `.weft` Backup" and selects an existing `.weft` file from local storage.
- **5. Preconditions:** A valid `.weft` archive exists on local storage (`UC-033`); workspace storage managed by `ACT-3` is writable.
- **6. Main Success Flow:**
  1. `ACT-1` selects the `.weft` file to import.
  2. `weft-core` parses and validates the archive integrity and Automerge binary state.
  3. `ACT-3` persists the imported document isolated by `DocumentId` in the workspace (matching `UC-002`) and initializes local `last_seen_heads` appropriately (for first-time import, matching `current_heads` as in `UC-019`, while preserving full document history).
  4. The UI opens the restored document with identical Automerge heads and projected tree state.
- **7. Alternate and Exception Flows:**
  - `7a.` *Malformed or incompatible `.weft` archive:* `weft-core` rejects the file prior to mutating workspace state and displays a clear format validation error (`UC-015`).
  - `7b.` *Document with matching `DocumentId` already exists in workspace:* The system avoids silently overwriting existing local changes and prompts `ACT-1` to merge via Automerge convergence or cancel import.
- **8. Postconditions:** Imported document reproduces exact Automerge heads and tree projection cleanly inside the local workspace.
- **9. Related FR and NFR:** `FR-031`; NFR: None directly bound
- **10. Priority and Release:** `Should` (`Evaluation / Extended`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-031`
- **12. Notes and Assumptions:** Enables cross-device offline backup restoration and zero-network study fixture provisioning.

### UC-035: Toggle Silent-Merge Study Mode for controlled usability evaluation

- **1. ID and Name:** `UC-035` — Toggle Silent-Merge Study Mode for controlled usability evaluation
- **2. Goal and Description:** Allow `ACT-1` (or study operator configuring an evaluation session under `ACT-5` protocol) to switch between Weft Review Mode and Silent-Merge Mode—hiding the semantic review digest panel while retaining identical tree editing and on-demand LAN sync—for controlled within-subjects comparison (`OBJ-6`).
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User / Usability Study Participant); Supporting: `ACT-5` (Test Harness / Evaluator, study protocol runner)
- **4. Trigger:** `ACT-1` (or study facilitator configuring the condition) toggles "Silent-Merge Study Mode" in the desktop settings/study control.
- **5. Preconditions:** Desktop client is running; if executing human-subject trials (`NFR-012`), written institutional/supervisor ethics approval and participant consent (`OQ-05`) are satisfied prior to recruitment/session logging.
- **6. Main Success Flow:**
  1. Silent-Merge Study Mode is toggled `On` for Condition B (conventional baseline).
  2. The desktop UI hides the semantic review digest panel, unreviewed badges, and "Mark reviewed" affordances.
  3. `ACT-1` performs the exact same tree editing (`UC-003`..`UC-009`) and on-demand LAN synchronization (`UC-020`) workflow, causing peer updates to merge silently into the document tree just like conventional sync.
  4. For Condition A (treatment), toggling Silent-Merge Study Mode `Off` restores the review digest panel (`UC-025`..`UC-032`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Ethics approval (`OQ-05`) not yet obtained:* The UI toggle remains testable as a software/demo feature in `FR-031`, while human-subject data collection under `NFR-012` stays strictly gated until `OQ-05` clearance is obtained.
- **8. Postconditions:** Desktop UI cleanly switches between Review Mode and Silent-Merge Mode without visual or editor confounding ([[2026-12-09-weft-design]] §5.9).
- **9. Related FR and NFR:** `FR-031`; `NFR-012`
- **10. Priority and Release:** `Should` (`Evaluation / Extended` UI toggle via `FR-031`) and `Must` (`Evaluation / Extended` study support via `NFR-012`, ethics-gated on `OQ-05`) | Status: `Proposed` (`OQ-05`)
- **11. Acceptance Criteria:** `AC-031`, `AC-044`
- **12. Notes and Assumptions:** Isolating the review layer within one identical application eliminates tool-switching confounding (`ASM-04`).

### UC-036: Execute reproducible convergence, benchmark, and diff-accuracy suites

- **1. ID and Name:** `UC-036` — Execute reproducible convergence, benchmark, and diff-accuracy suites
- **2. Goal and Description:** Allow `ACT-5` (`weft-eval`) to run automated headless suites verifying CRDT convergence, tree structural invariants, graduated performance benchmarks (`50`/`500`/`2,000` nodes × `100`/`1,000`/`10,000` changes), and semantic diff precision/recall/F1 without compiling or launching Tauri UI layers.
- **3. Primary and Supporting Actors:** Primary: `ACT-5` (Test Harness / Evaluator); Supporting: None (exercises `weft-core` headlessly against simulated multi-replica peer scenarios)
- **4. Trigger:** `ACT-5` (developer or CI runner) invokes `cargo test -p weft-eval` and `cargo bench -p weft-eval` with locked dependencies and optional fixed RNG seeds.
- **5. Preconditions:** Rust workspace compiles `weft-core` and `weft-eval` with zero Tauri/UI crate dependencies (`NFR-008`) and pinned `Cargo.lock` / `pnpm-lock.yaml` (`NFR-011`).
- **6. Main Success Flow:**
  1. `ACT-5` checks `cargo tree -p weft-core` to confirm zero Tauri/webview dependencies (`NFR-008`).
  2. `ACT-5` executes `proptest` randomized offline multi-replica schedules (`add`, `edit`, `rename`, `delete`, `move`) under permuted sync topologies, asserting byte-identical convergence (`NFR-001`) and tree structural invariants (`NFR-002`).
  3. `ACT-5` runs `criterion` benchmarks across the 3×3 graduated node/change workload matrix (`50`/`500`/`2,000` nodes × `100`/`1,000`/`10,000` changes), recording sync time, diff time, peak RSS memory, and serialized byte growth (`NFR-005`).
  4. `ACT-5` scores the semantic diff engine against labeled ground-truth corpora (including compound `move + edit`, `move + rename`, cyclic moves, and delete-vs-child rescues), outputting per-class and aggregate precision, recall, F1, and conflict-detection accuracy (`NFR-006`).
  5. Every output artifact records deterministic RNG seeds, OS, CPU, Rust, and Automerge version metadata (`NFR-011`).
- **7. Alternate and Exception Flows:**
  - `7a.` *`proptest` discovers a convergence or tree-invariant counterexample:* `weft-eval` shrinks the failing operation trace and prints the exact fixed RNG seed for deterministic replay (`NFR-011`).
  - `7b.` *Ground-truth diff encounters compound ambiguity (`OQ-08`):* Scoring reports explicit multi-label precision/recall/F1 breakdown rather than hiding compound cases.
- **8. Postconditions:** Reproducible verification evidence (`OBJ-5`) is generated headlessly with zero arbitrary unverified numeric thresholds (`NFR-005`).
- **9. Related FR and NFR:** `FR-032`; `NFR-001`, `NFR-002`, `NFR-005`, `NFR-006`, `NFR-008`, `NFR-011`
- **10. Priority and Release:** `Must` (`Evaluation / Extended` for full `weft-eval` suite execution `FR-032`/`NFR-005`; continuously verifies `MVP` core invariants `NFR-001`, `NFR-002`, `NFR-006`, `NFR-008`, `NFR-011`) | Status: `Proposed` (`FR-032`, `NFR-005`, `NFR-006`, `NFR-011` depend on `OQ-06`, `OQ-08`)
- **11. Acceptance Criteria:** `AC-032`, `AC-033`, `AC-034`, `AC-037`, `AC-038`, `AC-040`, `AC-043`
- **12. Notes and Assumptions:** Directly enforces `OBJ-2` core/UI separation and `OBJ-5` empirical evaluation rigor without fabricating baseline targets ([[2026-12-09-weft-design]] §6).

---

## Domain 6: Document Lifecycle Maintenance (`UC-037`..`UC-039`)

### UC-037: Rename a document

- **1. ID and Name:** `UC-037` — Rename a document
- **2. Goal and Description:** Allow `ACT-1` to change a document's shared title so every replica shows the new name after sync, with the change attributed to `ACT-1`.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` chooses `Rename…` on a document row (right-click or `⋯` menu) or presses `F2` on a focused document row.
- **5. Preconditions:** The document exists locally; a local profile (`display_name` + `ActorId`) is configured (`UC-016`).
- **6. Main Success Flow:**
  1. The row turns into an inline title field holding the current title, fully selected.
  2. `ACT-1` types a new title and presses `Enter`.
  3. `weft-core` trims the title, commits any pending debounced edits, writes `root.title` as a change by the local `ActorId`, and `ACT-3` persists `doc.automerge` atomically.
  4. The document list, title bar and LAN Sync shared list show the new title; the next sync carries it to peers.
- **7. Alternate and Exception Flows:**
  - `7a.` *Blank title:* The field shows "Title can't be blank" and stays open; nothing is written.
  - `7b.` *Unchanged title or `Escape`:* The field closes; nothing is written.
  - `7c.` *Concurrent rename by a peer:* After sync both replicas converge to the same last-writer-wins title (`FR-021`); the other member sees the rename in review (`UC-038`).
- **8. Postconditions:** The document's shared title is the new value on this replica and is attributed to `ACT-1`.
- **9. Related FR and NFR:** `FR-033`; `NFR-001`, `NFR-007`, `NFR-010`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-045`
- **12. Notes and Assumptions:** The rename is never a local-only label ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §1).

### UC-038: Review a peer's document rename

- **1. ID and Name:** `UC-038` — Review a peer's document rename
- **2. Goal and Description:** Allow `ACT-1` in `Review` mode to see that a collaborator renamed a document, who did it, and any rationale note, before marking it reviewed.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** After an on-demand sync (`UC-020`), `ACT-1` opens the review digest of a document whose title a peer changed.
- **5. Preconditions:** `ACT-1` has a `last_seen_heads` frontier for the document from before the rename; `StudyMode` is `Review`.
- **6. Main Success Flow:**
  1. The document shows as `Unreviewed`, with the rename counted.
  2. The review panel shows a document-level card: old title, new title, the renaming author, and the rationale note or `"No rationale note provided"`.
  3. `ACT-1` chooses "Mark reviewed"; `last_seen_heads` advances to the digest snapshot (`UC-031`) and the card is gone from the next digest.
- **7. Alternate and Exception Flows:**
  - `7a.` *Concurrent renames:* The card lists every renaming author and is flagged as a conflict; the title shown is the converged winner.
  - `7b.` *Only `ACT-1` renamed it:* No card appears (`FR-025`).
  - `7c.` *`SilentMerge`:* The review panel and badges are hidden; the new title simply appears (`UC-035`).
- **8. Postconditions:** The rename has been surfaced and acknowledged without fabricated authorship or intent.
- **9. Related FR and NFR:** `FR-033`, `FR-025`, `FR-028`, `FR-030`; `NFR-006`, `NFR-007`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-046`
- **12. Notes and Assumptions:** The entry is document-level and separate from section entries ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §2).

### UC-039: Delete a document from this computer

- **1. ID and Name:** `UC-039` — Delete a document from this computer
- **2. Goal and Description:** Allow `ACT-1` to remove a document from the local workspace without affecting collaborators' copies.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport)
- **4. Trigger:** `ACT-1` chooses `Delete…` on a document row (right-click or `⋯` menu) or presses `Delete` on a focused document row.
- **5. Preconditions:** The document exists locally.
- **6. Main Success Flow:**
  1. A confirmation dialog names the document and states that it is removed from this computer only, peers keep their copies, and it can't be undone; it offers "Export to .weft".
  2. `ACT-1` rests on the confirming button until it is full, one second, and presses it (`2026-12-22`).
  3. `weft-core` stops sharing the document in the LAN session (`ACT-4` refuses later inbound requests for it), commits any pending edits, and `ACT-3` removes `doc.automerge`, `last_seen.json` and every `sync_states/*.bin` through an atomic directory rename followed by removal.
  4. The document leaves the list; if it was open, the next document in the list opens, or the home page shows when none remain.
- **7. Alternate and Exception Flows:**
  - `7a.` *Export first:* `ACT-1` exports a `.weft` backup (`UC-033`), then confirms or cancels.
  - `7b.` *Cancel or `Escape`, or a press before the button is full:* Nothing changes; after cancelling, focus returns to the row.
  - `7c.` *Storage error before the rename:* An error is shown and the document stays fully present.
  - `7d.` *Later sync from a peer that still shares it:* Choosing Sync on it in the peer's catalog re-downloads it as a fresh join (`UC-019`). The peer may be behind; the document still syncs with everyone afterwards (`2026-12-22`).
- **8. Postconditions:** No file of the document remains in the local workspace; collaborators are unaffected.
- **9. Related FR and NFR:** `FR-034`; `NFR-004`, `NFR-010`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-047`
- **12. Notes and Assumptions:** No deletion list is kept ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §5).

---

## Domain 7: Rich Section Text (`UC-040`..`UC-042`)

### UC-040: Format text in a section body

- **1. ID and Name:** `UC-040` — Format text in a section body
- **2. Goal and Description:** Allow `ACT-1` to give a section body structure and emphasis (headings, bulleted and numbered lists with nesting, quotes, tables with header and data cells, bold, italic, strikethrough, inline code) that every collaborator sees after sync.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` uses the format toolbar (including **Insert table**, **Add row below**, **Add column after**, and **Delete table**), a keyboard shortcut (for example `Mod+B`, `Mod+Alt+2`, `Mod+Shift+8`) or a typing shortcut (for example `## ` or `- ` at the start of a line) in the body editor.
- **5. Preconditions:** A live node is selected (`UC-003`); a local profile is configured (`UC-016`).
- **6. Main Success Flow:**
  1. The editor applies the format to the selection or the current block and shows it immediately.
  2. The frontend sends the body as a block list; `weft-core` validates it and writes it with `update_spans`, converting a plain body to a formatted one on its first formatting (`FR-035`).
  3. The change joins the debounced auto-commit (`UC-010`) and `ACT-3` persists it.
  4. After sync, peers see the same formatting; concurrent formatting and text edits converge (`UC-021`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Formatting removed again:* The body stays in the formatted representation, holding plain paragraphs.
  - `7b.` *Undo:* `Mod+Z` reverts the format in the editor and the reverted block list is written like any edit.
  - `7c.` *Body never formatted:* Typing alone keeps the body plain; no formatting operation is written.
- **8. Postconditions:** The node's `body` holds the formatting as Automerge marks and block markers, attributed to `ACT-1`.
- **9. Related FR and NFR:** `FR-035`, `FR-006`, `FR-011`; `NFR-001`, `NFR-003`, `NFR-010`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-048`, `AC-049`
- **12. Notes and Assumptions:** Storage and the plain-until-formatted rule are in [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §2–§3. **Newly added (`2026-12-26`):** Table support (`table`, `table-row`, `table-cell`, `table-header` containers with `row_start` and `cell_start` boundary flags) was added so tables in section bodies persist, sync, and converge natively in Automerge.

### UC-041: Add, edit, or open a link in a section body

- **1. ID and Name:** `UC-041` — Add, edit, or open a link in a section body
- **2. Goal and Description:** Allow `ACT-1` to link text to a web page or an email address and to open that link in the system browser without the app navigating away.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** `ACT-1` selects text and presses `Mod+K` or the toolbar's Link button; or Ctrl+clicks (Cmd+clicks on macOS) an existing link.
- **5. Preconditions:** A live node is selected (`UC-003`).
- **6. Main Success Flow:**
  1. A link field opens, holding the current target if the selection is already linked.
  2. `ACT-1` enters an `http`, `https` or `mailto` address and confirms; the text becomes a link (`FR-035`).
  3. Later, Ctrl+click (or the field's Open button) opens the target in the system browser; a plain click only places the caret.
- **7. Alternate and Exception Flows:**
  - `7a.` *Other scheme or malformed address:* The field explains which addresses are allowed and nothing is written; `weft-core` rejects the same input if it ever arrives.
  - `7b.` *Remove link:* The field's Remove button unlinks the text and keeps it.
  - `7c.` *Browser preview:* Without the desktop shell the link opens in a new browser tab with `noopener`.
- **8. Postconditions:** The link is stored as an Automerge `link` mark on the text; the app window never navigates.
- **9. Related FR and NFR:** `FR-035`; `NFR-010`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-050`
- **12. Notes and Assumptions:** The opener capability allows only `http`, `https` and `mailto` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §6).

### UC-042: Review a peer's formatting change

- **1. ID and Name:** `UC-042` — Review a peer's formatting change
- **2. Goal and Description:** Allow `ACT-1` in `Review` mode to see that a collaborator changed a section's formatting, who did it and any rationale note, alongside any text change in the same section.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Persistence Subsystem)
- **4. Trigger:** After an on-demand sync (`UC-020`), `ACT-1` opens the review digest of a document in which a peer formatted a section.
- **5. Preconditions:** `ACT-1` has a `last_seen_heads` frontier from before the change; `StudyMode` is `Review`.
- **6. Main Success Flow:**
  1. The section has an `edit` entry attributed to the peer, labelled "Formatting changed" (`FR-036`).
  2. The card shows plain-text excerpts (identical when only formatting changed), each formatting change in words with the text it applies to, the author, and the rationale note or `"No rationale note provided"`.
  3. `ACT-1` goes to the section (`UC-030`), where the reformatted text is marked, then chooses "Mark reviewed" (`UC-031`).
- **7. Alternate and Exception Flows:**
  - `7a.` *Text and formatting changed:* One `edit` entry shows the text excerpts and the "Formatting changed" label.
  - `7b.` *Only new formatted text was typed, or formatted text was deleted:* A plain `edit` entry without the label.
  - `7c.` *Only `ACT-1` formatted it:* No entry (`FR-025`). *`SilentMerge`:* no review panel (`UC-035`).
- **8. Postconditions:** The formatting change has been surfaced with honest attribution within the existing five categories.
- **9. Related FR and NFR:** `FR-036`, `FR-048`, `FR-025`, `FR-027`, `FR-028`, `FR-030`; `NFR-006`, `NFR-007`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-051`, `AC-066`
- **12. Notes and Assumptions:** Detection rule and its blind spot (type changes of empty blocks) are in [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5.

---

## Domain 8: Live Collaboration (`UC-043`..`UC-051`)

### UC-043: Put a document live and invite collaborators

- **1. ID and Name:** `UC-043` — Put a document live and invite collaborators
- **2. Goal and Description:** Allow `ACT-1` to start real-time collaboration on a local document and hand collaborators an invite code that works on the LAN and across the internet.
- **3. Primary and Supporting Actors:** Primary: `ACT-1` (Local Document User); Supporting: `ACT-3` (Local Persistence Subsystem), `ACT-4` (LAN Sync Transport, which also carries live traffic since Stage 6f)
- **4. Trigger:** `ACT-1` chooses "Go live" in the title bar or "Go live…" in the document menu.
- **5. Preconditions:** A display name is set (`UC-016`); the document exists locally.
- **6. Main Success Flow:**
  1. The system starts this installation's live endpoint (first time only) and opens a room for the document with a new random secret (`FR-037`, `FR-038`).
  2. The invite dialog shows the invite code; the title bar shows the document is live with no one else yet.
  3. `ACT-1` copies the code and sends it to collaborators by any channel they already use.
- **7. Alternate and Exception Flows:**
  - `7a.` *No display name:* Going live is refused with a message pointing to the name setting.
  - `7b.` *No network at all:* The room opens; the document stays editable and the code still names this computer's last address.
  - `7c.` *Invite later:* "Live invite…" in the document menu or "Invite…" in the people panel shows the code again.
  - `7d.` *Live before:* The earlier session continues instead of a new one, without the invite dialog (`UC-050`).
- **8. Postconditions:** The document is live and resumes being live after a restart (`FR-046`).
- **9. Related FR and NFR:** `FR-037`, `FR-038`, `FR-046`; `NFR-003`, `NFR-013`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-052`, `AC-053`
- **12. Notes and Assumptions:** The code is a secret; anyone holding it can join until it is replaced (`UC-050`). See [[ADR-0011-Live-Collaboration-over-iroh]] §1–§2.

### UC-044: Join a live document from an invite code

- **1. ID and Name:** `UC-044` — Join a live document from an invite code
- **2. Goal and Description:** Allow `ACT-1` to get a full local copy of someone else's live document and edit it with them.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2` (Collaborating LAN Peer, or a collaborator on another network for live documents), `ACT-3`, `ACT-4`
- **4. Trigger:** `ACT-1` chooses "Join" beside the Documents heading (also in the Documents menu, and in the empty sidebar) and pastes a code.
- **5. Preconditions:** A display name is set; `ACT-1` received an invite code.
- **6. Main Success Flow:**
  1. The dialog shows the document title and who shared it, read from the code without contacting anyone (`FR-038`).
  2. `ACT-1` chooses Join; the system connects to the inviter, both sides prove the secret, and the document is copied in full.
  3. The document opens as a normal local document, live, with the other people shown in the title bar.
- **7. Alternate and Exception Flows:**
  - `7a.` *Malformed code:* The dialog says the code is not a Weft invite; Join stays disabled.
  - `7b.` *Code replaced or wrong:* The inviter refuses; the dialog says the code no longer works and to ask for the new one; nothing of the document is left behind, and a session already running on another code is not disturbed.
  - `7e.` *Not live right now:* The inviter's Weft answers that the document is not live; the dialog says to ask them to go live, then join again. The code is still good.
  - `7c.` *Inviter unreachable for 30 s:* The join fails with a message; nothing is left behind.
  - `7d.` *Own invite, or document already here:* Refused, or the local document is put live instead.
- **8. Postconditions:** `ACT-1` holds a complete local copy that works offline (`NFR-003`).
- **9. Related FR and NFR:** `FR-037`, `FR-038`; `NFR-003`, `NFR-013`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-053`
- **12. Notes and Assumptions:** The joiner connects to the other members through the inviter's member list.

### UC-045: Edit a live document together in real time

- **1. ID and Name:** `UC-045` — Edit a live document together in real time
- **2. Goal and Description:** Allow several people to edit the same live document at the same time and see each other's changes as they are made, without losing anyone's text.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`, `ACT-3`, `ACT-4`
- **4. Trigger:** Any member edits a title, body, or the outline of a live document.
- **5. Preconditions:** The document is live on at least two computers (`UC-043`, `UC-044`).
- **6. Main Success Flow:**
  1. The change is committed locally and sent to every connected member (`FR-037`).
  2. Each member merges it; their outline updates, and a section they are not editing shows the new text (`FR-039`).
  3. When two people edit the same section, each save is merged against the body the editor started from, so both edits stay (`FR-044`).
- **7. Alternate and Exception Flows:**
  - `7a.` *A member goes offline:* They keep editing; their changes are counted as waiting and sent when the connection returns.
  - `7b.` *Two members cannot reach each other directly:* Changes reach them through other members' heads announcements, or iroh's relay.
- **8. Postconditions:** All connected members converge on the same document (`NFR-001`).
- **9. Related FR and NFR:** `FR-037`, `FR-039`, `FR-044`, `FR-021`; `NFR-001`, `NFR-014`, `NFR-015`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-052`, `AC-054`, `AC-059`
- **12. Notes and Assumptions:** The editor never replaces text while the user's own save is in flight.

### UC-046: See where collaborators are working

- **1. ID and Name:** `UC-046` — See where collaborators are working
- **2. Goal and Description:** Allow `ACT-1` to see each collaborator's caret, selection and section without the markers getting in the way.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`
- **4. Trigger:** A collaborator moves their caret, selects text, types, or opens another section.
- **5. Preconditions:** The document is live and open on both computers.
- **6. Main Success Flow:**
  1. The collaborator's caret appears in the same section's title or body with their first name, in their colour (`FR-040`).
  2. The outline shows a dot for them on that section, pulsing while they type (`FR-041`).
  3. After 4 s without movement or typing, their caret and label fade to semi-transparent; they return to full when the collaborator acts again.
- **7. Alternate and Exception Flows:**
  - `7a.` *Section inside a collapsed branch:* The dot shows on the nearest visible ancestor.
  - `7b.` *Text inserted before their caret:* The caret stays on the same character.
- **8. Postconditions:** No presence data is stored in the document or the undo history.
- **9. Related FR and NFR:** `FR-040`, `FR-041`; `NFR-015`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-055`, `AC-056`
- **12. Notes and Assumptions:** Names are self-asserted (`ASM-02`).

### UC-047: Follow a collaborator

- **1. ID and Name:** `UC-047` — Follow a collaborator
- **2. Goal and Description:** Allow `ACT-1` to let a collaborator lead, for a walkthrough or a review together.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`
- **4. Trigger:** `ACT-1` chooses Follow next to a collaborator in the people panel.
- **5. Preconditions:** The collaborator is in the live document.
- **6. Main Success Flow:**
  1. The editor shows the collaborator's section and keeps their caret in view; a banner says who is being followed (`FR-041`).
  2. As the collaborator moves, the editor moves with them.
  3. `ACT-1` chooses "Stop following", picks a section, or types; following stops.
- **7. Alternate and Exception Flows:**
  - `7a.` *The collaborator leaves:* Following stops.
- **8. Postconditions:** Nothing is changed in the document.
- **9. Related FR and NFR:** `FR-041`
- **10. Priority and Release:** `Could` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-056`
- **12. Notes and Assumptions:** None.

### UC-048: See who is connected and how

- **1. ID and Name:** `UC-048` — See who is connected and how
- **2. Goal and Description:** Allow `ACT-1` to see how many people are in a live document, and diagnose a slow or missing connection.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`, `ACT-4`
- **4. Trigger:** `ACT-1` looks at the title bar or opens its people panel.
- **5. Preconditions:** The document is live.
- **6. Main Success Flow:**
  1. The title bar shows avatars and the number of people here, including `ACT-1` (`FR-042`).
  2. The panel lists each person with their path (local network, direct, relay or reconnecting), round-trip time, and typing or idle state.
  3. When this computer has changes no one has confirmed yet, the panel says how many.
- **7. Alternate and Exception Flows:**
  - `7a.` *More than four collaborators:* The title bar shows four avatars and "+N".
  - `7b.` *Someone left:* A person who stopped live or closed Weft is not listed. One whose connection broke is listed as reconnecting for up to 2 minutes.
  - `7c.` *Everyone left:* The panel says the people worked with here reconnect by themselves when they go live.
- **8. Postconditions:** None.
- **9. Related FR and NFR:** `FR-042`; `NFR-015`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-057`
- **12. Notes and Assumptions:** The document list also marks live documents.

### UC-049: Follow activity and checkpoint notes as they happen

- **1. ID and Name:** `UC-049` — Follow activity and checkpoint notes as they happen
- **2. Goal and Description:** Allow `ACT-1` to learn who joined or left and to read a collaborator's checkpoint note in the review digest as soon as it is saved.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`, `ACT-3`
- **4. Trigger:** A collaborator joins, leaves, or saves a checkpoint with a rationale note (`UC-024`).
- **5. Preconditions:** The document is live; for the digest, `StudyMode` is `Review`.
- **6. Main Success Flow:**
  1. A notice appears in the corner and disappears on its own unless hovered (`FR-043`).
  2. For a checkpoint, the notice shows the note and a Review button; the digest already lists the collaborator's changes with the note (`FR-039`).
- **7. Alternate and Exception Flows:**
  - `7a.` *`SilentMerge`:* Notices appear; there is no digest (`UC-035`).
  - `7b.` *Many notices:* The oldest beyond four are dropped.
- **8. Postconditions:** No manual catalog fetch or sync was needed.
- **9. Related FR and NFR:** `FR-043`, `FR-039`, `FR-026`, `FR-028`; `NFR-007`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-058`, `AC-054`
- **12. Notes and Assumptions:** The note travels as part of the document, so it survives even if the notice is missed.

### UC-050: Stop, re-invite, or resume a live document

- **1. ID and Name:** `UC-050` — Stop, re-invite, or resume a live document
- **2. Goal and Description:** Allow `ACT-1` to leave live collaboration and come back to it, revoke old invites, and keep live documents across restarts.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3`, `ACT-4`
- **4. Trigger:** `ACT-1` chooses "Stop live", "Go live" on a document that was live before, or "New invite…", restarts the app, or deletes the document.
- **5. Preconditions:** The document is live, or was.
- **6. Main Success Flow:**
  1. *Stop live:* `ACT-1`'s connections close and `ACT-1` leaves everyone's list; the others stay live with each other. The document stays local and can still be synced on demand (`FR-046`).
  2. *Go live again:* The same session continues with the same code, `ACT-1`'s own or the one they were given, and the people met in it reconnect by themselves. A notice says so; no code is shown or asked for.
  3. *New invite:* After confirming, a new secret replaces the old; old codes stop working and current connections close (`FR-038`).
  4. *Restart:* Documents that were live resume with the same identity, address and secret; stopped ones wait for "Go live".
  5. *Delete:* Live stops first, then the document and its session are deleted from this computer only (`FR-034`).
- **7. Alternate and Exception Flows:**
  - `7a.` *The code was replaced:* Weft says the code no longer works, who has the new one, and that `ACT-1`'s copy is intact, and offers "Enter new code" and "Use my own code" (a new session). The same dialog appears when the inviter replaces the code while `ACT-1` is live and no one else is left on the old one; while others are, they keep working together and only a notice is shown.
  - `7b.` *No one had joined yet:* Going live again shows the invite dialog, since the code still has to be sent.
  - `7c.` *The others are not live:* The document is live with no one else here; they connect when they go live.
- **8. Postconditions:** Room secrets exist only in the local workspace (`NFR-013`).
- **9. Related FR and NFR:** `FR-046`, `FR-038`, `FR-034`; `NFR-013`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-061`, `AC-053`
- **12. Notes and Assumptions:** Others keep their copies; stopping is local, like delete.

### UC-051: See a peer's on-demand sync without syncing back

- **1. ID and Name:** `UC-051` — See a peer's on-demand sync without syncing back
- **2. Goal and Description:** Allow `ACT-1`, whose document a peer just synced with over the LAN, to see the peer's changes in the outline and digest without fetching the catalog or syncing.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2`, `ACT-4`
- **4. Trigger:** A peer completes an on-demand sync (`UC-020`) with a document `ACT-1` shared.
- **5. Preconditions:** `ACT-1` is sharing the document over the LAN.
- **6. Main Success Flow:**
  1. The system notices the inbound session changed the document (`FR-045`).
  2. If the document is open, its outline and digest are reloaded; otherwise the document list's review badges update.
- **7. Alternate and Exception Flows:**
  - `7a.` *The session changed nothing here:* Nothing is reloaded.
- **8. Postconditions:** The reported defect does not occur.
- **9. Related FR and NFR:** `FR-045`, `FR-019`, `FR-024`
- **10. Priority and Release:** `Must` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-060`
- **12. Notes and Assumptions:** Applies whether or not the document is live.

---

## Domain 9: Workspace (`UC-052`..`UC-054`)

### UC-052: Work in several panes at once

- **1. ID and Name:** `UC-052` — Work in several panes at once
- **2. Goal and Description:** Allow `ACT-1` to see and edit up to four sections, of one or several documents, side by side, each with its own place and review digest.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3`
- **4. Trigger:** `ACT-1` drags a document or section onto a pane, chooses **Open in Split View** or **Split right** / **Split down**, or presses `Ctrl+\`.
- **5. Preconditions:** A document is open.
- **6. Main Success Flow:**
  1. While dragging, the system marks where a pane can go and outlines exactly where the new one will be (`FR-047`).
  2. On release the pane opens there, showing the item, and is ready to type in.
  3. `ACT-1` works in any pane; the sidebar's outline follows the pane in use, and an edit shows in every pane on that document.
  4. `ACT-1` resizes, moves or closes panes; the others keep their text, caret and scroll position.
  5. At the next start the home page offers the same panes, and brings them back when asked (`ACT-3`, `UC-053`).
- **7. Alternate and Exception Flows:**
  - `2a.` *Dropped in the middle of a pane:* The item opens in that pane instead of a new one.
  - `2b.` *Dropped elsewhere, or `Esc`:* Nothing changes.
  - `2c.` *Four panes are open, or there is no room:* The system does not split and says why.
  - `2d.` *Chosen from the menu while another pane shows it:* That pane becomes the active one.
  - `5a.` *A document was deleted meanwhile:* Its panes are left out.
- **8. Postconditions:** No document changed because of the layout.
- **9. Related FR and NFR:** `FR-047`, `FR-003`, `FR-025`, `FR-031`; `NFR-008`, `NFR-012`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-065`
- **12. Notes and Assumptions:** The layout belongs to this installation and is never shared with peers.

### UC-053: Start from the home page

- **1. ID and Name:** `UC-053` — Start from the home page
- **2. Goal and Description:** Allow `ACT-1` to begin, on starting Weft or at any time, with a new document, one of the documents used last, one from someone else, or the panes of the last session.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3`
- **4. Trigger:** Weft starts, or `ACT-1` chooses **New document** or presses `Ctrl+N`.
- **5. Preconditions:** None.
- **6. Main Success Flow:**
  1. The page opens in the pane in use and greets `ACT-1` by name, in words that fit the time of day (`FR-052`).
  2. `ACT-1` types a name, optionally chooses what the document starts with (blank, meeting notes, a project plan or a report), and creates it (`UC-001`).
  3. The document opens in that pane, with those sections.
- **7. Alternate and Exception Flows:**
  - `2a.` *A recent document:* `ACT-1` chooses it from the list, newest first (`UC-002`).
  - `2b.` *A file or an invite:* **Import .weft** (`UC-034`) or **Join a live document** (`UC-044`).
  - `2c.` *The last session had several panes:* **Reopen last split view** brings them back. The offer ends once a document is opened.
  - `2d.` *No name:* Nothing is created and the page says what is missing.
  - `2e.` *`ACT-1` changes their mind:* **Back** returns to the section they came from.
- **8. Postconditions:** A document is open, or nothing has changed.
- **9. Related FR and NFR:** `FR-052`, `FR-001`, `FR-002`, `FR-047`; `NFR-003`, `NFR-012`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-070`
- **12. Notes and Assumptions:** When a document was last open is kept on this computer as ids and times, without titles, and is never shared with peers.

### UC-054: Work by keyboard and look a shortcut up

- **1. ID and Name:** `UC-054` — Work by keyboard and look a shortcut up
- **2. Goal and Description:** Allow `ACT-1` to move through a document, search on, fill the screen and add sections without the mouse, and to find out which keys do what.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: None
- **4. Trigger:** `ACT-1` presses a shortcut, or `Ctrl+/` to look one up.
- **5. Preconditions:** For moving, finding and adding: a document is open.
- **6. Main Success Flow:**
  1. `Ctrl+/` opens the Keyboard shortcuts page of Settings (`FR-051`).
  2. `ACT-1` types what they want to do, or presses the keyboard button and then the keys in question.
  3. The page shows the matching shortcuts, one cap per key, without running them.
  4. Back in the document, `Alt+↓` and `Alt+↑` go through the sections, `Ctrl+G` to the next match of the last search, `Ctrl+Shift+Enter` adds a section below, and `F11` fills the screen (`FR-049`).
- **7. Alternate and Exception Flows:**
  - `2a.` *Nothing matches:* The page says so.
  - `4a.` *First or last section:* The system stays there and says so.
  - `4b.` *Nothing was searched for yet:* `Ctrl+G` opens the find bar.
  - `4c.` *A dialog is open:* Shortcuts of the workspace behind it do not act; `F11` does.
  - `4d.` *A shortcut that belongs to browsers, such as `Ctrl+J`:* Nothing happens (`FR-050`).
- **8. Postconditions:** Looking a shortcut up changed nothing.
- **9. Related FR and NFR:** `FR-049`, `FR-050`, `FR-051`, `FR-003`, `FR-005`
- **10. Priority and Release:** `Could` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-067`, `AC-068`, `AC-069`
- **12. Notes and Assumptions:** Shortcuts are fixed; they cannot be changed by the user.

---

## Domain 10: Clashing Edits (`UC-055`)

### UC-055: Choose between versions of words that several people changed at once

- **1. ID and Name:** `UC-055` — Choose between versions of words that several people changed at once
- **2. Goal and Description:** Allow `ACT-1` to see where the merge put together words that nobody wrote, what each person had written, and to decide what the text should say.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-2` (whose version is among the choices)
- **4. Trigger:** A section in the review digest says `Needs a choice`.
- **5. Preconditions:** `Review` is on; two or more people changed the same words without having seen each other's change, and at least one of those changes is new to `ACT-1`.
- **6. Main Success Flow:**
  1. `ACT-1` opens the section's row in the digest (`UC-026`).
  2. The system shows what the words were, what they are now, and each version with who wrote it (`FR-053`).
  3. `ACT-1` chooses **Keep** beside one of them (`FR-054`).
  4. The system writes that version, shows it in the open editor, and no longer asks. The choice reaches the others with the next sync.
- **7. Alternate and Exception Flows:**
  - `3a.` *Both can stay:* **Keep both** puts the versions one after the other.
  - `3b.` *Everyone made the same change:* There is one version and **Keep one**.
  - `3c.` *One person removed the words:* **Remove** takes them out; **Keep** leaves the changed version.
  - `3d.` *A "not" came or went beside another change:* The sentence as it is comes first, and **Keep** leaves it.
  - `3e.` *`ACT-1` corrects the words in the editor instead:* The clash ends as well.
  - `3f.` *`ACT-1` marks the changes reviewed without choosing:* The text stays as it is, and `ACT-1` is not asked again.
  - `4a.` *Someone changed the words in the meantime:* Nothing is written; the system says so and shows the present state.
  - `4b.` *Someone else kept the same version before the two computers synced:* The words may be there twice. The review asks once more, with one version and **Keep one**.
- **8. Postconditions:** The words are those `ACT-1` chose, or nothing has changed.
- **9. Related FR and NFR:** `FR-053`, `FR-054`, `FR-021`, `FR-028`; `NFR-006`, `NFR-007`, `NFR-008`, `NFR-012`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-071`, `AC-072`
- **12. Notes and Assumptions:** `UC-021` covers how the text itself converges; that is unchanged. In `SilentMerge` the same text results and nobody is asked.

---

## Domain 11: Installing and Updating (`UC-056`..`UC-058`)

### UC-056: Install or remove Weft

- **1. ID and Name:** `UC-056` — Install or remove Weft
- **2. Goal and Description:** Allow `ACT-1` to have Weft on their computer like any other app, and to take it off again without losing what they wrote.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3` (whose files stay)
- **4. Trigger:** `ACT-1` opens a downloaded package, or removes Weft in the system's settings.
- **5. Preconditions:** The package fits the system and the processor ([[Packaging]] §1).
- **6. Main Success Flow:**
  1. `ACT-1` opens the package and allows it, since Weft has no paid certificate ([[Installing-Weft]]).
  2. The system installs Weft and puts it in the menu (`FR-055`).
  3. `ACT-1` starts Weft from there.
- **7. Alternate and Exception Flows:**
  - `1a.` *An older Weft is installed:* It is replaced; the documents stay.
  - `1b.` *Weft is running:* It saves and closes first.
  - `1c.` *A newer Weft is installed:* Windows keeps it and says why.
  - `3a.` *Removing Weft:* The program goes; the documents stay.
  - `3b.` *Removing the documents too (Windows):* `ACT-1` ticks the box and says Yes to one more question.
- **8. Postconditions:** Weft is installed, or gone; the documents are as they were unless `ACT-1` chose otherwise.
- **9. Related FR and NFR:** `FR-055`; `NFR-004`, `NFR-009`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-073`
- **12. Notes and Assumptions:** macOS and an AppImage have no installer: the app is copied, and deleted to remove it.

### UC-057: Open a `.weft` file from the file manager

- **1. ID and Name:** `UC-057` — Open a `.weft` file from the file manager
- **2. Goal and Description:** Allow `ACT-1` to open a document someone sent them by opening the file.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3`
- **4. Trigger:** `ACT-1` double-clicks a `.weft` file, or chooses Weft under Open with.
- **5. Preconditions:** Weft is installed.
- **6. Main Success Flow:**
  1. The system starts Weft, or shows the one that is running.
  2. The system imports the document and opens it (`FR-056`, `FR-031`).
- **7. Alternate and Exception Flows:**
  - `2a.` *The document is on this computer already:* The copy that is here opens, with a line that says so. Nothing from the file is added.
  - `2b.` *The file is damaged or no Weft document:* A message says that it cannot be opened; everything else stays as it is.
  - `1a.` *Another program opens `.weft` files:* It keeps them. `ACT-1` chooses Weft under Open with.
- **8. Postconditions:** The document is open in Weft, or nothing has changed.
- **9. Related FR and NFR:** `FR-056`, `FR-031`; `NFR-004`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-074`
- **12. Notes and Assumptions:** `UC-034` is the same from inside Weft.

### UC-058: Install a newer version

- **1. ID and Name:** `UC-058` — Install a newer version
- **2. Goal and Description:** Allow `ACT-1` to learn of a newer Weft and to have it with one confirmation.
- **3. Primary and Supporting Actors:** Primary: `ACT-1`; Supporting: `ACT-3`
- **4. Trigger:** The day's look at the release page finds a newer version, or `ACT-1` looks for one in **Settings → About**.
- **5. Preconditions:** Weft is installed and there is an internet connection.
- **6. Main Success Flow:**
  1. The sidebar shows **Update to** with the version (`FR-057`).
  2. `ACT-1` chooses it and confirms.
  3. The system downloads the update, checks the signature and saves every document.
  4. The system installs it and starts again as the new version.
- **7. Alternate and Exception Flows:**
  - `1a.` *There is none, or GitHub cannot be reached:* The daily look says nothing; the one that `ACT-1` asked for says so.
  - `2a.` *A package manager owns Weft:* The download page opens instead.
  - `3a.` *`ACT-1` cancels, or the download breaks off:* Nothing is installed.
  - `3b.` *The file is damaged or not from Weft's authors:* It is thrown away, with a message.
  - `3c.` *A document cannot be saved:* Weft is not updated, and says why.
- **8. Postconditions:** The new version runs with the same documents, or the installed one goes on as before.
- **9. Related FR and NFR:** `FR-057`; `NFR-004`, `NFR-010`
- **10. Priority and Release:** `Should` (`MVP`) | Status: `Proposed`
- **11. Acceptance Criteria:** `AC-075`
- **12. Notes and Assumptions:** GitHub sees the IP address of whoever looks, as with any page there. **Settings → About** turns the daily look off.
