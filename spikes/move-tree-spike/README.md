# Move-Tree & Automerge `0.12.0` Spike (**Throwaway Architectural Spike**)

> **Status:** **Throwaway Architectural Spike** (Stage 3c)  
> **Scope:** Proves `ADR-0003` (deterministic move-tree cycle resolution and concurrent delete-vs-child rescue), `ADR-0004` (in-document `checkpoints` rationale metadata with debounced `AutoCommit::commit()`), and live `automerge 0.12.0` + `proptest 1.12.0` APIs on `rustc 1.98.1`.  
> **Governance Notice:** This crate is **not** production `weft-core` code. It stays isolated in its own `[workspace]` during Stage 3c and will be retired/replaced when `crates/weft-core` is built in Plan 3.

## What This Spike Validates

1. **`automerge 0.12.0` APIs:** `AutoCommit`, `sync::State`, `SyncDoc`, `ReadDoc::get_at`, `get_heads`, `get_changes`, `ObjType::Map` / `List` / `Text`, and `CommitOptions`.
2. **Cycle Resolution (`ADR-0003`):** Concurrent cross-parent moves (`X -> Y`, `Y -> X`) across replicas converge deterministically to the same acyclic tree ordered by `(move_seq, move_actor, node_id)`.
3. **Subtree Delete vs. Concurrent Child Add/Move (`ADR-0003`):** Sequential subtree deletion cascades tombstones (`deleted = true`) to known live descendants while concurrently added or externally moved live children under the deleted parent are rescued up to the nearest surviving live ancestor or document root (`rescued = true`).
4. **Historical Snapshots & Rationale Checkpoints (`ADR-0004`):** `checkpoints` records bind `[start_heads..end_heads]` after `AutoCommit::commit()`, replicate via `sync::State`, and support `project_tree(Some(&at_heads))` and `get_changes` inspection.
5. **3-Replica Randomized Convergence (`proptest`):** 256+ randomized multi-replica operation traces (`add`, `delete`, `rename`, `edit`, `move`, `sync`) converge to identical cycle-free projected trees with no visible node beneath a tombstoned parent.

## Running

```powershell
cargo test --manifest-path spikes/move-tree-spike/Cargo.toml -- --nocapture
```
