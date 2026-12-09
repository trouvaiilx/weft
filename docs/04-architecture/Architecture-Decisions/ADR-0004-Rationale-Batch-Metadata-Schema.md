---
title: "ADR-0004: Rationale Batch Metadata Schema and Auto-Commit"
status: "Proposed (Empirically Validated by Move-Tree Spike)"
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - rationale
  - automerge
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Component-Design]]"
---

# ADR-0004: Rationale Batch Metadata Schema and Auto-Commit

## Status

`Proposed (Empirically Validated by Move-Tree Spike)` — Resolves `OQ-02` ([[Open-Questions-and-Assumptions]]); `automerge 0.12.0` `AutoCommit` / `checkpoints` / `get_at` / `get_changes` APIs empirically validated in `spikes/move-tree-spike/` (Stage 3c) ahead of Stage 3d ([[Data-Model]], [[Review-and-Semantic-Diff-Design]]).

---

## Context & Open Question

Weft separates silent background durability from low-burden optional author explanations ([[Literature-Review]] §5, `[SRC-11]`):

- **Continuous Debounced Auto-Commit (`FR-011`, `UC-010`):** Edits must commit locally on a debounced schedule (`AutoCommit::commit()`) so offline work persists immediately without prompting authors for commit messages on every keystroke.
- **Optional Rationale Note (`FR-026`, `UC-024`, `AC-026`):** After completing a logical batch of edits, a collaborator may optionally click **"Checkpoint / Add rationale note"** to attach a short explanation (e.g., `"Reorganized architecture sections"`).
- **Epistemic Honesty (`FR-028`, `NFR-007`):** When no explicit rationale note was attached, peer review digests must render `"No rationale note provided"` rather than fabricating intent.

Stage 1 API inspection of `automerge 0.12.0` ([[Literature-Review]] §3, `[SRC-17]`) revealed a hard constraint: **`CommitOptions::with_message` attaches a message only at commit creation time**, and Automerge `Change` records are immutable and content-hashed (`ChangeHash`). Once debounced auto-commit finalizes changes, their `ChangeHash` commits cannot be retroactively edited to add a message. **Open Question `OQ-02`** asks:

> *Should rationale notes be stored as an explicit in-document checkpoint record referencing `[start_heads..end_heads]` or via deferred transaction batching?*

---

## Decision Drivers

- **Crash-Safe Debounced Durability (`FR-011`, `NFR-004`):** Continuous editing must not remain uncommitted in volatile RAM indefinitely waiting for an optional rationale action that most edits will never trigger (`UC-024` `7a`).
- **Immutability of `automerge 0.12.0` `ChangeHash` (`[SRC-17]`):** Rationale notes created after debounced auto-commits must attach cleanly without rewriting history or breaking Automerge `sync::State`.
- **Accurate Node-Level Digest Association (`FR-026`, `FR-028`, `UC-028`):** Reviewers inspecting a `DiffEntry` must see only rationale notes whose `[start_heads..end_heads]` edit batch by that `author_actor` actually touched that `NodeId` within the reviewed interval.
- **Zero Author Friction (`[SRC-11]`):** Skipping rationale checkpoints must remain effortless and never block local editing or peer sync.

---

## Alternatives Considered

### Option A: Deferred / Uncommitted Transaction Batching
- **Description:** Keep local edits inside an open `AutoCommit` transaction without calling `commit()` until the user invokes "Checkpoint / Add rationale note", triggers sync, or closes the app, then commit with `CommitOptions::with_message`.
- **Trade-offs:** Uses native `Change::message()` directly, *but* violates `FR-011` continuous debounced persistence—crashing during a multi-minute offline editing session loses uncommitted edits—or forces artificial timer splits that still leave multi-commit edit bursts un-annotatable post-hoc.

### Option B: Continuous Debounced Auto-Commit + Sidecar Local-Only Note File
- **Description:** Store rationale notes outside Automerge in local JSON and exchange them separately over `weft-sync`.
- **Trade-offs:** Keeps the Automerge schema unchanged, *but* requires custom replication and `.weft` packaging for rationale notes, risking divergence or lost notes across multi-hop peer sync (`Peer A -> Peer B -> Peer C`).

### Option C: Continuous Debounced `AutoCommit::commit()` + In-Document `checkpoints: Map<CheckpointId, CheckpointRecord>` (Chosen)
- **Description:** Continue debounced `AutoCommit::commit()` for `FR-011` durability, and store optional user-triggered rationale notes inside an Automerge root `checkpoints` map keyed by `CheckpointId(Uuid)` ([[Component-Design]] §2.1, §2.5), recording `author_actor`, `start_heads`, `end_heads`, `note`, and `created_at_ms`.
- **Trade-offs:** Adds one small CRDT map entry per explicit rationale checkpoint and requires span-intersection lookup in `compute_digest`, *but* guarantees uninterrupted debounced durability, preserves immutable Automerge commits, replicates automatically over `sync::State` and `.weft` archives, and supports arbitrary post-hoc batch spans.

---

## Decision

### 1. Continuous Auto-Commit Cadence (`FR-011`)

- Local operations (`add_node`, `edit_node_body`, `rename_node`, `delete_node_subtree`, `move_node`, `reorder_node`) mutate the `AutoCommit` state immediately in memory; `WeftDocument::project_tree(&self, None)` reads this live view via `&self` `ReadDoc` methods (`keys`/`get`/`text`) and `pending_ops(&self)` alongside cached `last_committed_heads`, **never** calling `AutoCommit::get_heads(&mut self)` or silently flushing the open debounced transaction.
- A debounced timer in the outer service/Tauri adapter (e.g., flushing after a short idle window—with immediate flush before `export_weft`, `sync_with_peer`, `add_rationale_checkpoint`, or clean shutdown per `UC-010` `7a`) invokes `WeftDocument::flush_commit()` (`AutoCommit::commit()`) and persists `doc.automerge` via `LocalStore::save_doc_bytes`.
- Auto-commits do **not** fabricate commit messages (`CommitOptions::with_message` is omitted on silent auto-commits, leaving `Change::message() == None`).

### 2. In-Document `checkpoints` Schema (`FR-026`)

The Automerge document root contains `checkpoints: ObjType::Map`, keyed by lowercase hyphenated UUIDv4 string of `CheckpointId` ([[Component-Design]] §2.1). Each `CheckpointRecord` (`ObjType::Map`) holds:

| Field | Automerge Value Type | Semantics |
|---|---|---|
| `author_actor` | `ScalarValue::Str` | Lowercase hex-encoded local `ActorId` creating the checkpoint |
| `start_heads` | `ObjType::List` of `ScalarValue::Str` | Hex-encoded `ChangeHash` frontier marking the start of the annotated batch |
| `end_heads` | `ObjType::List` of `ScalarValue::Str` | Hex-encoded `ChangeHash` frontier marking the end of the annotated batch (resolved after flushing pending edits) |
| `note` | `ScalarValue::Str` | Non-empty trimmed author rationale string |
| `created_at_ms` | `ScalarValue::Int` (`i64`) | Client Unix epoch milliseconds (`ASM-02`) |

### 3. `add_rationale_checkpoint` Execution & Validation ([[Component-Design]] §2.5)

When `WeftService::add_rationale_checkpoint(doc_id, start_heads: Option<&[ChangeHash]>, end_heads: Option<&[ChangeHash]>, note)` delegates to `WeftDocument::add_rationale_checkpoint(start_heads: &[ChangeHash], end_heads: &[ChangeHash], note, created_at_ms)`:

1. Trim `note`; if empty, return `Err(WeftError::EmptyRationaleNote)` without mutating the document (`UC-024` `7b`).
2. Flush any pending uncommitted Automerge changes via `flush_commit()` so all recent edits have finalized `ChangeHash` identities. `WeftService` maintains `checkpoint_baselines: BTreeMap<DocumentId, Vec<ChangeHash>>` (initialized on `create_document`, `open_document`, `import_weft`, and converged initial sync pull): when `start_heads` is `None` it defaults to `checkpoint_baselines[doc_id]`, when `end_heads` is `None` it defaults to the post-`flush_commit()` `heads()`, and all passed hashes are validated with `WeftError::InvalidHeads` if unknown or malformed (including hex parsing in `src-tauri`).
3. Write the `CheckpointRecord` under a fresh `CheckpointId` in root `checkpoints`, commit immediately (`AutoCommit::commit_with(CommitOptions::default().with_time(created_at_ms / 1000))` per [[Data-Model]] §2 Unix-seconds header convention while `CheckpointRecord::created_at_ms` retains full millisecond precision), update `last_committed_heads` and `checkpoint_baselines[doc_id] = end_heads`, and persist `doc.automerge` via `LocalStore::save_doc_bytes` so the checkpoint replicates cleanly on the next `sync::State` session.

### 4. Digest Rationale Resolution & Missing-Note Fallback (`FR-028`, `NFR-007`)

During `WeftDocument::compute_digest(last_seen_heads, target_heads, local_actor_ids)`:

1. Read `checkpoints` at `target_heads`.
2. A `CheckpointRecord` is eligible for inclusion in the digest if its `end_heads` (and `start_heads`) are valid heads present in the target history and the span `(start_heads..end_heads]` intersects the causal change delta $\Delta(last\_seen\_heads, target\_heads)$ ([[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]).
3. For each affected `node_id` in `DiffDigest`:
   - Collect every eligible `CheckpointRecord` whose `author_actor` authored at least one `Change` in `(start_heads..end_heads] \cap \Delta` that modified `node_id` (checked via Automerge patch/node-key touch inspection over `(start_heads..end_heads]`).
   - Emit `RationaleStatus::Provided { checkpoint_id, note, author, created_at_ms }` ([[Component-Design]] §2.2), sorted deterministically by `(created_at_ms, checkpoint_id)`.
   - If zero matching checkpoints exist for `node_id`, emit `vec![RationaleStatus::NotProvided]`, which the UI renders explicitly as `"No rationale note provided"` (`AC-028`, `AC-039`).
4. Mutating `checkpoints` alone in a commit does **not** count as a structural or content mutation on any node in `nodes` (`DiffEntry` entries are strictly driven by `nodes` deltas and structural anomalies).

---

## Consequences

- **Positive:**
  - Offline durability (`FR-011`) and optional post-hoc rationale checkpointing (`FR-026`) coexist cleanly without mutating immutable Automerge `ChangeHash` commits (`[SRC-17]`).
  - Rationale checkpoints replicate automatically across LAN peers via native `sync::State` and survive `.weft` archive export/import without extra protocol messages.
  - Absence of a matching `CheckpointRecord` produces deterministic `RationaleStatus::NotProvided`, strictly preserving `NFR-007` honesty.
- **Negative / Costs:**
  - `checkpoints` grows monotonically over a document's lifetime by one small map entry per user-triggered rationale checkpoint (typically sparse compared to edit frequency).
  - `compute_digest` must inspect which `node_id`s were modified inside each overlapping `[start_heads..end_heads]` span.
- **Risks & Mitigations:**
  - *Cross-peer `start_heads` / `end_heads` partial sync:* Because Automerge `sync::State` delivers full causal histories (`get_changes` dependencies), any replica receiving the checkpoint commit also receives all `start_heads` and `end_heads` commits referenced in its causal history; if a malformed or synthetic test checkpoint references missing hashes, `compute_digest` safely skips invalid spans or returns `InvalidHeads` without panicking.

---

## Verification Plan

- **Stage 3c Technical Spike (`spikes/move-tree-spike/`, Task 3 — Completed `2026-12-09`):**
  - Test `historical_projection_and_checkpoint_rationale_roundtrip` empirically validates at runtime: debounced `AutoCommit::commit()` (with `Change::message() == None`), empty/whitespace rationale rejection (`EmptyRationaleNote` with unchanged `heads`), trimmed `checkpoints` persistence (`author_actor`, `start_heads`, `end_heads`, `note`, `created_at_ms`), post-checkpoint mutation isolation, `sync::State` replication to a second peer (`encode()`/`decode()`), `ReadDoc::get_at` / `text_at` historical tree reconstruction, `ReadDoc::list_range` via `get_checkpoints(None)`, and linear `fork_at` + `get_changes` delta resolution via `changes_between` over `[start_heads..end_heads]`. Meanwhile, historical `ReadDoc::list_range_at` (`get_checkpoints(Some(&heads))`) and divergent-branch `changes_between` intersections were compile-checked inside `spikes/move-tree-spike/src/lib.rs` and remain queued for explicit runtime unit-test execution in Plan 3 `weft-core`.
  - **Exact Verification Commands & Observed Results (`rustc 1.98.1`, `automerge 0.12.0`, `proptest 1.12.0`, `uuid 1.29.3`):**
    - `cargo clippy --manifest-path spikes/move-tree-spike/Cargo.toml --all-targets -- -D warnings` -> exit `0` (zero warnings).
    - `cargo test --manifest-path spikes/move-tree-spike/Cargo.toml -- --nocapture` -> exit `0`, **`5 passed; 0 failed; 0 ignored`** in `tests/convergence_spike.rs` (4 deterministic tests + 256-case 3-replica `proptest`; test binary runtime `101.42s`).
  - **API Nuances Discovered (`automerge 0.12.0`):**
    - *`list_range` / `list_range_at` return `op_set2::ValueRef<'a>`, not `Value<'a>`:* Reading `start_heads` / `end_heads` lists from `CheckpointRecord` via `ReadDoc::list_range_at` yields `ListRangeItem.value: ValueRef<'a>`, which lacks `.as_str()` directly and must be converted with `.into_value()` (or matched against `op_set2::ScalarValue`).
    - *`ReadDoc::get_at` ignores unknown `ChangeHash`es:* Confirmed both in source (`ChangeGraph::heads_to_nodes`) and by test (`bogus` hash); `project_tree`, `get_checkpoints`, and `changes_between` must validate every hash via `get_change_by_hash` and fail explicitly with `InvalidHeads`.
    - *Bounding `[start_heads..end_heads]` cleanly across post-checkpoint edits and concurrent branches:* `AutoCommit::get_changes(start_heads)` returns all document changes outside `Ancestors(start_heads)` (including commits after `end_heads`). Conversely, calling `get_changes(start_heads)` on `fork_at(end_heads)` alone would miss `start_heads` exclusion if `start_heads` and `end_heads` ever sat on concurrent branches. Intersecting `doc.get_changes(start_heads)` with `doc.fork_at(end_heads)` gives exact `Ancestors(end_heads) \ Ancestors(start_heads)` in both linear and branched histories.
    - *`AutoCommit::commit()` & `CommitOptions::with_time`:* `AutoCommit::commit()` returns `None` when `pending_ops() == 0`, while `AutoCommit::get_heads(&mut self)`, `get_changes(&mut self, ...)`, and `fork_at(&mut self, ...)` take `&mut self` to close any open transaction automatically. `CommitOptions::with_time(i64)` documents Unix seconds convention on `Change::timestamp()` while storing arbitrary `i64` values, so storing explicit `created_at_ms` inside `CheckpointRecord` remains authoritative for UI/digest timestamps.
- **Stage 6 Unit & Integration Tests (`weft-core`):** Verify empty note rejection (`WeftError::EmptyRationaleNote`), debounced auto-commit isolation (`AC-011`), node-scoped checkpoint attachment across two nodes (`AC-026`), and `"No rationale note provided"` fallback when omitted (`AC-028`, `AC-039`).
