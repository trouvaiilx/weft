---
title: Performance Evaluation Protocol
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-5
  - evaluation
  - performance
  - criterion
  - scalability
related:
  - "[[00-Home]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Persistence-and-Transport]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Risk-Register]]"
  - "[[Test-Strategy]]"
  - "[[Evaluation-Results]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Performance Evaluation Protocol

> **Status:** `Proposed` (Defines the graduated 3x3 workload benchmark matrix, decoupled local CPU vs. LAN transport `criterion 0.8.2` measurement procedure, isolated RSS/disk probes, and reproducibility template executed in `WBS-6.2` (`M7b`); contains **zero fabricated numeric latency or resource thresholds**.)

This protocol implements `OBJ-5`, `NFR-005`, `AC-037`, and `NFR-011` (`TEST-037`, `TEST-043`) while empirically testing `ASM-01` (responsiveness of in-memory projection and rendering under ~2,000 nodes) and monitoring `RISK-02` (Automerge history/storage growth) and `RISK-11` (`order_key` length growth).

---

## 1. Benchmark Architecture: Separating Local CPU from LAN Transport

```mermaid
flowchart LR
  GEN["Deterministic Seeded Workload Fixtures (50, 500, 2000 Nodes x 100, 1000, 10000 Changes)"] --> TA["Track A: Pure Headless CPU (criterion 0.8.2 in weft-eval)"]
  GEN --> TB["Track B: Loopback and Two-Host LAN Sync (weft-sync + FsLocalStore)"]
  GEN --> TC["Track C: Isolated Process Peak RSS and On-Disk Footprint Probe"]

  TA --> MA["Measures: project_tree, compute_digest, sync::State CPU, AutoCommit save/load, .weft"]
  TB --> MB["Measures: End-to-End WS Sync Wall Time including TCP/WS Framing and atomic sync_all"]
  TC --> MC["Measures: Peak Resident Memory (RSS), doc.automerge Bytes, sync_state Bytes, Max order_key Bytes"]
```

*Figure 1: Three-track measurement pipeline isolating `weft-core` CRDT/diff CPU cost (Track A) from OS disk/socket latency (Track B) and isolated process memory/storage growth (Track C).*

Separating Track A from Track B ensures Stage 7 analysis can attribute bottlenecks cleanly between Automerge snapshot replay (`get_at`, `get_changes`), WebSocket/TCP framing (`tokio-tungstenite 0.30.0`), and atomic filesystem flushes (`File::sync_all()`).

---

## 2. Graduated 3x3 Workload Matrix (`NFR-005`, `AC-037`)

Every benchmark suite sweeps all 9 combinations of active document size and accumulated Automerge commit history:

| Matrix ID | Live Node Count | Accumulated Commits | Offline Unreviewed Tail Windows | Tree Topology & Operation Mix |
|---|---|---|---|---|
| `W_50_100` | `50` | `100` | `10%` (`10`), `50%` (`50`), `100%` (`100`) | Depth 3–4 balanced tree; mixed `add`/`edit`/`rename`/`move`/`reorder`/`delete` (~5–10% tombstones, ~5% rationale checkpoints) |
| `W_50_1000` | `50` | `1,000` | `10%` (`100`), `50%` (`500`), `100%` (`1,000`) | Same base topology + 1,000 seeded incremental commits across 2–3 `ActorId`s |
| `W_50_10000` | `50` | `10,000` | `10%` (`1,000`), `50%` (`5,000`), `100%` (`10,000`) | Tests deep commit-DAG scaling on small tree (`RISK-02`) |
| `W_500_100` | `500` | `100` | `10%` (`10`), `50%` (`50`), `100%` (`100`) | Depth 4–5 medium project outline (`~10–15` children per section) |
| `W_500_1000` | `500` | `1,000` | `10%` (`100`), `50%` (`500`), `100%` (`1,000`) | Medium document after moderate offline collaboration |
| `W_500_10000` | `500` | `10,000` | `10%` (`1,000`), `50%` (`5,000`), `100%` (`10,000`) | Medium document under heavy offline edit history |
| `W_2000_100` | `2,000` | `100` | `10%` (`10`), `50%` (`50`), `100%` (`100`) | Upper `ASM-01` envelope (2,000 live nodes, ~100–200 tombstones) |
| `W_2000_1000` | `2,000` | `1,000` | `10%` (`100`), `50%` (`500`), `100%` (`1,000`) | Large document after sustained multi-peer absence |
| `W_2000_10000` | `2,000` | `10,000` | `10%` (`1,000`), `50%` (`5,000`), `100%` (`10,000`) | Worst-case stress corner (`ASM-01`, `RISK-02`, `RISK-11`) |

**Fixture Generation Rules:**
- Every fixture is generated deterministically from a documented fixed PRNG seed (`NFR-011`) and verified once before benchmarking to hold the exact target live node count (within deterministic generation tolerances for deletes) and exact accumulated Automerge change count (`AutoCommit::commit()` batches modeling debounced `FR-011` commits).
- Two diverged replicas (`PeerA` holding `last_seen_heads = H_0` and `PeerB` holding `H_0 + Δ_tail` commits) are pre-built outside the timed `criterion` loop (`BatchSize::PerIteration` or `iter_batched` setup clone) so fixture construction cost never pollutes sync or diff measurements.

---

## 3. Measured Operations & Metrics

### 3.1 Track A — `criterion 0.8.2` Local CPU Benchmarks (`crates/weft-eval`)

For each of the 9 workload cells, `criterion` (`--release`) measures:
1. **`project_tree_latest`:** Time for `WeftDocument::project_tree(None)` to read Automerge state, execute Phases A–C (rescue, cycle-break, sibling sort), and build `ProjectedTree`.
2. **`compute_digest_tail` (10%, 50%, 100% windows):** Time for `WeftDocument::compute_digest(&last_seen_heads, &target_heads, &local_actors)` covering dual snapshot projection, `changes_between`, patch trace inspection, checkpoint span matching, and actor attribution.
3. **`sync_state_in_memory`:** Pure CPU time and round count for two in-memory `WeftDocument` instances (pre-synchronized to `H_0`, then diverged by tail delta) to reach mutual quiescence via `generate_sync_message` / `receive_sync_message`.
4. **`persistence_and_archive_cpu`:** CPU serialization/deserialization times for `AutoCommit::save()`, `WeftDocument::open_document(...)`, `export_weft`, and `import_weft` (excluding physical disk fsync).

### 3.2 Track B — LAN Transport Wall-Clock Latency (`crates/weft-sync`)

Measured separately using `LanSyncServer` + `LanSyncClient` backed by `FsLocalStore` (`doc.automerge` + `sync_state` atomic writes):
- **Loopback (`127.0.0.1`):** Captures WebSocket framing + `std::sync::Mutex` lock-free-over-I/O scheduling + `FsLocalStore::save_doc_bytes` (`sync_all` + rename) overhead, and since `2026-12-22` the disk flush before each outgoing sync message ([[ADR-0011-Live-Collaboration-over-iroh]] §9), across representative cells (`W_50_100`, `W_500_1000`, `W_2000_1000`, `W_2000_10000`).
- **Physical Two-Host LAN (`IP:port`):** Captures real NIC/Wi-Fi/Ethernet round-trip wall time across heterogeneous test hosts (`NFR-009`), keeping network transport conditions documented separately from Track A.

### 3.2a Track D — Live Collaboration Latency and Room-Scale Cost (Stage 6f, `NFR-014`, `NFR-015`, [[ADR-0011-Live-Collaboration-over-iroh]])

Planned for Stage 7; nothing is measured yet and no threshold is set in advance.
- **Propagation latency:** an instrumented build timestamps a change at `commit_live` on the sender and at `live_receive` on each receiver (clocks aligned by a round-trip handshake before each run, alignment error reported); median and p95 per path (local network, direct internet, relay) and room size (2, 3, 10 members).
- **Room-scale cost:** per member, bytes sent and received per minute idle and while one or several members type, process CPU time and peak RSS; the number of `Presence` and `Heads` frames per minute.
- **Frontend cost:** IPC calls and React commits per incoming change with the browser preview's profiler.
- **Reporting:** with environment metadata (§4), network description (same switch, home NAT, mobile hotspot), and iroh version; never extrapolated to unmeasured room sizes.

### 3.3 Track C — Peak RSS Memory & On-Disk Byte Growth

Because running multiple `criterion` benchmarks inside one long-lived process causes heap allocator fragmentation/retention to carry across iterations, Track C executes each matrix cell inside a **fresh isolated subprocess** (`weft-eval probe --nodes N --changes C`):
- **Peak RSS (MiB):** Recorded via OS process peak working-set / resident-set APIs (`GetProcessMemoryInfo` / `WorkingSet64` on Windows, `getrusage(RUSAGE_SELF).ru_maxrss` on macOS/Linux) immediately after `open_document` -> `project_tree` -> `compute_digest` (100% tail).
- **Storage & Wire Footprint (Bytes / KiB):**
  - `doc.automerge` file size (`AutoCommit::save()`)
  - `.weft` archive payload size (`export_weft`)
  - `sync_states/<peer>.bin` size (`sync::State::encode()`)
  - Total sync payload bytes transferred (`SyncSessionOutcome::bytes_sent + bytes_received`)
  - Median and maximum `order_key` byte lengths (`RISK-11`).

---

## 4. Reproducibility Metadata & `criterion` Configuration Template (`NFR-011`)

Every Stage 7 benchmark execution (`WBS-6.2`) must run under `--release` optimization (`cargo bench -p weft-eval`) with background applications minimized and record all fields below verbatim in [[Evaluation-Results]]:

| Metadata Field | Required Specification |
|---|---|
| **Command Executed** | Exact `cargo bench -p weft-eval` and `weft-eval probe` CLI invocations |
| **Build Flags & Lockfile** | `--release` (`opt-level = 3`), Git commit SHA, `Cargo.lock` pins (`automerge 0.12.0`, `criterion 0.8.2`) |
| **Rust Toolchain** | Exact `rustc --version` and `cargo --version` output |
| **Host Hardware & OS** | Exact OS name/build, CPU model, physical/logical core count, total RAM, storage type (NVMe/SSD) |
| **`criterion` Sampling Settings** | Exact `warm_up_time`, `measurement_time`, and `sample_size` configured per group (for example, `sample_size(100)` for fast `50`/`500`-node cells and `sample_size(20)`–`50` for long `2,000`-node / `10,000`-change cells—logged truthfully per group) |
| **Reported Summary Statistics** | Median, p95 (where raw samples recorded), IQR / mean, observed min/max—never extrapolated across unmeasured cells |

> [!NOTE]
> **Zero Pre-Supposed Numeric Cutoffs:** Consistent with [[Documentation-Conventions]] §5 and [[Non-Functional-Requirements]] (`NFR-005`), no unverified target latency threshold (such as "must run in `< 50 ms`") is declared ahead of Stage 7 measurement. Empirical findings—including whether `ASM-01` holds comfortably at `2,000` nodes or reveals bottlenecks requiring future optimization—will be synthesized honestly in Stage 7 (`OBJ-7`).
