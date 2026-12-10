---
title: Known Limitations and Implementation Nuances
status: Active
created: 2026-12-10
updated: 2026-12-10
tags:
  - weft
  - stage-6
  - stage-6a
  - stage-6b
  - limitations
  - risk-notes
related:
  - "[[00-Home]]"
  - "[[Development-Log]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Evaluation-Results]]"
  - "[[Risk-Register]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
---

# Known Limitations and Implementation Nuances

> **Status:** `Active` (**Stage 6a & Stage 6b Observed Boundaries** — documents factual implementation boundaries, `automerge 0.12.0` API nuances, `weft-sync` LAN transport/discovery constraints, and remaining pre-Stage 7 evaluation gaps discovered during `weft-core`, `weft-eval`, and `weft-sync` construction without altering [[Evaluation-Results]] `Pending Stage 7 Execution` status.)

---

## 1. Single-Installation `local_profile.json` & Multi-Profile Scoping

- **One Profile per Store Root (`Confirmed`):** `FsLocalStore` persists a single `local_profile.json` under its configured `root_dir`, binding one `LocalUserId` and one `ActorId` per installation root (`crates/weft-core/src/fs_store.rs`, `service.rs`). Supporting distinct user profiles on the same host requires separate `root_dir` storage directories.
- **Lazy Closed-Document Actor Propagation (`Confirmed`):** Calling `WeftService::set_local_profile` updates `local_profile.json` immediately while preserving `LocalUserId` and `ActorId`, and propagates `display_name` changes into currently open `active_docs` where that actor already participates. Closed documents stored on disk retain their prior `root.actors` entry until opened and mutated again (`ensure_actor_upserted` inside `mutate_doc`).
- **Single-Actor Solo-Edit Filter in `WeftService` (`Confirmed`):** `WeftService::compute_digest` currently passes `&[actor]` (the active `LocalProfile` actor) to `WeftDocument::compute_digest` (`crates/weft-core/src/service.rs`). While `WeftDocument::compute_digest` accepts `local_actor_ids: &[ActorId]` to support historical/rotated local actors, `WeftService` does not yet maintain a multi-`ActorId` rotation history per `LocalUserId`.

---

## 2. Automerge `0.12.0` Commit Timestamp Resolution & `AUTOCOMMIT` Behavior

- **Second-Level `Change::timestamp()` Precision (`Confirmed`):** As verified in `crates/weft-core/src/attribution.rs` and `tests/attribution_tests.rs`, `automerge 0.12.0` `CommitOptions::with_time(...)` and `Change::timestamp()` store signed Unix **seconds**, whereas `CheckpointRecord::created_at_ms` and `ActorProfile` (`first_seen_ms`, `updated_at_ms`) store **milliseconds**. `add_rationale_checkpoint` passes `created_at_ms / 1000` to `CommitOptions::with_time(...)`, while preserving millisecond `created_at_ms` inside `root.checkpoints`. Commit-derived `ContributorInfo::latest_timestamp_ms` therefore has 1-second resolution (`change.timestamp().saturating_mul(1000)`), and debounced `AutoCommit::commit()` batches without explicit `with_time(...)` carry `timestamp <= 0` and yield `latest_timestamp_ms: None`.
- **Read-Only Projection Caching (`Confirmed`):** Because `AutoCommit::get_heads(&mut self)` closes open transactions, `WeftDocument::project_tree(&self, None)` relies on cached `last_committed_heads` combined with `ReadDoc::get` / `text` and `Transactable::pending_ops(&self)`. Any internal mutator that calls `AutoCommit::commit()` or `AutoCommit::set_actor(...)` while `pending_ops() > 0` closes an open transaction; `WeftDocument` synchronizes `last_committed_heads` on every commit/flush/sync boundary so `&self` projections stay accurate without prematurely flushing debounced edits.

---

## 3. Unauthenticated LAN Identity & Trust Boundaries (`ASM-02`, `NFR-007`)

- **Self-Asserted Metadata Without Cryptography (`Confirmed`):** Consistent with [[Scope-and-Boundaries]] and `ASM-02`, `display_name` values in `root.actors` and client-supplied timestamps (`created_at_ms`, `updated_at_ms`) are self-asserted over a trusted LAN without signatures, accounts, or access control.
- **Honest Fallback Ignoring `Change::author()` (`Confirmed`):** Commits authored by an `ActorId` absent from `root.actors` at `target_heads` always resolve to `"Unknown actor (<short-id>)"` (`is_unknown_actor: true`), deliberately ignoring opaque `Change::author()` bytes to prevent unattributed external metadata spoofing (`attribution_tests.rs`, `SC-F03`).

---

## 4. Scaling Observations at `2,000` Nodes (`compute_digest` & Per-Edit Projection)

- **Historical Snapshot `*_at` & Checkpoint `fork_at` Cost (`Confirmed`):** During Task 7 verification of the full 3x3 benchmark matrix in `--test` mode (`463.52s` total across all `81` benchmark checks including initial build), `compute_digest_tail` on `W_2000_*` (`2,000` live nodes, `100`–`10,000` changes) accounted for the majority of runtime. Code inspection of `crates/weft-core/src/diff.rs` and `projection.rs` confirms that `compute_digest_impl` performs per-node `ReadDoc::get_at` / `get_all_at` / `text_at` lookups across both `last_seen_heads` and `target_heads` and executes `changes_between_impl` (`AutoCommit::fork_at`) once per checkpoint in `match_checkpoints`.
- **`O(N)` Projection Validation on `WeftDocument` Mutators (`Confirmed`):** `WeftDocument::add_node`, `edit_node_body`, `rename_node`, `move_node`, and `reorder_node` invoke `self.project_tree(None)` per mutation to validate live node state and parent/sibling invariants, while `add_node` / `move_node` also scan `nodes` for `max_move_seq`. This preserves strict CRDT invariant checking during interactive edits, while `crates/weft-eval/src/workload.rs` uses a deterministic shadow-tree builder on `AutoCommit` to construct `W_2000_10000` fixtures briskly without changing `weft-core` semantics.
- **Stage 7 Attribution (`Pending`):** Exact `--release` per-cell CPU timings for all 9 matrix points (`W_50_100`..`W_2000_10000`) remain unmeasured until Stage 7 (`WBS-6.2`, `TEST-037`) and will determine empirically whether `ASM-01` (`< 2,000` nodes responsiveness) requires `fork_at`-based snapshot projection or checkpoint indexing optimizations.

---

## 5. `core_benchmarks -- --test` Smoke Filtering vs. Full Stage 7 Sweep

- **Smoke-Mode Cell Subset (`Confirmed`):** Running `cargo bench -p weft-eval --bench core_benchmarks -- --test` without overrides selects a multi-axis smoke subset (`W_50_100`, `W_50_1000`, `W_500_100`) across all four benchmark groups (`project_tree_latest`, `compute_digest_tail`, `sync_state_in_memory`, `persistence_and_archive_cpu`) so smoke verification finishes briskly. Full `cargo bench -p weft-eval` (or setting `WEFT_BENCH_CELLS=all`) executes all 9 `3x3` matrix cells (`50/500/2000` × `100/1000/10000`).

---

## 6. Debug-Profile Verification & Pending Plan 5 / Stage 7 Subsystems

- **Pre-Stage 7 Debug-Profile Scope (`Confirmed`):** All Stage 6a–6b `cargo test --workspace` suites (`82` tests total, including `256` default `proptest` cases), the Stage 6a `probe --nodes 50 --changes 100` smoke check (~`16.0 MiB` peak RSS), and the Stage 6b `lan_probe --nodes 50 --changes 100` loopback smoke check executed in debug (`dev`) builds; [[Evaluation-Results]] stays `Pending Stage 7 Execution` until full `--release` benchmarks, `>= 1,000`-case `proptest` campaigns, full Track B/C probes, and cross-OS two-host LAN runs execute in Stage 7.
- **Deferred Desktop UI, Cross-OS LAN Matrix & Study Components (`Confirmed`):** Tauri v2 + React/TypeScript/Vite desktop integration (`apps/desktop` + `tauri` / `pnpm-lock.yaml` pins in `OQ-06`, debounced auto-commit timer, and `StudyMode::SilentMerge` toggle, Plan 5), cross-OS hardware sync tests (`NFR-009`), and ethics-approved human usability trials (`OQ-05`, `NFR-012`) are not yet built or measured.

---

## 7. Ground-Truth Diff Corpus Scope (`SC-A01..SC-F04`)

- **Controlled Scenario Corpus (`Confirmed`):** The `1.0000` micro-F1 score reported by `diff_accuracy_eval` covers `24` author-designed ground-truth scenarios (`SC-A01..SC-F04`) modeling specified structural and ambiguity edge cases ([[Diff-Accuracy-Evaluation]]). It validates faithful conformance to `ADR-0007` rules on those scenarios rather than general accuracy on arbitrary unseen real-world multi-user documents, which Stage 7 empirical and usability evaluations will examine further.

---

## 8. Unauthenticated Plaintext LAN WebSocket Transport (`ws://`, `ASM-02`)

- **No TLS, Accounts, or Peer Authentication (`Confirmed`):** Consistent with [[Scope-and-Boundaries]], `ASM-02`, and [[Persistence-and-Transport]] §4, `LanSyncClient` (`crates/weft-sync/src/client.rs`) and `LanSyncServer` (`crates/weft-sync/src/server.rs`) communicate over plaintext `ws://<host>:<port>/weft/v1` without TLS (`wss://`), peer certificates, tokens, or access control lists. Any host able to reach the bound TCP port can send `CatalogRequest` (receiving `SharedDocSummary` UUIDs and titles for session-shared documents) or initiate `SyncStart` on shared documents.

---

## 9. Server-Side `inbound:{ip}` `sync_state` Keying (`Confirmed`)

- **IP-Keyed Inbound Persistence Slots (`Confirmed`):** In `crates/weft-sync/src/server.rs`, accepted `SyncStart` sessions derive `peer_key = format!("inbound:{}", remote_addr.ip())`. Two distinct peer processes connecting from the same IP address (for example, co-located processes on `127.0.0.1` or hosts behind shared NAT) share a single server-side `sync_states/<peer_key_hex>.bin` slot, whereas a roaming peer whose LAN IP changes receives a new slot. Because Automerge `sync::State` falls back safely to head negotiation, correctness and convergence are preserved, though extra sync round-trips or bytes may occur when an inbound IP changes or collides.

---

## 10. Optional `MdnsDiscovery` Multicast Fallback & Address Ranking (`ASM-05`)

- **Graceful Degradation Under Multicast Restrictions (`Confirmed`):** `MdnsDiscovery::new_enabled` (`crates/weft-sync/src/mdns.rs`) creates an `mdns-sd 0.22.1` `ServiceDaemon` over `_weft._tcp.local.` advertising only sanitized DNS-SD labels and `TXT version=1`. When OS firewall rules, VM network isolation, or restricted host environments prevent daemon startup, registration, or browsing, `MdnsDiscovery::new_enabled` degrades to `daemon: None` (`is_enabled() == false`) and emits `SyncDiagnosticEvent::MdnsFallbackDisabled { error_code: "MulticastUnavailable" }`; direct manual `IP:port` WebSocket sync remains unaffected (`ASM-05`).
- **Deterministic Multi-Interface Address Selection (`Confirmed`):** `PeerRegistry::upsert_resolved` uses `select_preferred_ip`, ranking routable IPv4 ahead of routable IPv6, loopback, and link-local addresses while discarding unspecified, multicast, and broadcast IPs. On multi-homed hosts where an advertised non-link-local interface is firewalled from the caller, users fall back to entering a reachable `IP:port` manually.

---

## 11. WebSocket `Ping` Keepalive, Frame Bounds & Loopback `lan_probe` Scope

- **Passive `Ping` Flushing & Bounded Frame Limits (`Confirmed`):** `recv_ws_payload_inner` (`crates/weft-sync/src/session.rs`) responds to inbound WebSocket `Message::Ping` frames by flushing `tungstenite`'s queued `Pong` within `io_timeout` and ignoring `Pong` frames, without transmitting unsolicited active heartbeat `Ping` frames from Weft itself. Stalls are bounded by `connect_timeout_ms`, `io_timeout_ms` (`DEFAULT_IO_TIMEOUT_MS = 10_000` ms), `MAX_SYNC_ROUNDS = 128`, and `DEFAULT_MAX_MESSAGE_BYTES = 16 MiB` (`build_ws_config`); sync messages exceeding the configured cap are rejected with `WeftError::ProtocolError`.
- **Debug Loopback `lan_probe` vs. Stage 7 Track B Matrix (`Confirmed` / `Pending`):** The Stage 6b `lan_probe --nodes 50 --changes 100` smoke verification (`dev` profile) exercises only a single-machine `127.0.0.1` loopback `W_50_100` scenario; full `--release` Track B loopback scaling (`W_50_100`..`W_2000_10000`) and physical two-host LAN trials (`NFR-009`) remain pending Stage 7 in [[Evaluation-Results]].
