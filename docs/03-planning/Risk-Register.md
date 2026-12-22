---
title: Risk Register
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-4
  - planning
  - risk-management
  - mitigation
related:
  - "[[00-Home]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Architecture-Overview]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Definition-of-Done]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Risk Register

> **Status:** `Proposed` (Tracks technical, operational, schedule, and human-study risks `RISK-01`..`RISK-18` across `WBS-4`..`WBS-7`; mitigations are anchored in Stage 3 ADRs and Stage 5 verification protocols.)

This register defines 18 prioritized project risks (`RISK-01`..`RISK-18`; `RISK-13` added in Stage 6d, `RISK-14` in Stage 6e, `RISK-15`..`RISK-18` in Stage 6f) covering CRDT projection edge cases, Automerge scale growth, LAN networking, institutional ethics gating, semantic diff ambiguity, cross-platform desktop packaging, crash recovery, usability study methodology, and epistemic/privacy boundaries.

---

## 1. Risk Matrix Overview

```mermaid
flowchart LR
  subgraph HIGH["High Exposure (Active Architecture and Verification Gates)"]
    R01["RISK-01: Move-Cycle and Rescue Edge Cases"]
    R05["RISK-05: Compound Diff and Multi-Peer DAG Ambiguity"]
    R04["RISK-04: Ethics OQ-05 or Template Delay"]
  end

  subgraph MED["Medium Exposure (Protocol, Persistence, and Study Controls)"]
    R02["RISK-02: Automerge History and Storage Growth"]
    R08["RISK-08: Interrupted Sync State Divergence"]
    R09["RISK-09: Windows NTFS Atomic Flush Locks"]
    R07["RISK-07: UI Scope Creep and Core Leakage"]
    R14["RISK-14: Rich-Text Scope Growth Before Stage 7"]
    R15["RISK-15: Relay Metadata and Network Reachability"]
    R16["RISK-16: Invite Code Leakage"]
    R03["RISK-03: LAN Firewall and mDNS Blocking"]
    R10["RISK-10: Participant Recruitment and Order Bias"]
    R12["RISK-12: Log Privacy and Unauthenticated Identity"]
  end

  subgraph LOW["Low Exposure (Invariant Monitoring)"]
    R06["RISK-06: Cross-OS WebView and Packaging Drift"]
    R11["RISK-11: Fractional order_key Length Growth"]
    R13["RISK-13: Accidental Local Document Deletion"]
    R17["RISK-17: Full-Mesh Growth Beyond Target Room Size"]
    R18["RISK-18: Live Work and the Study Condition"]
  end

  HIGH --> G1["M5-M7b Gates: proptest, F1 Corpus, and OQ-05"]
  MED --> G2["M5-M7b Gates: Fault Injection, IP:port, and Counterbalancing"]
  LOW --> G3["M5-M7b Gates: Lockfiles, Order Invariants, and Cross-OS Smoke"]
```

*Figure 1: Risk exposure grouping across `RISK-01`..`RISK-18` mapped to Stage 5–7 verification gates.*

---

## 2. Detailed Risk Register (`RISK-01`..`RISK-18`)

| ID | Risk Title & Description | Affected WBS / Reqs | Probability | Impact | Mitigation | Contingency | Owner Role | Trigger |
|---|---|---|---|---|---|---|---|---|
| **RISK-01** | **Move-cycle & delete-vs-child rescue corner cases:** Unforeseen concurrent move/delete interleavings across 3+ offline replicas cause cyclic parent pointers, hidden rescued descendants, or divergent `ProjectedTree` states. | `WBS-5.1`, `WBS-5.2`, `WBS-6.1`; `FR-022`, `FR-023`, `NFR-001`, `NFR-002`, `OQ-01` | Medium | Critical | Govern `project_tree` by the 3-phase total-order rule validated in `spikes/move-tree-spike/` and [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]; expand `weft-eval` `proptest` generators (`WBS-5.2`) to multi-round partitions, re-moves of rescued children, and un-tombstoned edge cases. | Isolate minimal failing seed via `proptest` shrinking, encode it as a permanent deterministic regression test, refine projection tie-break rule, and update [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] before `M5` sign-off. | Core Systems Lead | Any `proptest` counterexample or replica tree mismatch in `weft-eval`. |
| **RISK-02** | **Automerge history, memory & storage growth over long offline periods:** Accumulating 10,000+ debounced commits and replaying historical `get_at` snapshots degrades sync latency, RSS memory, or `.automerge` file size on documents near 2,000 nodes. | `WBS-5.1`, `WBS-6.2`; `FR-011`, `NFR-005`, `ASM-01` | Medium | High | Tune debounced auto-commit batching (`500 ms`–`2,000 ms` idle window) and run graduated `criterion` sweeps (`50/500/2,000` nodes × `100/1,000/10,000` changes) early in `M5`/`M7b` ([[Performance-Evaluation]]) to characterize empirical bottlenecks rather than guessing. | Enforce coarser auto-commit debounce intervals, optimize single-pass `get_at` snapshot materialization inside `compute_digest`, and document empirical scale limits transparently in `WBS-7` (`OBJ-7`). | Core Systems Lead | `criterion` sweep or RSS probe showing super-linear degradation or multi-second UI freeze at `2,000` nodes / `10,000` changes. |
| **RISK-03** | **LAN firewall or mDNS multicast blocking across OSes & VMs:** Host firewalls (Windows Defender, macOS Firewall, Linux `ufw`) or bridged/NAT VM adapters block UDP `5353` mDNS discovery or inbound WebSocket TCP ports during multi-device testing. | `WBS-5.3`, `WBS-6.4`; `FR-016`, `FR-017`, `NFR-009`, `ASM-05` | High | Medium | Treat manual `IP:port` WebSocket connection (`FR-016`) as the mandatory cross-OS baseline per [[ADR-0008-LAN-Transport-and-Frontend-Stack]] and keep `mdns-sd` (`FR-017`) strictly optional with silent fallback; document ephemeral/custom listener port configuration. | Switch test topology to explicit `IP:port` over host-only/bridged LAN interface or SSH/port-forwarded VM loopbacks, logging observed mDNS firewall blocks as an empirical cross-OS constraint. | Sync & Persistence Lead | `mdns-sd` returns zero peers on a shared subnet or TCP connect times out across two test VMs/devices. |
| **RISK-04** | **University ethics approval (`OQ-05`) or BIT304 report template delay:** Institutional review turnaround or delayed submission template stalls `WBS-6.5` usability recruitment or `WBS-7.2` formatting. | `WBS-6.5`, `WBS-7.2`; `NFR-012`, `OQ-05`, `ASM-04` | Medium | High | Submit ethics forms and consent sheets to the supervisor immediately during `M4`–`M6` in parallel with Rust/UI implementation; complete `FR-031` `SilentMerge` mode and pilot dry-runs internally on synthetic tasks without external participants. | Prioritize technical benchmarks (`WBS-6.1`–`WBS-6.4`) and complete all non-human-subject evaluation artifacts first; if ethics clearance misses the submission window, report `WBS-6.5` honestly as ethics-blocked rather than fabricating data. | Evaluation & Ethics Coordinator | Ethics clearance not confirmed prior to entering `M7b` (`WBS-6.5`). |
| **RISK-05** | **Compound semantic diff ambiguity & multi-peer DAG misattribution:** Concurrent `add`+`rename`, `move`+`edit`, or `delete`+child operations across merged DAG branches produce ambiguous facet classifications or inaccurate precision/recall/F1 scores. | `WBS-5.4`, `WBS-6.3`; `FR-027`, `FR-028`, `NFR-006`, `OQ-08` | High | High | Implement multi-facet per-node classification and multi-author `Conflict` flags per [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] and [[Review-and-Semantic-Diff-Design]]; validate early against a curated multi-peer ground-truth corpus in `weft-eval`. | Refine DAG change-filtering rules (`changes_between(doc, last_seen_heads, target_heads)`) and edge-case facet rules in `weft-core`, and report per-category confusion breakdowns transparently in `WBS-6.3` and `WBS-7`. | Core Systems Lead | Diff-accuracy oracle reports unexpected false positives/negatives or misclassified compound moves. |
| **RISK-06** | **Cross-platform WebView, Tauri v2, and native packaging drift:** Rendering, IPC, file-dialog, or TLS/WebView quirks across Windows WebView2, macOS WKWebView, and Linux WebKitGTK (or crate/npm drift) break parity. | `WBS-5.5`, `WBS-6.4`; `NFR-009`, `NFR-011`, `OQ-06` | Medium | Medium | Pin `Cargo.lock` and `pnpm-lock.yaml` at workspace init (`automerge 0.12.0`, `tauri 2.13.0`); avoid platform-specific WebView CSS/API features and run smoke builds on all three OSes before `M7b`. | Pin exact offending minor/patch dependency or gate platform-specific window styling cleanly in `src-tauri` without touching `weft-core`; record platform-specific packaging workarounds in `WBS-6.4`. | Desktop UI Lead | `tauri build` or runtime IPC/WebView layout fails on macOS or Linux after passing on Windows. |
| **RISK-07** | **Desktop UI scope creep & core/UI boundary leakage:** Feature creep toward Notion-style live cursors (rich text was moved into scope by the `2026-12-21` user decision and is tracked as `RISK-14`; this text originally read "Notion-style rich-text/live cursors"), or importing `tauri`/WebSocket types into `weft-core`, breaks architectural modularity (`NFR-008`) and schedule focus. | `WBS-5.1`, `WBS-5.5`; `NFR-008`, `ASM-03` | Medium | High | Enforce [[Scope-and-Boundaries]] exclusions at PR/task review; run `cargo tree -p weft-core` on every Rust commit per [[Definition-of-Done]]; obtain explicit user approval on UI scope via `impeccable` before building React views. | Reject out-of-scope UI widgets immediately and refactor any leaked runtime/transport helper back into `apps/desktop/src-tauri` or `crates/weft-sync`. | Desktop UI Lead | `cargo tree -p weft-core` shows `tauri`, `tokio`, `tokio-tungstenite`, or `mdns-sd`, or UI tasks propose rich-text/live-cursor work. |
| **RISK-08** | **Interrupted LAN sync state divergence or stale `sync::State`:** Network drop mid-exchange leaves peers with uneven heads, corrupted partial frame buffers, or stalled repeated sync sessions. | `WBS-5.3`, `WBS-5.4`; `FR-020`, `NFR-004` | Medium | High | Apply strict flush order (`doc.automerge` before `sync_states/<peer>.bin`) and lock-free-over-I/O `ServiceSyncSession` boundaries per [[ADR-0005-Local-Persistence-and-Crash-Recovery]] and [[Synchronization-Design]]; test simulated socket drops mid-round in `weft-sync`. | Reset corrupted peer `sync::State` safely (Automerge falls back cleanly to a fresh bloom/head exchange without losing document data) and re-run on-demand sync to convergence. | Sync & Persistence Lead | Integration fault-injection test fails to converge on reconnect after mid-transfer disconnect. |
| **RISK-09** | **Crash-safety & Windows NTFS file-locking failures during atomic flush:** Antivirus scanners or Windows file handles cause `rename` collisions or leave stale `.tmp` files when persisting `doc.automerge` or `last_seen.json`. | `WBS-5.1`, `WBS-6.4`; `FR-014`, `NFR-004`, `ADR-0005` | Medium | High | Use unique temp filenames (`<target>.tmp.<uuid>`), explicit `sync_all()`, dropped file handles before rename, and bounded Windows `ERROR_ACCESS_DENIED` / sharing-violation retries per [[Persistence-and-Transport]] §1.2; verify via fault-injection tests. | Surface recoverable `WeftError::PersistenceError` without overwriting last valid snapshot (`AC-014`), clean orphaned `.tmp.*` files on startup, and prompt retry without corrupting workspace state. | Sync & Persistence Lead | Persistence fault test fails on Windows NTFS or startup detects orphaned `.tmp.*` artifacts. |
| **RISK-10** | **Usability participant recruitment shortfall, order bias, or learning transfer:** Fewer than 8–12 volunteers sign up, or participants learn document structure in Condition A and finish Condition B faster regardless of Review Mode. | `WBS-6.5`; `NFR-012`, `FR-031`, `ASM-04` | High | Medium | Use Latin-square / AB-BA counterbalancing across two equivalent but distinct hierarchical change scenarios (`Scenario S1`, `Scenario S2`) plus a standardized warm-up tutorial ([[Usability-Study-Plan]]); recruit early once `OQ-05` clears. | Analyze period/order effects explicitly in `WBS-6.5` using paired non-parametric tests (Wilcoxon signed-rank) and honestly report sample size (`n`) and potential order confounding in `WBS-7`. | Evaluation & Ethics Coordinator | Fewer than 8 confirmed volunteers after recruitment window opens or high variance between `S1`/`S2` task times. |
| **RISK-11** | **Fractional `order_key` length blowup or sibling tie-breaking oscillation:** Repeated insertions at the same sibling slot or concurrent midpoint collisions produce overly long `order_key` strings or inconsistent sibling lists. | `WBS-5.1`, `WBS-5.2`; `FR-010`, `NFR-002`, `ADR-0002` | Low | Medium | Implement base-62 fractional midpoint indexing with deterministic random jitter and `(order_key, NodeId)` canonical sort tie-breaking per [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]; assert total ordering stability in `proptest` (`WBS-5.2`). | Increase jitter entropy bits or cap pathological test-generator depth while documenting practical key-length bounds in [[Data-Model]] and `WBS-7`. | Core Systems Lead | `proptest` detects non-transitive sibling order or `order_key` length exceeding expected bounds in stress runs. |
| **RISK-12** | **Privacy leakage in logs or unauthenticated LAN impersonation confusion:** Accidental debug logging prints node `title`/`body`/rationale strings (`NFR-010`), or users/readers mistake self-asserted `display_name` for cryptographic identity (`NFR-007`). | `WBS-5.1`–`WBS-5.5`, `WBS-7.2`; `FR-015`, `FR-028`, `NFR-007`, `NFR-010`, `ASM-02` | Low | High | Enforce structured redacted tracing helpers (`DocumentId`, `NodeId`, short `ActorId` only) verified by unit assertions and static grep audit (`AC-042`); render `Unknown actor (<short-id>)` and duplicate disambiguation per [[Identity-and-Attribution]] and state unauthenticated LAN limits explicitly. | Strip offending log fields immediately, rerun `AC-042` redaction tests, and highlight trusted-LAN limitation prominently in UI helper copy and `WBS-7` final report. | Core Systems Lead | Log audit discovers plaintext `title`/`body`/`note` strings or UI omits short `ActorId` disambiguation. |
| **RISK-13** | **Accidental or misunderstood local document deletion:** A user deletes the wrong document, expects Delete to remove it for collaborators, or is surprised when a later Sync from a peer brings it back with a fresh review frontier. | `WBS-5.6`; `FR-034`, `NFR-004`, `UC-039` | Low | High | Confirmation dialog naming the document and stating "removed from this computer only, peers keep their copies, can't be undone", initial focus on Cancel, an "Export .weft first…" option, unshare-and-flush before removal, and an atomic directory rename as the commit point ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]). | Restore from the exported `.weft` (`UC-034`) or re-download from a peer that still shares it (`UC-019`); document the fresh-frontier behaviour in [[Known-Limitations]]. | Desktop UI Lead | User report of an unintended delete, or a delete that fails after unsharing. |
| **RISK-14** | **Rich-text scope growth destabilizes the frozen build before Stage 7:** Replacing the body editor and adding native formatting (Stage 6e) introduces regressions in editing, find, sync or review; formatted bodies are damaged by a collaborator on a pre-6e build; or the frontend block mapping drifts from `weft-core`'s projection. | `WBS-5.7`; `FR-006`, `FR-035`, `FR-036`, `NFR-001`, `NFR-006`, `NFR-008` | Medium | High | Two phases with a tested checkpoint (Phase A editor first); plain-until-formatted writes so old documents, the sample file and the Stage 5 corpus never change; validation and the plain projection only in `weft-core`, mirrored by shared frontend fixtures; convergence proptest with formatting actions and corpus Category H; the full gate set before the baseline is re-recorded ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). | Revert to the Phase A commit (TipTap over plain bodies) as the frozen baseline and defer Phase C; state the same-version requirement for collaborators in [[Known-Limitations]]. | Desktop UI Lead | A failing gate after Phase C, a formatted body read back differently on two replicas, or a report of `U+FFFC` characters in a body. |
| **RISK-15** | **Relay metadata exposure and network reachability:** When no direct path exists, live traffic goes through iroh's public relays (operated by n0), which see endpoint ids, IP addresses, timing and volume though not content; networks that block UDP fall back to the relay, and networks that block both relay and UDP cannot go live. | `WBS-5.8`; `FR-037`, `NFR-013`, `NFR-014` | Medium | Medium | Live is opt-in per document; connections are end-to-end encrypted; addresses are never published to a lookup service; the people panel shows each path (local network, direct, relay) so users can tell; on-demand LAN sync remains available ([[ADR-0011-Live-Collaboration-over-iroh]] §3). | Document the exposure in [[Known-Limitations]]; a self-hosted relay URL is a later option; users who cannot accept it keep documents off live. | Sync & Persistence Lead | A collaborator reports that live never connects, or a privacy concern about relay metadata. |
| **RISK-16** | **Invite code leakage:** An invite pasted into the wrong chat or forwarded gives its holder full read and write access to the document until it is replaced; names are self-asserted, so a holder can join under any name. | `WBS-5.8`; `FR-038`, `NFR-013`, `ASM-02` | Medium | High | 256-bit random secrets proven per connection; New invite revokes earlier codes and closes current links (a guest's stopped session cannot resume on a replaced code); joins and leaves raise notices in every member's window; the invite dialog states that the code grants access ([[ADR-0011-Live-Collaboration-over-iroh]] §2). | Replace the invite and stop live; review the digest (attribution by `ActorId`) for unexpected changes; restore from a `.weft` backup if needed. | Sync & Persistence Lead | An unexpected "joined" notice, an unknown name in the people panel, or a report of a shared code. |
| **RISK-17** | **Full-mesh growth beyond the target room size:** Links grow as n·(n−1)/2 and presence fan-out as n, so rooms well above 10 members raise traffic, CPU and connection setup time. | `WBS-5.8`; `NFR-014`, `NFR-015` | Low | Medium | Change frames sent once per link without forwarding; heads announcements instead of rebroadcast; presence throttled to the latest position at most every 40 ms; UI events coalesced every 33 ms; room sizes of 2, 3 and 10 characterized in Stage 7 ([[ADR-0011-Live-Collaboration-over-iroh]] §3, §5). | State the measured room size in [[Known-Limitations]]; move to a gossip or partial-mesh topology in a later stage if needed. | Sync & Persistence Lead | Stage 7 measurements show traffic or CPU rising faster than linearly per member at 10 members. |
| **RISK-18** | **Live work changes the study condition or destabilizes the frozen build before Stage 7:** Live sync could alter what the Review vs Silent-Merge study measures, or new networking code could regress editing, sync or review. | `WBS-5.8`, `WBS-6.5`; `NFR-012`, `FR-037`, `FR-044` | Low | High | Live is opt-in and off for study tasks; on-demand sync is unchanged; base-aware writes are tested at core, command and UI level; the full gate set runs before the baseline is re-recorded, and a manual two-computer check runs before Stage 7, with a new baseline for any code fix it leads to (user decision `2026-12-22`) ([[Usability-Study-Plan]]). | Keep documents off live in the study protocol; revert to the Stage 6e baseline (`eea6e52`) if a regression appears. | Desktop UI Lead | A failing gate after Stage 6f, or a study pilot in which a document was live. |
