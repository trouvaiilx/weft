# Weft Stage 6a (`weft-core` & `weft-eval`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Scaffold the root Cargo workspace (`crates/weft-core` and `crates/weft-eval`), implement the complete UI-independent CRDT, projection, semantic diff, attribution, atomic persistence, and sync-session core (`weft-core`) verified via TDD against Stage 2–5 contracts, and deliver the headless `proptest`, diff-accuracy micro-F1, and `criterion` / Track C evaluation harnesses (`weft-eval`).

**Architecture:** Two-crate Stage 6a Cargo workspace (`crates/weft-core` strictly free of Tauri, Tokio, WebSockets, and mDNS; `crates/weft-eval` consuming `weft-core` headlessly), implementing Approach 1 flat `automerge 0.12.0` node-map, running-`upper` fractional `order_key`, read-only `&self` 3-phase `project_tree` via cached `last_committed_heads`, in-document `checkpoints`, atomic `FsLocalStore`, and lock-free-over-I/O `ServiceSyncSession<S>`.

**Tech Stack:** Rust `1.98.1` / Cargo, `automerge 0.12.0`, `serde 1`, `serde_json 1`, `thiserror 2`, `uuid 1` (`v4`, `serde`), `base64 0.22`, `proptest 1.12.0`, `criterion 0.8.2`, Windows PowerShell 5.1.

**Spec:** `docs/superpowers/specs/2026-12-09-weft-design.md` (with binding Stage 3–5 architecture and evaluation authority in `docs/04-architecture/Component-Design.md`, `Data-Model.md`, `Review-and-Semantic-Diff-Design.md`, `Identity-and-Attribution.md`, `Persistence-and-Transport.md`, `ADR-0002`–`ADR-0008`, and `docs/05-quality-and-evaluation/*`).

---

## Global Constraints

- **Project identity:** *Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust* (BIT304 Final Year Project I; team IDs `E2400077`, `E2400067`, `E2400072`; repository root `c:\Users\Yuuji\weft`).
- **UI-independent core (`NFR-008`, `AC-040`):** `crates/weft-core/Cargo.toml` may depend ONLY on `automerge` (`0.12.0`), `serde`, `serde_json`, `uuid`, `thiserror`, `base64`, and `std` (`cargo tree -p weft-core` must contain zero `tauri`, `tokio`, `tokio-tungstenite`, or `mdns-sd`).
- **Non-negotiable exclusions:** No cloud backend or hosted relay, no user accounts/authentication/roles/permissions, no real-time cursors/comments/notifications/rich-text/binary attachments, no pre-merge PR gating, no selective per-change revert, no inferred author intent, and no fabricated benchmark numbers or evaluation results (`Evaluation-Results.md` remains `Pending Stage 7 Execution` during Stage 6a).
- **Throwaway spike isolation:** Keep `spikes/move-tree-spike/` excluded from root workspace (`exclude = ["spikes/move-tree-spike"]`) and unmodified.
- **Software engineering & shell discipline:** Strict TDD per capability (write failing test -> verify RED -> minimal implementation -> verify GREEN -> `cargo clippy --workspace --all-targets -- -D warnings` -> `cargo fmt --all -- --check` -> commit incrementally on `stage-6a-weft-core-and-eval`; do NOT push unless requested). Write all verification commands in Windows PowerShell 5.1 syntax (`;` instead of `&&`/`||`, no POSIX `grep`/`head`).
- **Privacy-safe diagnostics (`NFR-010`):** Zero unredacted node titles, node bodies, or rationale notes in tracing/error strings unless explicitly requested.

---

## Review Focus

The five failure modes most likely to break production correctness or downstream Plans 4–5—each pinned to explicit tests in its owning task:

1. **`WeftDocument::project_tree(&self, None)` calling `AutoCommit::get_heads(&mut self)` and silently flushing debounced open transactions** -> pinned in **Task 2, Step 1 & Step 4** (`project_tree_none_does_not_flush_pending_ops` asserting `has_uncommitted_ops == true` and unchanged `last_committed_heads()` across `edit_node_body` + `project_tree(None)` until `flush_commit()`).
2. **`automerge 0.12.0` `ReadDoc::get_at` silently ignoring unknown `ChangeHash` or `changes_between` leaking concurrent branch commits (`H_A || H_C`)** -> pinned in **Task 3, Step 1 & Step 4** (unit tests asserting `Err(WeftError::InvalidHeads { .. })`, runtime `get_checkpoints(Some(&heads))` via `list_range_at`, and `changes_between` across diverged `H_A || H_C` branches with LWW title overwrite).
3. **Tied `order_key` runs or invalid `reorder_node`/`move_node` sibling bounds (`prev >= next`, `prev == node_id`, `after_sibling == node_id`) corrupting sibling order** -> pinned in **Task 2, Step 1 & Step 4** (fractional indexing + tied-run normalization + `InvalidOperation` guard unit tests) and **Task 5, Step 2** (`proptest` invariant 5).
4. **Tombstoned concurrent move (`SC-E03`) or 3-node cycle (`X -> Y -> Z -> X`) dropping facets or remote contributor attribution** -> pinned in **Task 3, Step 1 & Step 4** (unit tests for `SC-E03` and 3-node cycle contributor walk) and **Task 6, Step 4** (`SC-A`..`SC-F` corpus micro-F1 oracle).
5. **Lock held across async `.await` or failed pre-payload initial pull leaking genesis-less `empty_for_sync` into `active_docs` / disk** -> pinned in **Task 4, Step 1 & Step 4** (async mock `SyncTransport` test calling `service.try_lock()` inside `exchange_sync_messages` + abort/error/`Drop` cleanup tests).

---

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `Cargo.toml` | Task 1 | Root Cargo workspace (`members = ["crates/weft-core", "crates/weft-eval"]`, `exclude = ["spikes/move-tree-spike"]`) |
| `crates/weft-core/Cargo.toml` | Task 1 | Core crate dependencies (`automerge = "0.12.0"`, `serde`, `serde_json`, `thiserror`, `uuid`, `base64`; zero Tauri/Tokio) |
| `crates/weft-core/src/lib.rs` | Tasks 1–4 | Public crate module exports matching `Component-Design.md` §2 |
| `crates/weft-core/src/types.rs` | Task 1 | Identifiers (`DocumentId`, `NodeId`, `LocalUserId`, `CheckpointId`), records, `ProjectedTree`, `DiffDigest`, `SyncSessionOutcome`, `ReviewState`, `DocumentSummary` |
| `crates/weft-core/src/error.rs` | Task 1 | Typed `WeftError` enum deriving `thiserror::Error`, `Debug`, `Clone`, `PartialEq`, `Eq`, `Serialize`, `Deserialize` |
| `crates/weft-core/src/traits.rs` | Task 1 | `BoxFuture`, `LocalStore`, `SyncRoundHandler`, `SyncTransport`, plus `JitterSource` trait for deterministic testing |
| `crates/weft-core/src/memory_store.rs` | Task 1 | Thread-safe `InMemoryStore` implementing `LocalStore` for fast headless tests |
| `crates/weft-core/src/order_key.rs` | Task 2 | Base-62 running-`upper` `fractional_between`, validation, and contiguous tied-run normalization |
| `crates/weft-core/src/document.rs` | Tasks 2–4 | `WeftDocument` CRUD, `empty_for_sync`, `last_committed_heads` caching, `flush_commit`, `sync::State` helpers, `export_weft`/`import_weft` |
| `crates/weft-core/src/projection.rs` | Task 2 | Strictly `&self` 3-phase `project_tree` (ancestor rescue, Lamport cycle breaking, deterministic sibling sort) |
| `crates/weft-core/src/attribution.rs` | Task 3 | `validate_heads`, `changes_between` (`get_changes` ∩ `fork_at`), Unicode display-name collision disambiguation, `Unknown actor`, `Author` interop |
| `crates/weft-core/src/diff.rs` | Task 3 | Hybrid semantic diff (`compute_digest`), all 7 `SemanticFacet` variants, `SC-E03` tombstoned `Move`, LWW-override detection, `(start..end] ∩ Δ` rationales |
| `crates/weft-core/src/archive.rs` | Task 4 | Portable `.weft` JSON v1 encoder/decoder and pre-persistence `DocumentAlreadyExists` / `UnsupportedArchiveVersion` checks |
| `crates/weft-core/src/fs_store.rs` | Task 4 | `FsLocalStore`: root-injected `PathBuf`, hex `peer_key`, same-dir temp + `sync_all` + drop-before-rename + Windows retries + `*.tmp.*` sweep |
| `crates/weft-core/src/service.rs` | Task 4 | `WeftService<S>` orchestration, `checkpoint_baselines`, `MissingLocalProfile` guards, strict 3-stage flush, snapshot-locked `mark_reviewed` |
| `crates/weft-core/src/sync_session.rs` | Task 4 | `ServiceSyncSession<S>` (`SyncRoundHandler` + `Drop` cleanup) and lock-free-over-I/O `WeftService::sync_with_peer` |
| `crates/weft-core/tests/*.rs` | Tasks 1–4 | Focused integration suites (`types_and_boundaries`, `order_key_tests`, `document_projection_tests`, `attribution_tests`, `semantic_diff_tests`, `archive_and_fs_store_tests`, `service_and_sync_tests`) |
| `crates/weft-eval/Cargo.toml` | Task 5 | Headless evaluation crate (`weft-core`, `proptest = "1.12.0"`, `criterion = "0.8.2"`; zero Tauri) |
| `crates/weft-eval/src/{lib.rs,invariants.rs}` | Task 5 | Shared canonical `ProjectedTree` invariant checkers & multi-replica convergence oracle |
| `crates/weft-eval/tests/convergence_proptest.rs` | Task 5 | 9-action symbolic `proptest` state machine across 2–5 replicas + Forward/Mirror + `InterruptedSync` + review oracles (`TEST-033`, `TEST-034`) |
| `crates/weft-eval/src/diff_accuracy.rs` | Task 6 | Ground-truth corpus (`Categories A–F`), `(NodeId, FacetLabel)` micro-F1, conflict-flag F1 & ambiguity breakdown |
| `crates/weft-eval/tests/diff_accuracy_eval.rs` | Task 6 | Automated `SC-A`..`SC-F` runner & precision/recall/F1 + payload oracle assertions (`TEST-038`) |
| `crates/weft-eval/src/{workload.rs,bin/probe.rs}` | Task 7 | Deterministic seeded `3×3` matrix generator (`50/500/2000` × `100/1000/10000`) & isolated Track C RSS/byte probe binary |
| `crates/weft-eval/benches/core_benchmarks.rs` | Task 7 | `criterion 0.8.2` Track A suite (`project_tree_latest`, `compute_digest_tail` 10/50/100%, `sync_state_in_memory`, `persistence_and_archive_cpu`) |
| `docs/06-implementation/{Development-Log,Known-Limitations}.md`, `docs/00-Home.md`, `Open-Questions-and-Assumptions.md`, `Change-Log.md` | Task 7 | Stage 6a implementation log, discovered limitations, locked `OQ-06` Rust `Cargo.lock` pins, and clean vault links |

---

### Task 1: Root Cargo Workspace & `weft-core` Public Types, `WeftError` & Port Traits

**Files:**
- Create: `Cargo.toml`
- Create: `crates/weft-core/Cargo.toml`
- Create: `crates/weft-core/src/lib.rs`
- Create: `crates/weft-core/src/types.rs`
- Create: `crates/weft-core/src/error.rs`
- Create: `crates/weft-core/src/traits.rs`
- Create: `crates/weft-core/src/memory_store.rs`
- Test: `crates/weft-core/tests/types_and_boundaries.rs`
- Stage existing Plan 3: `docs/superpowers/plans/2026-12-10-stage-6a-weft-core-and-eval.md`

**Interfaces:**
- Consumes: `docs/04-architecture/Component-Design.md` §2.1–§2.4
- Produces: Workspace manifest, `weft_core::{types, error, traits, memory_store}` re-exported at crate root for Tasks 2–7 and Plans 4–5.

- [ ] **Step 1: Scaffold `Cargo.toml`, `crates/weft-core/Cargo.toml`, and stub module layout, then write failing test `crates/weft-core/tests/types_and_boundaries.rs`**

Write `Cargo.toml`:
```toml
[workspace]
resolver = "2"
members = ["crates/weft-core"]
exclude = ["spikes/move-tree-spike"]
```
*(Task 5 adds `"crates/weft-eval"` when scaffolding `weft-eval`.)*

Write `crates/weft-core/Cargo.toml` pinning `automerge = "0.12.0"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `thiserror = "2"`, `uuid = { version = "1", features = ["v4", "serde"] }`, `base64 = "0.22"`.

Write `crates/weft-core/tests/types_and_boundaries.rs` verifying:
- Serde JSON roundtrip of `DocumentId`, `NodeId`, `LocalUserId`, `CheckpointId`, `ReviewState`, `ProjectedTree`, `DiffDigest`, `SemanticFacet` (all 7 variants), `RationaleStatus` (`Provided` and `NotProvided`), and `WeftError` (`Display` / `std::error::Error` trait check).
- `InMemoryStore` CRUD roundtrip (`save_doc_bytes`/`load_doc_bytes`, `save_last_seen`/`load_last_seen`, `save_sync_state`/`load_sync_state`, `save_local_profile`/`load_local_profile`, `list_document_ids` sorted isolation).

- [ ] **Step 2: Run test to verify RED**

Run: `cargo test -p weft-core --test types_and_boundaries`
Expected: FAIL (missing types/methods).

- [ ] **Step 3: Implement `types.rs`, `error.rs`, `traits.rs`, `memory_store.rs`, and `lib.rs` matching `Component-Design.md` §2.1–§2.4**

Include `JitterSource` trait (`next_u16(&mut self) -> u16`) + `DefaultRngJitter` (using `Uuid::new_v4` entropy so zero extra `rand` crate is needed in `weft-core`) and `InMemoryStore` (`std::sync::Mutex<InMemoryInner>`).

- [ ] **Step 4: Run tests, clippy, fmt, and `cargo tree` boundary check, then commit**

Run:
```powershell
cargo test -p weft-core; if ($LASTEXITCODE -ne 0) { throw "test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
$tree = cargo tree -p weft-core | Out-String
if ($tree -match 'tauri|tokio|tungstenite|mdns-sd') { throw "Forbidden dependency in weft-core:`n$tree" }
Write-Output "TASK1_CORE_BOUNDARY_OK"
```
Expected: All pass with exit code 0 and `TASK1_CORE_BOUNDARY_OK`.

Commit:
```powershell
git add Cargo.toml Cargo.lock crates/weft-core/ docs/superpowers/plans/2026-12-10-stage-6a-weft-core-and-eval.md
git commit -m "feat(core): scaffold Cargo workspace and weft-core public types, errors, and traits"
```

---

### Task 2: Fractional Indexing (`order_key`), `WeftDocument` CRUD & 3-Phase Deterministic Projection

**Files:**
- Create: `crates/weft-core/src/order_key.rs`
- Create: `crates/weft-core/src/document.rs`
- Create: `crates/weft-core/src/projection.rs`
- Modify: `crates/weft-core/src/lib.rs`
- Test: `crates/weft-core/tests/order_key_tests.rs`
- Test: `crates/weft-core/tests/document_projection_tests.rs`

**Interfaces:**
- Consumes: `weft_core::{types::*, error::WeftError, traits::JitterSource}`
- Produces: `order_key::{fractional_between, is_valid_order_key}`, `WeftDocument` (`create_document`, `empty_for_sync`, `open_document`, `title`, `upsert_actor`, `add_node`, `edit_node_body`, `rename_node`, `delete_node_subtree`, `move_node`, `reorder_node`, `project_tree(&self, ...)`, `flush_commit`, `last_committed_heads(&self)`, `heads(&mut self)`, `generate_sync_message`, `receive_sync_message`).

- [ ] **Step 1: Write failing unit tests in `order_key_tests.rs` and `document_projection_tests.rs`**

Cover:
- `order_key_tests.rs`: `between(None, None)`, `between(Some("15"), Some("2"))`, `between(Some("15"), Some("21"))`, `between(Some("1z"), Some("2"))`, `between(None, Some("01"))`, `between(Some("1"), None)`, `Err(InvalidOperation)` when `prev >= next` or `'0'`-terminated, and 200 sequential prepends/appends preserving strict lexicographic order + non-`'0'` termination.
- `document_projection_tests.rs`:
  - `create_document`, `add_node`, `edit_node_body`, `rename_node` (including blank-title `InvalidOperation` and unchanged no-op skip), `delete_node_subtree` (cascading visible subtree), `move_node` (rejecting self/descendant `InvalidMoveCycle`, `after_sibling == node_id` `InvalidOperation`, and normalizing tied `order_key` runs), `reorder_node` (rejecting `prev_sib == node_id`, `next_sib == node_id`, `pos(prev_sib) >= pos(next_sib)` `InvalidOperation`, and normalizing tied runs).
  - **`project_tree_none_does_not_flush_pending_ops` (Review Focus #1):** Mutate `edit_node_body` without `flush_commit()`, call `project_tree(None)` -> assert live text reflected, `tree.has_uncommitted_ops == true`, and `doc.last_committed_heads()` unchanged until `flush_commit()` (`has_uncommitted_ops == false`, new head).
  - Concurrent 2-node move cycle (`X <-> Y`), 3-node move cycle (`X -> Y -> Z -> X`), concurrent subtree delete + child add rescue, and concurrent delete + move-out of pre-existing child (`ADR-0003` boundary).

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-core --test order_key_tests --test document_projection_tests`
Expected: FAIL (unimplemented modules).

- [ ] **Step 3: Implement `order_key.rs`, `document.rs`, and `projection.rs` per `ADR-0002`, `ADR-0003`, and `Data-Model.md`**

Key invariants:
- `project_tree(&self, at_heads)` uses ONLY `&self` (`ReadDoc` `keys`/`get`/`text` when `None`, `validate_heads` + `*_at` when `Some`, and `self.doc.pending_ops() > 0` + `self.last_committed_heads.clone()`—never `AutoCommit::get_heads(&mut self)`).
- `WeftDocument` sets `last_committed_heads` in `create_document`, `open_document`, `empty_for_sync`, `flush_commit`, `heads`, and `receive_sync_message`.
- `empty_for_sync` initializes `AutoCommit::new().with_actor(local_actor)` without creating conflicting root `nodes`/`actors`/`checkpoints` `ObjId`s.

- [ ] **Step 4: Run tests, clippy, and fmt, then commit**

Run:
```powershell
cargo test -p weft-core; if ($LASTEXITCODE -ne 0) { throw "test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```
Expected: All pass with 0 failures and 0 warnings.

Commit:
```powershell
git add crates/weft-core/src/ crates/weft-core/tests/
git commit -m "feat(core): implement fractional indexing, WeftDocument CRUD, and 3-phase tree projection"
```

---

### Task 3: History Bounds, Rationale Checkpoints, Attribution & Hybrid Semantic Diff Engine

**Files:**
- Create: `crates/weft-core/src/attribution.rs`
- Create: `crates/weft-core/src/diff.rs`
- Modify: `crates/weft-core/src/document.rs`
- Modify: `crates/weft-core/src/lib.rs`
- Test: `crates/weft-core/tests/attribution_tests.rs`
- Test: `crates/weft-core/tests/semantic_diff_tests.rs`

**Interfaces:**
- Consumes: `WeftDocument`, `ProjectedTree`, `automerge::{Change, ReadDoc, CommitOptions}`
- Produces: `WeftDocument::{add_rationale_checkpoint, get_checkpoints, changes_between, compute_digest}` matching `Component-Design.md` §2.5, `ADR-0004`, `ADR-0006`, `ADR-0007`, `Identity-and-Attribution.md`, and `Review-and-Semantic-Diff-Design.md`.

- [ ] **Step 1: Write failing tests in `attribution_tests.rs` and `semantic_diff_tests.rs`**

Cover:
- `attribution_tests.rs`:
  - `validate_heads` returns `Err(WeftError::InvalidHeads { .. })` on bogus/unknown `ChangeHash` in `project_tree(Some(&bad))`, `get_checkpoints(Some(&bad))`, `changes_between`, and `compute_digest`.
  - `add_rationale_checkpoint` rejects whitespace-only notes (`EmptyRationaleNote`), converts `CommitOptions::with_time(created_at_ms / 1000)` while preserving exact `created_at_ms` in `CheckpointRecord`, and both `get_checkpoints(None)` and `get_checkpoints(Some(&historical_heads))` (`list_range_at`) return expected records.
  - `changes_between` across diverged `H_A || H_C` branches returns strictly `Ancestors(end) \ Ancestors(start)` without leaking pre-join `H_A` commits.
  - Actor directory: normalized trim+Unicode-case collision (`"Sam"` and `"  sam "`) disambiguates both with `(<short-id>)`; missing actor emits `"Unknown actor (<short-id>)"` (`is_unknown_actor == true`) even when commit carries synthetic `Change::author()` bytes.
- `semantic_diff_tests.rs`:
  - Isolated `Add`, `Delete` (subtree), `Rename`, `Edit` (multi-line excerpt), `Move` (old/new path chains), `Reorder` (same-parent sibling reorder), and solo-local edit exclusion (`FR-025`, `solo_local_nodes_excluded`).
  - Compound multi-step (`[Add, Rename]`, `[Add, Edit, Delete]`) and multi-author conflicts (`is_compound_or_conflict == true`), LWW-overridden concurrent title write (`T_before == T_after` still surfaces Peer C's `Rename`), `SC-E03` tombstoned child concurrent `Move` (`{Delete, Move}` with `new_path` via `last_parent_id`), 3-node cycle (`X -> Y -> Z -> X`) contributor path walk capturing all cycle actors, and `(start_heads..end_heads] ∩ Δ` rationale matching (`Provided` vs `NotProvided`) plus tombstoned `DiffEntry::current_path`.

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-core --test attribution_tests --test semantic_diff_tests`
Expected: FAIL.

- [ ] **Step 3: Implement `attribution.rs`, `diff.rs`, and wire `WeftDocument` methods**

Ensure `add_rationale_checkpoint` flushes/updates `self.last_committed_heads = self.doc.get_heads()` after committing the checkpoint entry, and `compute_digest` takes `&mut self` (materializing `checkpoints` and `actors` before invoking `changes_between`).

- [ ] **Step 4: Run tests, clippy, and fmt, then commit**

Run:
```powershell
cargo test -p weft-core; if ($LASTEXITCODE -ne 0) { throw "test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```
Expected: All pass with 0 failures and 0 warnings.

Commit:
```powershell
git add crates/weft-core/src/ crates/weft-core/tests/
git commit -m "feat(core): implement checkpoints, attribution, and hybrid semantic diff engine"
```

---

### Task 4: `.weft` v1 Archive, Atomic `FsLocalStore`, `WeftService<S>` & Lock-Free `ServiceSyncSession<S>`

**Files:**
- Create: `crates/weft-core/src/archive.rs`
- Create: `crates/weft-core/src/fs_store.rs`
- Create: `crates/weft-core/src/service.rs`
- Create: `crates/weft-core/src/sync_session.rs`
- Modify: `crates/weft-core/src/document.rs`
- Modify: `crates/weft-core/src/lib.rs`
- Test: `crates/weft-core/tests/archive_and_fs_store_tests.rs`
- Test: `crates/weft-core/tests/service_and_sync_tests.rs`

**Interfaces:**
- Consumes: `WeftDocument`, `LocalStore`, `SyncTransport`, `SyncRoundHandler`
- Produces: `WeftDocument::{export_weft, import_weft}`, `FsLocalStore`, `WeftService<S>`, `ServiceSyncSession<S>` matching `Component-Design.md` §2.5, `ADR-0005`, and `Persistence-and-Transport.md`.

- [ ] **Step 1: Write failing tests in `archive_and_fs_store_tests.rs` and `service_and_sync_tests.rs`**

Cover:
- `archive_and_fs_store_tests.rs`:
  - `.weft` v1 export (`include_local_last_seen = false` strips `optional_local_last_seen_heads`; `true` preserves it); `import_weft` rejects bad `format` (`ArchiveDecodeError`), unsupported `schema_version` (`UnsupportedArchiveVersion`), invalid embedded heads (`InvalidHeads`), and duplicate `DocumentAlreadyExists` without overwriting disk.
  - `FsLocalStore`: isolated `<root>/docs/<doc_id>/` directories, bijective hex `peer_key` (`[::1]:9000`), startup `*.tmp.*` sweep leaving committed files intact, persistence roundtrip across fresh `FsLocalStore::new`, and corrupted `sync_state` decode fallback.
- `service_and_sync_tests.rs`:
  - `MissingLocalProfile` guards on `create_document`, `add_node`..`reorder_node`, `compute_digest`, `mark_reviewed`, `import_weft`, `open_outbound_sync_session`, `sync_with_peer`; `set_local_profile` propagates to open `active_docs` and flushes to `LocalStore`.
  - `checkpoint_baselines` defaulting in `WeftService::add_rationale_checkpoint(doc_id, None, None, note)` after debounced edits.
  - Snapshot-locked `mark_reviewed(doc_id, h1)` preserves subsequent `(h1..h2]` arrivals (`UC-032`).
  - **Lock-free-over-I/O test (Review Focus #5):** Mock `SyncTransport` inside `exchange_sync_messages` calls `service.try_lock()` and asserts lock acquisition succeeds (proving `Mutex<WeftService<S>>` is NOT held across `.await`), plus interrupted-sync recovery (`deliver_frames = 1` -> reconnect -> converge), and pre-payload `exchange_sync_messages` failure / `Drop` evicting staged `empty_for_sync` from `active_docs` and leaving zero disk artifacts.

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-core --test archive_and_fs_store_tests --test service_and_sync_tests`
Expected: FAIL.

- [ ] **Step 3: Implement `archive.rs`, `fs_store.rs`, `service.rs`, and `sync_session.rs` per `ADR-0005`, `Component-Design.md`, and `Persistence-and-Transport.md`**

Ensure `FsLocalStore` closes file handles (`drop(file)`) before bounded-retry `std::fs::rename` (and `#[cfg(unix)]` dir sync), and `WeftService::open_inbound_sync_session` checks `is_doc_shared(doc_id)` strictly before opening a session.

- [ ] **Step 4: Run full `weft-core` suite, clippy, fmt, and `cargo tree` boundary check, then commit**

Run:
```powershell
cargo test -p weft-core; if ($LASTEXITCODE -ne 0) { throw "test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
$tree = cargo tree -p weft-core | Out-String
if ($tree -match 'tauri|tokio|tungstenite|mdns-sd') { throw "Forbidden dependency in weft-core:`n$tree" }
Write-Output "TASK4_WEFT_CORE_COMPLETE_OK"
```
Expected: All tests pass, zero warnings, `TASK4_WEFT_CORE_COMPLETE_OK`.

Commit:
```powershell
git add crates/weft-core/
git commit -m "feat(core): implement .weft archive, atomic FsLocalStore, WeftService, and lock-free sync sessions"
```

---

### Task 5: `crates/weft-eval` — Randomized 3-Replica `proptest` Convergence & Invariant Suite

**Files:**
- Modify: `Cargo.toml` (add `"crates/weft-eval"` to `members`)
- Create: `crates/weft-eval/Cargo.toml`
- Create: `crates/weft-eval/src/lib.rs`
- Create: `crates/weft-eval/src/invariants.rs`
- Create: `crates/weft-eval/tests/convergence_proptest.rs`

**Interfaces:**
- Consumes: `weft_core` (`WeftDocument`, `WeftService`, `InMemoryStore`, `ProjectedTree`, `DiffDigest`, `WeftError`)
- Produces: Reusable `assert_valid_projected_tree` & canonical convergence checkers + 9-action `proptest 1.12.0` suite (`Correctness-Evaluation.md`, `TEST-033`, `TEST-034`, `TEST-043`, `TEST-045`..`TEST-048`).

- [ ] **Step 1: Scaffold `crates/weft-eval` and write `invariants.rs` + `tests/convergence_proptest.rs`**

Pin `proptest = "1.12.0"` and `criterion = "0.8.2"` in `crates/weft-eval/Cargo.toml` (zero Tauri/Tokio/WebSocket dependencies).
Implement `assert_valid_projected_tree(&ProjectedTree)` checking all 6 invariants from `Correctness-Evaluation.md` §4.2, and `proptest!` (`ProptestConfig::with_cases(256)` for iterative test speed; documented `PROPTEST_CASES` env override for Stage 7 `>= 1,000`-case campaign):
- Drive `K` replicas (`2..=5`) with all 9 symbolic actions (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Reorder`, `Checkpoint`, `Sync`, `InterruptedSync`).
- Assert Forward vs. Mirror full-mesh convergence (identical `heads`, identical `ProjectedTree`, identical `save`/`open_document` roundtrip), plus solo-edit exclusion, unknown-actor, and snapshot-locked `mark_reviewed` oracles (`Correctness-Evaluation.md` §5).

- [ ] **Step 2: Run `convergence_proptest`, `clippy`, and `fmt`, then commit**

Run:
```powershell
cargo test -p weft-eval --test convergence_proptest -- --nocapture; if ($LASTEXITCODE -ne 0) { throw "proptest failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```
Expected: All randomized and deterministic tests pass with 0 failures and 0 warnings.

Commit:
```powershell
git add Cargo.toml Cargo.lock crates/weft-eval/
git commit -m "test(eval): add 3-replica proptest convergence and tree-invariant suite"
```

---

### Task 6: `crates/weft-eval` — Ground-Truth Diff-Accuracy Corpus (`SC-A`..`SC-F`) & Micro-F1 Harness

**Files:**
- Create: `crates/weft-eval/src/diff_accuracy.rs`
- Create: `crates/weft-eval/tests/diff_accuracy_eval.rs`
- Modify: `crates/weft-eval/src/lib.rs`

**Interfaces:**
- Consumes: `weft_eval::invariants`, `weft_core`
- Produces: Reusable `run_diff_accuracy_corpus() -> DiffAccuracyReport` (per-class P/R/F1, micro-F1, conflict-flag F1, and auxiliary oracle checks across all `24` scenarios in `Diff-Accuracy-Evaluation.md` `Categories A–F`) + automated test `diff_accuracy_eval.rs` (`TEST-038`).

- [ ] **Step 1: Write failing test `crates/weft-eval/tests/diff_accuracy_eval.rs`**

Assert that `run_diff_accuracy_corpus()` executes all scenarios across `SC-A01..A06`, `SC-B01..B04`, `SC-C01..C05`, `SC-D01..D02`, `SC-E01..E03`, and `SC-F01..F04`, emits per-class TP/FP/FN/P/R/F1, micro-F1, conflict-flag F1, and passes all auxiliary payload oracles (`Move` paths, `Rename` titles, `ContributorInfo` labels, `RationaleStatus`, and zero leaked solo-local edits).

- [ ] **Step 2: Run test to verify RED**

Run: `cargo test -p weft-eval --test diff_accuracy_eval`
Expected: FAIL.

- [ ] **Step 3: Implement `crates/weft-eval/src/diff_accuracy.rs` per `Diff-Accuracy-Evaluation.md` §§2–4**

Keep scoring honest: compute exact `TP`/`FP`/`FN` from `DiffDigest` without hardcoding fake results, and preserve ambiguity category tagging (`1..=4`).

- [ ] **Step 4: Run `diff_accuracy_eval`, clippy, and fmt, then commit**

Run:
```powershell
cargo test -p weft-eval --test diff_accuracy_eval -- --nocapture; if ($LASTEXITCODE -ne 0) { throw "diff eval failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```
Expected: All scenarios and assertions pass with 0 failures and 0 warnings.

Commit:
```powershell
git add crates/weft-eval/
git commit -m "test(eval): implement ground-truth diff-accuracy corpus and micro-F1 harness"
```

---

### Task 7: `crates/weft-eval` — `criterion 0.8.2` Benchmark Harness, Track C Probe & Stage 6a Docs Update

**Files:**
- Create: `crates/weft-eval/src/workload.rs`
- Create: `crates/weft-eval/src/bin/probe.rs`
- Create: `crates/weft-eval/benches/core_benchmarks.rs`
- Create: `docs/06-implementation/Development-Log.md`
- Create: `docs/06-implementation/Known-Limitations.md`
- Modify: `crates/weft-eval/Cargo.toml`
- Modify: `crates/weft-eval/src/lib.rs`
- Modify: `docs/00-Home.md`
- Modify: `docs/00-project/Open-Questions-and-Assumptions.md`
- Modify: `docs/00-project/Change-Log.md`

**Interfaces:**
- Consumes: `weft_core`, `Performance-Evaluation.md` (`W_50_100`..`W_2000_10000`)
- Produces: Deterministic `3×3` fixture generator, `criterion 0.8.2` Track A benchmarks (`[[bench]] name = "core_benchmarks" harness = false`), Track C isolated `probe` binary (`doc.automerge`, `.weft`, `order_key` Med/Max, OS peak RSS), Stage 6a implementation logs, and locked `Cargo.lock` pins in `OQ-06`.

- [ ] **Step 1: Implement `workload.rs`, `src/bin/probe.rs`, and `benches/core_benchmarks.rs`**

- `workload.rs`: Deterministic seeded fixture generator parameterized by `(nodes, changes)` covering `50/500/2000` × `100/1000/10000`.
- `benches/core_benchmarks.rs`: `criterion_group!` / `criterion_main!` covering `project_tree_latest`, `compute_digest_tail` (`10%`/`50%`/`100%`), `sync_state_in_memory`, and `persistence_and_archive_cpu`.
- `src/bin/probe.rs`: Isolated subprocess `probe --nodes N --changes C` reporting peak RSS (`GetProcessMemoryInfo` via Windows API FFI on Windows or `/proc/self/status`/`getrusage` on Unix, with zero extra non-`std` crates if desired or minimal `libc` on Unix) + exact `doc.automerge`, `.weft`, and `order_key` Med/Max bytes (`Performance-Evaluation.md` §3.3).

- [ ] **Step 2: Run full workspace verification (`test`, `bench --test`, `probe` smoke, `clippy`, `fmt`, `cargo tree`)**

Run:
```powershell
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo bench -p weft-eval --bench core_benchmarks -- --test; if ($LASTEXITCODE -ne 0) { throw "bench smoke failed" }
cargo run -p weft-eval --bin probe -- --nodes 50 --changes 100; if ($LASTEXITCODE -ne 0) { throw "probe smoke failed" }
$tree = cargo tree -p weft-core | Out-String
if ($tree -match 'tauri|tokio|tungstenite|mdns-sd') { throw "Forbidden dependency in weft-core" }
Write-Output "STAGE6A_RUST_GATES_OK"
```
Expected: All gates pass with 0 warnings and `STAGE6A_RUST_GATES_OK`.

- [ ] **Step 3: Author `docs/06-implementation/Development-Log.md` & `Known-Limitations.md`, sync Stage 0/2/home notes, verify vault wikilinks, and commit**

- Record actual Stage 6a commits, verified `cargo test`/`clippy`/`bench --test`/`probe` outputs, and any discovered limitations/nuances (`Known-Limitations.md`); leave `Evaluation-Results.md` strictly `Pending Stage 7 Execution` (full `--release` benchmark campaign runs in Stage 7).
- Update `OQ-06` in `Open-Questions-and-Assumptions.md` with exact locked Rust `Cargo.lock` versions (`pnpm-lock.yaml` frontend pins still pending Plan 5).
- Update `docs/00-Home.md` (linking `Development-Log`, `Known-Limitations`, and Plan 3 `[[2026-12-10-stage-6a-weft-core-and-eval]]`) and `Change-Log.md`.
- Run vault wikilink audit confirming 0 broken wikilinks across all vault docs.

Commit:
```powershell
git add Cargo.lock crates/weft-eval/ docs/06-implementation/ docs/00-Home.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md
git commit -m "feat(eval): add criterion benchmark suite and record Stage 6a implementation docs"
```
