---
title: Literature Review
status: Confirmed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-1
  - literature-review
  - crdt
  - automerge
related:
  - "[[00-Home]]"
  - "[[Research-Plan]]"
  - "[[Source-Register]]"
  - "[[Related-Systems-Review]]"
  - "[[Project-Charter]]"
  - "[[Project-Glossary]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[2026-12-09-weft-design]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
---

# Literature Review

> **Status:** `Confirmed` (Verified against primary literature and `2026-12-09` official API documentation in [[Source-Register]])

This review synthesizes verified primary literature and current Rust/framework specifications across all seven Stage 1 research domains (`RQ-1`–`RQ-7` in [[Research-Plan]]). Throughout every section, **Source Evidence** (`Confirmed` facts from `[SRC-*]`) is explicitly separated from **Implication for Weft** (`Proposed`, `Assumption`, or `Open question` engineering consequences).

---

## 1. Local-First Software Principles and Trade-Offs

### Source Evidence
Kleppmann et al. (`[SRC-01]`) formalize **local-first software** around seven ideals: fast local responsiveness without network round-trips, multi-device availability, full offline work capability, seamless collaboration, long-term data longevity independent of vendor uptime, enhanced user privacy, and primary user ownership/control of data. They argue that cloud-centric tools invert ownership—even when caching copies offline, the authoritative state resides on provider servers (`[SRC-01]`). To reconcile offline autonomy with multi-user collaboration, they identify Conflict-free Replicated Data Types (CRDTs) as the architectural foundation (`[SRC-01]`).

However, Kleppmann and Howard (`[SRC-05]`) establish fundamental trust limits in decentralized peer-to-peer databases: while hash-chained causal DAGs detect equivocation and preserve eventual consistency in the presence of honest-but-faulty replicas under cryptographic signatures, unauthenticated peers or compromised local clocks cannot establish cryptographic non-repudiation (`[SRC-05]`). In parallel, McKelvey et al. (`[SRC-15]`) note that always-on synchronization exposes work-in-progress immediately ("the fishbowl effect"), showing that local-first editors benefit from separating private authoring cadence from deliberate sharing and review (`[SRC-15]`).

### Implication for Weft
- **Confirmed foundation (`OBJ-3`, `OBJ-4`):** Weft places primary Automerge storage on the user's device with zero cloud dependency ([[Scope-and-Boundaries]]), supporting full offline authoring (`add`, `delete`, `rename`, `edit`, `move`).
- **On-demand sync cadence (`Proposed`):** Aligning with `[SRC-01]` and `[SRC-15]`, Weft defaults to user-triggered LAN sync rather than continuous background streaming, avoiding mid-typing disruption and producing discrete catch-up review snapshots.
- **Explicit trust honesty (`Confirmed` limitation):** Because accounts, PKI, and cryptographic signatures are `Out of scope` ([[Stakeholders-and-Actors]]), `[SRC-05]` confirms Weft must frame `display_name` and device-local timestamps strictly as collaborative visibility aids rather than cryptographic proof of authorship.

---

## 2. CRDT Fundamentals Relevant to Offline Collaboration and Convergence

### Source Evidence
Shapiro et al. (`[SRC-02]`) define **Strong Eventual Consistency (SEC)**: any two replicas that have received the same set of updates (in arbitrary order, even across partitions) are guaranteed to reach identical states without central coordination (`[SRC-02]`). They categorize CRDTs into:
- **State-based CRDTs (CvRDTs):** Replicas exchange states (or delta states) merged via a join-semilattice operation that is commutative, associative, and idempotent (`[SRC-02]`).
- **Operation-based CRDTs (CmRDTs):** Replicas disseminate operations assuming reliable causal delivery (`[SRC-02]`).

For composite JSON documents, Kleppmann and Beresford (`[SRC-03]`) extend CRDTs to nested maps and ordered lists, preserving concurrent updates through causal operation histories and multi-value conflict registers rather than silently discarding concurrent scalar assignments (`[SRC-03]`).

For ordered sequences and plain text, sequence CRDT research reveals two design constraints relevant to Weft:
1. **Text interleaving:** Weidner and Kleppmann (`[SRC-08]`) show that naive sequence CRDTs can interleave characters when two authors insert text concurrently at the same position, and prove that **Fugue** minimizes interleaving while preserving convergence (`[SRC-08]`). Similarly, Nicolaescu et al. (`[SRC-06]`) establish YATA's intention-preserving peer-to-peer insertion rules (`[SRC-06]`).
2. **Dense identifier growth in ordered lists:** Nédelec et al. (`[SRC-07]`) show in LSEQ that fractional or tree-based positional identifiers can grow monotonically across repeated insertions unless an adaptive allocation strategy bounds bit/character length (`[SRC-07]`). Wallace (`[SRC-16]`) documents how **fractional indexing** enables lexicographically sortable sibling keys (`order_key`) in flat tree models and demonstrates that peer-to-peer deployments require random jitter/offsets plus deterministic tie-breakers when peers insert concurrently between identical bounds (`[SRC-16]`).

### Implication for Weft
- **Delegated CRDT convergence (`Confirmed`):** Per [[Scope-and-Boundaries]], Weft does not reimplement CRDT state merging (`[SRC-02]`, `[SRC-03]`); Automerge provides the underlying causal DAG, character-level `Text` merging (`edit`), and register convergence.
- **Fractional sibling ordering (`Open question` `OQ-04`):** Because flat node maps do not rely on a single shared list CRDT across parents, sibling ordering requires a bounded fractional `order_key` plus deterministic tie-breaking (`NodeId` / `ActorId`) informed by `[SRC-07]` and `[SRC-16]` in Stage 3 ADR work.

---

## 3. Automerge Model, History, Sync Protocol, Actors/Authors, and Rust API (`v0.12.0`)

### Source Evidence
Official documentation (`[SRC-17]`, `[SRC-18]`) verifies that the current **`automerge` Rust crate (`v0.12.0`, MIT License)** implements Automerge's 2.0+ columnar binary engine natively in Rust:

1. **Data Model (`[SRC-17]`):** Documents organize nested `ObjType::Map`, `ObjType::List`, and `ObjType::Text` containers alongside `ScalarValue` primitives (strings, numbers, booleans, `Counter`, and Unix-epoch `Timestamp`).
2. **Storage & Memory Compression (`[SRC-18]`):** Automerge 2.0+ replaced verbose JSON logs with compressed columnar chunks (variable-length integers and RLE encoding). Reported benchmarks on a 182,315-insertion / 77,463-deletion edit trace compress full history to 184 kB (~0.7 bytes/op), while the Rust core reduced peak memory footprints ~4x–8x relative to Automerge 1.0 JS (`[SRC-18]`).
3. **Transactions & `AutoCommit` (`[SRC-17]`):** `Automerge` requires explicit `.transaction()` blocks, whereas `AutoCommit` implements `Transactable` directly, grouping operations automatically and tracking an internal diff cursor (`diff_incremental()`). Both `AutoCommit::commit_with` and `Transaction::commit_with` accept `automerge::transaction::CommitOptions` with `.with_message(impl Into<String>)` and `.with_time(i64)` (`[SRC-17]`).
4. **History DAG & Snapshot Queries (`[SRC-17]`):** Every committed change receives a content hash (`ChangeHash`), and frontier pointers (`get_heads()`) identify immutable DAG states. Documents expose:
   - `ReadDoc::get_at(obj, prop, &heads)` to inspect historical values at arbitrary snapshots;
   - `fork_at(&heads)` to branch historical state;
   - `get_changes(&have_deps)` to enumerate `Change` records missing from a given head frontier;
   - `diff(&before_heads, &after_heads)` returning low-level `Vec<Patch>` structural operations (`[SRC-17]`).
5. **Identity Metadata (`ActorId` vs. `Author`) (`[SRC-17]`):** Every `Change` records `actor_id(&self) -> &ActorId` (representing a sequential replica/editing stream via `ActorId::random()` / `set_actor`) and—newly exposed in `0.12`—`author(&self) -> Option<Author<'_>>` (an opaque user/author byte identifier configured via `with_author`), alongside `timestamp(&self) -> i64`, `message(&self) -> Option<&str>`, and `hash(&self) -> ChangeHash` (`[SRC-17]`).
6. **Transport-Agnostic Sync Protocol (`[SRC-17]`, `[SRC-18]`):** Under `automerge::sync`, each peer maintains a per-remote `sync::State` (`State::new()`, `encode(&self) -> Vec<u8>`, `decode(&[u8]) -> Result<Self, DecodeError>`) and drives `SyncDoc::generate_sync_message` / `SyncDoc::receive_sync_message` over any reliable, in-order byte stream. Higher-level crates `automerge_repo` (`v0.3.0`) and `samod-core` (`v0.16.0`) automate network plumbing (`[SRC-18]`).

```mermaid
flowchart LR
  H0["last_seen_heads (Local DB outside CRDT)"] -->|"get_at / tree projection"| T0["Projected Tree Snapshot (Before)"]
  H1["target_heads (Frozen Review Snapshot)"] -->|"get_at / tree projection"| T1["Projected Tree Snapshot (After)"]
  T0 --> SD["weft-core Semantic Diff (NodeId alignment)"]
  T1 --> SD
  DG["Automerge Change DAG (get_changes from last_seen_heads)"] -->|"actor_id / author / timestamp / message"| AT["Attribution & Rationale Extractor"]
  SD --> DG_OUT["Attributed Change Digest (What + Who + Optional Why)"]
  AT --> DG_OUT
  H2["current_heads (Includes mid-review syncs)"] -.->|"Isolated until next review"| H1
```

*Figure 1: `weft-core` hybrid diff architecture grounded in `automerge` v0.12.0 snapshot (`get_at`), history (`get_changes`), and external local checkpoint (`last_seen_heads`) isolation.*

### Implication for Weft
- **Verified API foundation (`ASM-06` refined):** `automerge` `v0.12.0` confirms all core primitives assumed by [[2026-12-09-weft-design]] (`get_heads`, `get_at`, `get_changes`, `sync::State::encode`/`decode`, `ActorId`, `CommitOptions::with_message`).
- **Critical discovery on rationale notes (`OQ-02`):** Because Automerge `Change` records are content-hashed (`ChangeHash`), `CommitOptions::with_message` attaches a message *only at commit creation time* (`[SRC-17]`). Continuous debounced auto-commits therefore finalize immutable `Change` hashes *before* a collaborator clicks "Checkpoint / Add rationale note." Stage 3 must resolve `OQ-02` by either storing a checkpoint-rationale record in the CRDT referencing `[start_heads..end_heads]` or batching uncommitted changes until explicit checkpoint/debounce boundaries.
- **Actor vs. Author choice (`OQ-07`):** With `automerge` `0.12.0` introducing `Author` alongside `ActorId`, Stage 3 must decide whether Weft binds `display_name` to an in-document `actors` map keyed by `ActorId`, populates `Author`, or uses both.
- **Direct `sync::State` over `automerge_repo` (`Proposed`):** Weft drives `sync::State` directly in `weft-core`/`weft-sync` over a reliable byte stream (e.g., WebSockets via `tokio-tungstenite` `[SRC-22]`, supplemented by optional local discovery via `mdns-sd` `[SRC-23]`) rather than delegating to `automerge_repo` (`[SRC-18]`), preserving explicit on-demand catch-up sessions, `sync::State::encode()` crash-recovery persistence, and strict `last_seen_heads` decoupling.

---

## 4. Replicated Tree Data Models and Concurrent Structural Operations

### Source Evidence
Kleppmann, Mulligan, Gomes, and Beresford (`[SRC-04]`) demonstrate why replicated hierarchies break naive CRDT composition: if Peer A moves subtree `X` under `Y` while Peer B concurrently moves `Y` under `X`, a naive Last-Writer-Wins parent register produces a disconnected cycle (`[SRC-04]`). Their formal tree-move CRDT resolves this by ordering all `move` operations in a causal total order (e.g., Lamport timestamp + actor ID) and maintaining an undo/redo operation log: whenever replaying or inserting a `move` creates a cycle, the operation becomes a safe no-op (`[SRC-04]`).

Meanwhile, official documentation for both Yjs (`[SRC-24]`) and Automerge (`[SRC-17]`) confirms that nested maps and arrays lack a native cross-parent `move` primitive: in Yjs, an integrated shared type cannot be re-integrated elsewhere without copying/recreating (`[SRC-24]`), and Automerge's nested map model treats cross-container moves as delete + re-insert, which fragments identity and loses concurrent edits (`[SRC-03]`, `[SRC-17]`). Similarly, Wallace (`[SRC-16]`) documents how Figma models scene trees via a flat object map keyed by stable object IDs with `parent_id` and fractional `order_key` properties (`[SRC-16]`).

### Implication for Weft
- **Validation of Approach 1 (`Proposed`, `OBJ-3`):** Primary literature (`[SRC-04]`, `[SRC-16]`, `[SRC-17]`, `[SRC-24]`) directly justifies Weft's flat `nodes: Map<NodeId, NodeRecord>` representation over nested Automerge maps: keeping each node at a stable UUID preserves character-level `Text` identity across `move` and `rename` operations ([[2026-12-09-weft-design]] §4).
- **Cycle-resolution & delete-rescue design (`OQ-01`):** Unlike `[SRC-04]`'s full undo/redo operation log inside the CRDT, Weft stores `parent_id` and `deleted` fields in the Automerge map and resolves cycles and orphaned children inside `weft-core`'s deterministic tree projection ([[2026-12-09-weft-design]] §5.6). Stage 3 must run a technical spike and `proptest` verification (`OQ-01`) to ensure the deterministic projection rule satisfies commutativity, acyclicity, and delete-vs-child rescue without silent data loss.

---

## 5. Semantic Tree Diffing, Asynchronous Change Awareness, and Provenance

### Source Evidence
Tree-differencing literature highlights the gap between raw byte/line diffs and user-comprehensible structural diffs:
- **Hierarchical change detection:** Chawathe et al. (`[SRC-09]`) formulate minimum-cost edit scripts (`insert`, `delete`, `update`, `move`) over ordered trees where matching nodes across snapshots is the hardest step (`[SRC-09]`). Falleri et al. (`[SRC-10]`) prove with GumTree that line-based diffs misclassify moved blocks as unrelated deletions and additions, hiding author intent unless structural matching recovers `move` actions (`[SRC-10]`).
- **Workspace & asynchronous awareness:** Dourish and Bellotti (`[SRC-11]`) define awareness as *"an understanding of the activities of others, which provides a context for your own activity"* and caution against *active* reporting mechanisms that burden authors without guaranteeing recipient relevance (`[SRC-11]`). Gutwin and Greenberg (`[SRC-12]`) systematize *real-time* workspace awareness (cursors, viewports, immediate actions), whereas **Tam and Greenberg (`[SRC-13]`)** formalize **asynchronous change awareness** for collaborators returning after absence—explicitly identifying the questions returning users must answer: *what* changed, *where* it changed, *who* changed it, *when* it occurred, and *how* it relates to prior work (`[SRC-13]`).

### Implication for Weft
- **Exact identity alignment (`Proposed`, `OBJ-4`):** Because Weft keys nodes by immutable UUID (`NodeId`) rather than path or heuristic similarity (`[SRC-09]`, `[SRC-10]`), comparing projected trees at `last_seen_heads` and `target_heads` aligns nodes with 100% identity certainty—eliminating move-vs-delete+add guesswork in the common case while still demanding careful classification for compound changes (`rename` + `move` + `edit`, `OQ-08`).
- **Low-burden optional rationale (`Proposed`):** `[SRC-11]` explains why mandatory commit messages on every keystroke would fail in document authoring: Weft auto-commits silently (`AutoCommit` / debounced commits) and makes rationale notes strictly optional ("Checkpoint / Add rationale note") while explicitly displaying when no rationale was recorded.
- **Theoretical basis for Review vs. Silent-Merge (`OBJ-6`):** Tam and Greenberg (`[SRC-13]`) directly motivate Weft's `last_seen_heads`-anchored catch-up digest and provide the CSCW evaluation framework for comparing Review Mode against Silent-Merge Mode (`OBJ-6`).

---

## 6. Collaborative & Version-Control Review Workflows and Desktop Separation

### Source Evidence
In Ink & Switch's *Upwelling* (`[SRC-15]`), McKelvey et al. combine Automerge-based real-time collaboration with Git-inspired attributed layers: writers draft in private layers and explicitly promote/review changes (`[SRC-15]`). Meanwhile, Git (`[SRC-25]`) provides explicit commit messages for rationale ("why") and post-hoc rename/copy heuristics (`git diff -M`, `git log --follow`) at a 50% default similarity threshold (`[SRC-25]`), yet leaves line-level merge conflict resolution manual and ties directory structure to filesystem paths rather than CRDT identities (`[SRC-25]`).

For desktop delivery, Tauri v2 (`[SRC-19]`, `v2.13.0`, `Apache-2.0 OR MIT`) enforces a split-process architecture isolating the Rust backend process from a native OS webview via typed asynchronous IPC (`#[tauri::command]`), managed backend state (`tauri::State<T>`), and capability-scoped permissions across Windows, macOS, and Linux (`[SRC-19]`).

### Implication for Weft
- **Post-merge catch-up vs. Upwelling pre-merge layers (`Proposed`):** While *Upwelling* (`[SRC-15]`) demonstrates the value of Automerge attribution for writers, Weft deliberately avoids long-lived pre-merge draft branches ([[Scope-and-Boundaries]] Non-Goal), favoring immediate CRDT convergence paired with local per-user `last_seen_heads` catch-up review (`target_heads` snapshot locking).
- **UI-independent core (`Confirmed`, `OBJ-2`):** Tauri v2's `#[tauri::command]` + `tauri::State` bridge (`[SRC-19]`) maps cleanly to keeping `weft-core` and `weft-sync` free of Tauri dependencies, allowing `apps/desktop/src-tauri` to remain a thin adapter and `weft-eval` to run headlessly.

---

## 7. Evaluating CRDT Systems: Property-Based Testing and Benchmarks

### Source Evidence
Claessen and Hughes (`[SRC-14]`) introduced **QuickCheck**, showing that randomized input generation paired with automated shrinking finds subtle edge-case failures in algebraic properties and state machines far more reliably than hand-written unit tests (`[SRC-14]`). In Rust, **`proptest` (`v1.12.0`, `MIT OR Apache-2.0`)** (`[SRC-20]`) implements strategy-driven generation and deterministic counterexample shrinking (`[SRC-20]`), suited to asserting CRDT commutativity, associativity, idempotence (`[SRC-02]`), and tree acyclicity (`[SRC-04]`) over randomized offline operation schedules.

For performance measurement, **`criterion` (`v0.8.2`, `Apache-2.0 OR MIT`)** (`[SRC-21]`) performs statistics-driven micro-benchmarking across parameterized inputs (`[SRC-21]`). Automerge 2.0+ benchmarks (`[SRC-18]`) demonstrate that CRDT storage and RSS memory depend nonlinearly on accumulated operation history length and payload compaction (`[SRC-18]`).

### Implication for Weft
- **Dual correctness oracle (`Confirmed`, `OBJ-5`):** Because CRDT convergence alone does not ensure semantic change reviewability ([[Project-Charter]] §2, [[Related-Systems-Review]] §4, [[2026-12-09-weft-design]] §1.2), `weft-eval` must execute separate `proptest` (`[SRC-20]`) convergence/tree-invariant properties and ground-truth semantic diff accuracy scoring (precision/recall/F1 against known operation scripts).
- **Empirical scale sweeps (`Proposed`, `NFR` baseline):** Rather than asserting unverified latency numbers upfront, `criterion` (`[SRC-21]`) benchmarks will sweep graduated workloads (e.g., `50` / `500` / `2,000` nodes and `100` / `1,000` / `10,000` changes) to characterize sync latency, memory RSS, and on-disk storage growth empirically (`ASM-01` in [[Open-Questions-and-Assumptions]]).

---

## 8. Synthesis: Literature Implications for Stage 2 & Stage 3

| Literature Finding & Source | Architectural / Requirements Implication | Target Downstream Stage |
|---|---|---|
| Local-first offline autonomy + unauthenticated P2P limits (`[SRC-01]`, `[SRC-05]`) | Zero cloud dependencies; local editing never blocks on LAN; honest trust disclaimers for self-asserted `display_name` and local timestamps | Stage 2 offline/identity FRs & NFRs; Stage 7 Limitations |
| `automerge v0.12.0` `CommitOptions::with_message` is commit-time only (`[SRC-17]`) | Post-hoc rationale checkpoints cannot mutate hashed `Change` history; requires dedicated batch-rationale schema (`OQ-02`) | Stage 3 Rationale ADR (`OQ-02`) |
| `automerge v0.12.0` introduces `Author` alongside `ActorId` (`[SRC-17]`) | Evaluate `ActorId` + `actors` map vs. `Change::author()` for contributor display (`OQ-07`) | Stage 3 Identity ADR (`OQ-07`) |
| Nested CRDT maps lack cross-parent `move` (`[SRC-04]`, `[SRC-17]`, `[SRC-24]`) | Flat `nodes` map with UUID keys + deterministic cycle-free tree projection (`OQ-01`) + fractional `order_key` (`OQ-04`) | Stage 2 structural FRs; Stage 3 Data-Model Spike & ADRs |
| Asynchronous change awareness requires *what, where, who, when* (`[SRC-13]`, `[SRC-10]`) | Local external `last_seen_heads` + frozen `target_heads` snapshot + semantic diff (`add`/`delete`/`rename`/`edit`/`move`) + Review vs. Silent-Merge evaluation | Stage 2 Review FRs; Stage 5 Usability Protocol |
| Property-based shrinking + graduated benchmarks (`[SRC-14]`, `[SRC-18]`, `[SRC-20]`, `[SRC-21]`) | Headless `weft-eval` with fixed-seed `proptest`, diff precision/recall/F1, and `criterion` scale sweeps | Stage 2 NFRs (`ACT-5`); Stage 5 Test/Benchmark Plans |

---

## 9. Addendum (2026-12-21, Stage 6e): Rich-Text Editing over a CRDT

Added when the user reversed the rich-text non-goal by dated amendment ([[Scope-and-Boundaries]] §3.1). Sections 1–8 above are unchanged.

### Source Evidence

- **Formatting as marks, not markup.** Peritext shows that inline formatting stored as markup characters or as plain ranges merges badly under concurrency (a bold span can grow over a concurrent insertion, or two overlapping formats can lose one another). It anchors each format to characters and gives each format kind an expand rule: bold grows when text is typed at its end, a link does not (`[SRC-32]`).
- **Automerge implements this.** Automerge `v0.12.0` stores marks on a `Text` (`mark`, `unmark`, with an expand rule per call) and block markers as maps embedded at placeholder characters (`split_block`, `join_block`, `replace_block`); `update_spans` writes a whole span list by diffing it against the current one (`[SRC-31]`).
- **Editor model.** ProseMirror models a document against a schema and changes it through transactions made of steps; decorations draw highlights without changing the document (`[SRC-29]`). TipTap packages ProseMirror as extensions with React bindings (`[SRC-30]`).

### Implication for Weft

- **`Proposed`:** Store formatting as Automerge marks and blocks in the existing body `Text`, never as Markdown or HTML in the string, so concurrent formatting merges by character with no Weft-specific merge code ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]).
- **`Proposed`:** Keep review in the five existing categories: a formatting-only change is an `edit` with a `formatting changed` flag, and every reader that needs a string (find, excerpts, export summaries) reads a plain projection.
- **`Proposed`:** Use ProseMirror decorations for find highlights and apply remote changes as one minimal replace step, so a peer's edit never moves the local caret or enters the local undo history.
