---
title: Source Register
status: Confirmed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-1
  - bibliography
  - sources
related:
  - "[[00-Home]]"
  - "[[Research-Plan]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[Documentation-Conventions]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Source Register

> **Status:** `Confirmed` (All 36 entries verified via live web queries against primary bibliographic records, DOIs, official crate and package registries, and vendor documentation; recorded access date: **`2026-12-09`** for `SRC-01`–`SRC-28` and **`2026-12-21`** for `SRC-29`–`SRC-33`, added for Stage 6e)

This register provides the single canonical bibliography (`SRC-01`–`SRC-36`) cited across [[Literature-Review]], [[Related-Systems-Review]], and downstream Stage 2–7 documents. No unverified citations appear in this register.

---

## 1. Master Inventory Table

| ID | Authors / Maintainer | Year / Version | Title | Venue / Publisher / Registry | Verified DOI / URL | Access Date | Tier |
|---|---|---|---|---|---|---|---|
| **SRC-01** | Kleppmann, Wiggins, van Hardenberg, McGranaghan | 2019 | *Local-first software: you own your data, in spite of the cloud* | ACM Onward! '19, pp. 154–178 | `10.1145/3359591.3359737` / https://www.inkandswitch.com/local-first/ | 2026-12-09 | Tier 1 |
| **SRC-02** | Shapiro, Preguiça, Baquero, Zawirski | 2011 | *Conflict-Free Replicated Data Types* | SSS 2011, Springer LNCS 6976, pp. 386–400 (INRIA RR-7687) | `10.1007/978-3-642-24550-3_29` | 2026-12-09 | Tier 1 |
| **SRC-03** | Kleppmann, Beresford | 2017 | *A Conflict-Free Replicated JSON Datatype* | IEEE TPDS, Vol. 28(10), pp. 2733–2746 | `10.1109/TPDS.2017.2697382` | 2026-12-09 | Tier 1 |
| **SRC-04** | Kleppmann, Mulligan, Gomes, Beresford | 2021 / 2022 | *A Highly-Available Move Operation for Replicated Trees* | IEEE TPDS, Vol. 33(7), pp. 1711–1724 | `10.1109/TPDS.2021.3118603` | 2026-12-09 | Tier 1 |
| **SRC-05** | Kleppmann, Howard | 2020 | *Byzantine Eventual Consistency and the Fundamental Limits of Peer-to-Peer Databases* | arXiv preprint (`arXiv:2012.00472`) | https://arxiv.org/abs/2012.00472 | 2026-12-09 | Tier 1 |
| **SRC-06** | Nicolaescu, Jahns, Derntl, Klamma | 2016 | *Near Real-Time Peer-to-Peer Shared Editing on Extensible Data Types* | ACM GROUP '16, pp. 39–49 | `10.1145/2957276.2957310` | 2026-12-09 | Tier 1 |
| **SRC-07** | Nédelec, Molli, Mostefaoui, Desmontils | 2013 | *LSEQ: an Adaptive Structure for Sequences in Distributed Collaborative Editing* | ACM DocEng '13, pp. 37–46 | `10.1145/2494266.2494278` | 2026-12-09 | Tier 1 |
| **SRC-08** | Weidner, Kleppmann | 2023 / 2025 | *The Art of the Fugue: Minimizing Interleaving in Collaborative Text Editing* | IEEE TPDS / arXiv (`arXiv:2305.00583`) | `10.1109/TPDS.2025.3611880` / https://arxiv.org/abs/2305.00583 | 2026-12-09 | Tier 1 |
| **SRC-09** | Chawathe, Rajaraman, Garcia-Molina, Widom | 1996 | *Change Detection in Hierarchically Structured Information* | ACM SIGMOD '96, pp. 493–504 | `10.1145/233269.233366` | 2026-12-09 | Tier 1 |
| **SRC-10** | Falleri, Morandat, Blanc, Martinez, Monperrus | 2014 | *Fine-grained and Accurate Source Code Differencing* | ACM/IEEE ASE '14, pp. 313–324 | `10.1145/2642937.2642982` | 2026-12-09 | Tier 1 |
| **SRC-11** | Dourish, Bellotti | 1992 | *Awareness and Coordination in Shared Workspaces* | ACM CSCW '92, pp. 107–114 | `10.1145/143457.143468` | 2026-12-09 | Tier 1 |
| **SRC-12** | Gutwin, Greenberg | 2002 | *A Descriptive Framework of Workspace Awareness for Real-Time Groupware* | Computer Supported Cooperative Work (CSCW), Vol. 11(3–4), pp. 411–446 | `10.1023/A:1021271517844` | 2026-12-09 | Tier 1 |
| **SRC-13** | Tam, Greenberg | 2006 | *A framework for asynchronous change awareness in collaborative documents and workspaces* | Int. J. Human-Computer Studies, 64(7), pp. 583–598 | `10.1016/j.ijhcs.2006.02.004` | 2026-12-09 | Tier 1 |
| **SRC-14** | Claessen, Hughes | 2000 | *QuickCheck: A Lightweight Tool for Random Testing of Haskell Programs* | ACM ICFP '00, pp. 268–279 | `10.1145/351240.351266` | 2026-12-09 | Tier 1 |
| **SRC-15** | McKelvey, Jenson, Wagner, Cook, Kleppmann | 2023 | *Upwelling: Combining real-time collaboration with version control for writers* | Ink & Switch | https://www.inkandswitch.com/upwelling/ | 2026-12-09 | Tier 3 |
| **SRC-16** | Wallace, Evan | 2019+ | *How Figma's multiplayer technology works* & *CRDT: Fractional Indexing* | Figma Engineering / MadeByEvan | https://www.figma.com/blog/how-figmas-multiplayer-technology-works / https://madebyevan.com/algos/crdt-fractional-indexing | 2026-12-09 | Tier 3 |
| **SRC-17** | Automerge Contributors | `v0.12.0` | *`automerge` Rust Crate & API Docs (MIT)* | crates.io / docs.rs / automerge.org | https://crates.io/crates/automerge / https://docs.rs/automerge/0.12.0/automerge/ | 2026-12-09 | Tier 2 |
| **SRC-18** | Automerge Contributors | 2.0+ / `0.3.0` / `0.16.0` | *Automerge 2.0 Binary Format, Performance & Repo Crates (`automerge_repo`, `samod-core`)* | automerge.org / crates.io | https://automerge.org/ / https://crates.io/crates/automerge_repo / https://crates.io/crates/samod-core | 2026-12-09 | Tier 2 |
| **SRC-19** | Tauri Programme | `v2.13.0` | *`tauri` Rust Crate & Tauri v2 Architecture Docs (Apache-2.0 OR MIT)* | crates.io / v2.tauri.app | https://crates.io/crates/tauri / https://v2.tauri.app/ | 2026-12-09 | Tier 2 |
| **SRC-20** | Proptest Contributors | `v1.12.0` | *`proptest` Rust Crate (MIT OR Apache-2.0)* | crates.io / docs.rs | https://crates.io/crates/proptest / https://docs.rs/proptest | 2026-12-09 | Tier 2 |
| **SRC-21** | Criterion.rs Contributors | `v0.8.2` | *`criterion` Rust Crate (Apache-2.0 OR MIT)* | crates.io / docs.rs | https://crates.io/crates/criterion / https://docs.rs/criterion | 2026-12-09 | Tier 2 |
| **SRC-22** | Tungstenite Contributors | `v0.30.0` | *`tokio-tungstenite` Rust Crate (MIT)* | crates.io / docs.rs | https://crates.io/crates/tokio-tungstenite / https://docs.rs/tokio-tungstenite | 2026-12-09 | Tier 2 |
| **SRC-23** | mdns-sd Contributors | `v0.22.1` | *`mdns-sd` Rust Crate (Apache-2.0 OR MIT)* | crates.io / docs.rs | https://crates.io/crates/mdns-sd / https://docs.rs/mdns-sd | 2026-12-09 | Tier 2 |
| **SRC-24** | Yjs Contributors / Jahns | 2026 docs | *Yjs Documentation: Shared Types (`Y.Map`, `Y.Array`, `Y.Text`), Subdocuments & Relative Positions* | docs.yjs.dev | https://docs.yjs.dev/getting-started/shared-types / https://docs.yjs.dev/api/shared-types | 2026-12-09 | Tier 2 |
| **SRC-25** | Git Project | 2026 docs | *Git Reference Manual: `git-diff` & `git-log`* | git-scm.com | https://git-scm.com/docs/git-diff / https://git-scm.com/docs/git-log | 2026-12-09 | Tier 2 |
| **SRC-26** | Notion Labs, Inc. | 2026 docs | *Notion Help Center: Page History & Offline Mode* | notion.com/help | https://www.notion.com/help | 2026-12-09 | Tier 2 |
| **SRC-27** | Google LLC | 2026 docs | *Google Docs Editors Help: Version History, Offline Editing & Suggesting Mode* | support.google.com | https://support.google.com/docs | 2026-12-09 | Tier 2 |
| **SRC-28** | Obsidian / Dynalist Inc. | 2026 docs | *Obsidian Help: Obsidian Sync Version History, File Recovery Plugin & Local Markdown Vault* | help.obsidian.md | https://help.obsidian.md/ | 2026-12-09 | Tier 2 |
| **SRC-29** | Haverbeke, Marijn & ProseMirror contributors | 2026 docs / `prosemirror-view` `v1.44.4` | *ProseMirror Guide* (MIT) | prosemirror.net / npm | https://prosemirror.net/docs/guide/ | 2026-12-21 | Tier 2 |
| **SRC-30** | Tiptap GmbH (ueberdosis) & contributors | `v3.35.3` | *Tiptap Editor Docs: Install the Editor; `@tiptap/*` packages* (MIT) | tiptap.dev / npm / GitHub | https://tiptap.dev/docs/editor/getting-started/install / https://github.com/ueberdosis/tiptap | 2026-12-21 | Tier 2 |
| **SRC-31** | Automerge Contributors | `v0.12.0` | *`automerge` Rich Text API: `Transactable::{mark, split_block, update_spans, update_text}` and `tests/block_tests.rs`* (MIT) | docs.rs / crates.io source | https://docs.rs/automerge/0.12.0/automerge/transaction/trait.Transactable.html | 2026-12-21 | Tier 2 |
| **SRC-32** | Litt, Lim, Kleppmann, van Hardenberg | 2022 | *Peritext: A CRDT for Collaborative Rich Text Editing* | Proc. ACM Hum.-Comput. Interact. (PACMHCI), Vol. 6, CSCW2, Article 531 | `10.1145/3555644` / https://www.inkandswitch.com/peritext/ | 2026-12-21 | Tier 1 |
| **SRC-33** | Tauri Programme | `v2.7.3` | *Tauri v2 Opener Plugin (`tauri-plugin-opener`, `@tauri-apps/plugin-opener`)* (MIT OR Apache-2.0) | v2.tauri.app / crates.io / npm | https://v2.tauri.app/plugin/opener/ | 2026-12-21 | Tier 2 |
| **SRC-34** | n0 (number 0) & iroh contributors | `v1.7.0` | *`iroh` crate: `Endpoint`, relays, hole punching, `RelayMode`* (MIT OR Apache-2.0) | docs.rs / crates.io | https://docs.rs/iroh/ | 2026-12-21 | Tier 2 |
| **SRC-35** | BLAKE3 team & contributors | `v1.8.9` | *`blake3` crate: `keyed_hash`* (CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception) | docs.rs / crates.io | https://docs.rs/blake3 | 2026-12-21 | Tier 2 |
| **SRC-36** | Rescorla, E. (IETF) | RFC 9846, July 2026 (obsoletes RFC 8446) | *The Transport Layer Security (TLS) Protocol Version 1.3*, §7.5 Exporters | IETF RFC Editor | https://www.rfc-editor.org/rfc/rfc9846 | 2026-12-21 | Tier 1 |

---

## 2. Detailed Source Entries

### Group A: Peer-Reviewed Academic Literature & Preprints (`SRC-01`..`SRC-14`)

- **SRC-01 — Kleppmann et al. (2019):** Martin Kleppmann, Adam Wiggins, Peter van Hardenberg, and Mark McGranaghan. *Local-first software: you own your data, in spite of the cloud*. Proceedings of *Onward! '19*, Athens, Greece, pp. 154–178. DOI: https://doi.org/10.1145/3359591.3359737 | URL: https://www.inkandswitch.com/local-first/ (Accessed `2026-12-09`).
  - **Relevance:** Establishes the seven ideals of local-first software (no spinners, multi-device, offline work, collaboration, longevity, privacy, user control) and identifies CRDTs as the primary enabler.
- **SRC-02 — Shapiro et al. (2011):** Marc Shapiro, Nuno Preguiça, Carlos Baquero, and Marek Zawirski. *Conflict-Free Replicated Data Types*. *13th International Symposium on Stabilization, Safety, and Security of Distributed Systems (SSS 2011)*, Grenoble, France, Springer LNCS Vol. 6976, pp. 386–400 (INRIA RR-7687, July 2011). DOI: https://doi.org/10.1007/978-3-642-24550-3_29 (Accessed `2026-12-09`).
  - **Relevance:** Formalizes Strong Eventual Consistency (SEC), join-semilattice state-based CRDTs (CvRDTs), and causal operation-based CRDTs (CmRDTs).
- **SRC-03 — Kleppmann & Beresford (2017):** Martin Kleppmann and Alastair R. Beresford. *A Conflict-Free Replicated JSON Datatype*. *IEEE Transactions on Parallel and Distributed Systems (TPDS)*, Vol. 28, Issue 10, pp. 2733–2746. DOI: https://doi.org/10.1109/TPDS.2017.2697382 (Accessed `2026-12-09`).
  - **Relevance:** Theoretical foundation behind Automerge's nested JSON-like CRDT model, causal operation logs, and multi-value conflict registers.
- **SRC-04 — Kleppmann et al. (2021/2022):** Martin Kleppmann, Dominic P. Mulligan, Victor B. F. Gomes, and Alastair R. Beresford. *A Highly-Available Move Operation for Replicated Trees*. *IEEE Transactions on Parallel and Distributed Systems (TPDS)*, Vol. 33, Issue 7, pp. 1711–1724 (online 2021, print July 2022). DOI: https://doi.org/10.1109/TPDS.2021.3118603 (Accessed `2026-12-09`).
  - **Relevance:** Core formal reference for conflict-free tree `move` operations that preserve acyclicity under concurrent reparenting via deterministic total order and undo/redo semantics.
- **SRC-05 — Kleppmann & Howard (2020):** Martin Kleppmann and Heidi Howard. *Byzantine Eventual Consistency and the Fundamental Limits of Peer-to-Peer Databases*. arXiv preprint (`arXiv:2012.00472`, Dec 2020). URL: https://arxiv.org/abs/2012.00472 (Accessed `2026-12-09`).
  - **Relevance:** Clarifies peer-to-peer causal hash-DAG trust limits when replicas are unauthenticated (`ACT-2`), grounding Weft's honest trust-boundary documentation.
- **SRC-06 — Nicolaescu et al. (2016):** Petru Nicolaescu, Kevin Jahns, Michael Derntl, and Ralf Klamma. *Near Real-Time Peer-to-Peer Shared Editing on Extensible Data Types*. *GROUP '16*, pp. 39–49. DOI: https://doi.org/10.1145/2957276.2957310 (Accessed `2026-12-09`).
  - **Relevance:** Introduces the YATA sequence CRDT underlying Yjs (`SRC-24`), supporting related-systems comparison on concurrency and shared types.
- **SRC-07 — Nédelec et al. (2013):** Brice Nédelec, Pascal Molli, Achour Mostefaoui, and Emmanuel Desmontils. *LSEQ: an Adaptive Structure for Sequences in Distributed Collaborative Editing*. *ACM DocEng '13*, pp. 37–46. DOI: https://doi.org/10.1145/2494266.2494278 (Accessed `2026-12-09`).
  - **Relevance:** Analyzes adaptive variable-size dense identifier allocation in sequence ordering, directly relevant to bounding `order_key` growth (`OQ-04`).
- **SRC-08 — Weidner & Kleppmann (2023/2025):** Matthew Weidner and Martin Kleppmann. *The Art of the Fugue: Minimizing Interleaving in Collaborative Text Editing*. *IEEE TPDS* (`arXiv:2305.00583`). DOI: https://doi.org/10.1109/TPDS.2025.3611880 | URL: https://arxiv.org/abs/2305.00583 (Accessed `2026-12-09`).
  - **Relevance:** Formalizes non-interleaving guarantees for concurrent collaborative text sequences (`edit` convergence on node `body`).
- **SRC-09 — Chawathe et al. (1996):** Sudarshan S. Chawathe, Anand Rajaraman, Hector Garcia-Molina, and Jennifer Widom. *Change Detection in Hierarchically Structured Information*. *ACM SIGMOD '96*, pp. 493–504. DOI: https://doi.org/10.1145/233269.233366 (Accessed `2026-12-09`).
  - **Relevance:** Seminal algorithm for extracting hierarchical edit scripts (`insert`, `delete`, `update`, `move`) between tree snapshots when node identity must be aligned or tracked.
- **SRC-10 — Falleri et al. (2014):** Jean-Rémy Falleri, Floréal Morandat, Xavier Blanc, Matias Martinez, and Martin Monperrus. *Fine-grained and Accurate Source Code Differencing*. *ACM/IEEE ASE '14*, Västerås, Sweden, pp. 313–324. DOI: https://doi.org/10.1145/2642937.2642982 (Accessed `2026-12-09`).
  - **Relevance:** Demonstrates why line-based text diffs misrepresent structural moves and shows how AST/tree differencing preserves move intent.
- **SRC-11 — Dourish & Bellotti (1992):** Paul Dourish and Victoria Bellotti. *Awareness and Coordination in Shared Workspaces*. *ACM CSCW '92*, Toronto, Canada, pp. 107–114. DOI: https://doi.org/10.1145/143457.143468 (Accessed `2026-12-09`).
  - **Relevance:** Establishes shared workspace awareness theory and contrasts passive shared feedback against active provider-burdening status reporting (informing Weft's optional rationale policy).
- **SRC-12 — Gutwin & Greenberg (2002):** Carl Gutwin and Saul Greenberg. *A Descriptive Framework of Workspace Awareness for Real-Time Groupware*. *Computer Supported Cooperative Work (CSCW)*, Vol. 11(3–4), pp. 411–446. DOI: https://doi.org/10.1023/A:1021271517844 (Accessed `2026-12-09`).
  - **Relevance:** Classifies real-time workspace awareness dimensions (*who, what, where*), contrasting synchronous cursor awareness with Weft's asynchronous catch-up review scope.
- **SRC-13 — Tam & Greenberg (2006):** James Tam and Saul Greenberg. *A framework for asynchronous change awareness in collaborative documents and workspaces*. *International Journal of Human-Computer Studies*, Vol. 64, Issue 7, pp. 583–598. DOI: https://doi.org/10.1016/j.ijhcs.2006.02.004 (Accessed `2026-12-09`).
  - **Relevance:** Directly frames asynchronous change awareness after absence (*what changed, where, who changed it, when, and how*) and motivates `last_seen`-anchored catch-up digests (`OBJ-4`, `OBJ-6`).
- **SRC-14 — Claessen & Hughes (2000):** Koen Claessen and John Hughes. *QuickCheck: A Lightweight Tool for Random Testing of Haskell Programs*. *ACM ICFP '00*, pp. 268–279. DOI: https://doi.org/10.1145/351240.351266 (Accessed `2026-12-09`).
  - **Relevance:** Foundational property-based testing and shrinking paradigm informing `weft-eval` randomized offline-edit convergence verification (`OBJ-5`).

### Group B: Research-Lab Reports & Algorithm Specifications (`SRC-15`..`SRC-16`)

- **SRC-15 — McKelvey et al. / Ink & Switch (2023):** Karissa Rae McKelvey, Scott Jenson, Eileen Wagner, Blaine Cook, and Martin Kleppmann. *Upwelling: Combining real-time collaboration with version control for writers*. Ink & Switch, March 2023. URL: https://www.inkandswitch.com/upwelling/ (Accessed `2026-12-09`).
  - **Relevance:** Demonstrates Automerge-backed attributed layers balancing creative privacy with explicit editorial review, highlighting the distinction between pre-merge draft layers and Weft's post-merge catch-up review.
- **SRC-16 — Wallace (2019+):** Evan Wallace. *How Figma's multiplayer technology works* (2019, https://www.figma.com/blog/how-figmas-multiplayer-technology-works) and *CRDT: Fractional Indexing* (https://madebyevan.com/algos/crdt-fractional-indexing) (Accessed `2026-12-09`).
  - **Relevance:** Documents flat-map tree representation, property-level LWW, and P2P fractional indexing with random offsets/jitter for sibling ordering (`order_key`).

### Group C: Official Rust Crate, Framework & Protocol Documentation (`SRC-17`..`SRC-23`)

- **SRC-17 — `automerge` Rust Crate (`v0.12.0`):** Automerge Contributors. Official crate metadata (`v0.12.0`, MIT License) and Rust API docs covering `AutoCommit`, `Automerge`, `ActorId`, `Author`, `CommitOptions` (`with_message`, `with_time`), `commit_with`, `get_changes`, `get_at`, `get_heads`, `fork_at`, `diff`, `diff_incremental`, `sync::State` (`encode`, `decode`), and `SyncDoc`. URLs: https://crates.io/crates/automerge | https://docs.rs/automerge/0.12.0/automerge/ | https://automerge.org/ (Accessed `2026-12-09`).
  - **Relevance:** Authoritative API baseline for `weft-core`; confirms `Author` metadata (`0.12.0`) and `CommitOptions::with_message` commit-time scope (`OQ-02`, `OQ-07`).
- **SRC-18 — Automerge Binary Format, Performance & Repo Crates:** Automerge Contributors. Automerge 2.0+ columnar binary compression benchmarks (~0.7 bytes/op on 182k-insert/77k-delete traces; ~4x–8x peak RSS reduction vs JS v1.0) plus `automerge_repo` (`v0.3.0`) and `samod-core` (`v0.16.0`) crates. URLs: https://automerge.org/ | https://crates.io/crates/automerge_repo | https://crates.io/crates/samod-core (Accessed `2026-12-09`).
  - **Relevance:** Grounds storage/memory behavior expectations (`OBJ-5`) and documents why `weft-core` uses direct `sync::State` control rather than delegating review/catch-up semantics to higher-level repo wrappers.
- **SRC-19 — `tauri` Rust Crate (`v2.13.0`):** Tauri Programme. Official crate (`v2.13.0`, Apache-2.0 OR MIT License) and Tauri v2 Architecture, IPC `#[tauri::command]`, `tauri::State` management, capability-based permissions, and desktop target docs (Windows, macOS, Linux). URLs: https://crates.io/crates/tauri | https://v2.tauri.app/ (Accessed `2026-12-09`).
  - **Relevance:** Verifies the desktop shell boundary (`OBJ-2`) isolating `weft-core` from `apps/desktop/src-tauri`.
- **SRC-20 — `proptest` Rust Crate (`v1.12.0`):** Proptest Contributors. Official crate (`v1.12.0`, MIT OR Apache-2.0 License) for strategy-based property testing and deterministic counterexample shrinking. URLs: https://crates.io/crates/proptest | https://docs.rs/proptest (Accessed `2026-12-09`).
  - **Relevance:** Selected property-testing harness for `weft-eval` convergence and tree-projection invariants (`OBJ-5`).
- **SRC-21 — `criterion` Rust Crate (`v0.8.2`):** Criterion.rs Contributors. Official crate (`v0.8.2`, Apache-2.0 OR MIT License) for statistics-driven micro-benchmarking in Rust. URLs: https://crates.io/crates/criterion | https://docs.rs/criterion (Accessed `2026-12-09`).
  - **Relevance:** Selected statistical benchmark harness for `weft-eval` scale sweeps (`OBJ-5`).
- **SRC-22 — `tokio-tungstenite` Rust Crate (`v0.30.0`):** Tungstenite Contributors. Official crate (`v0.30.0`, MIT License) providing Tokio WebSocket streams. URLs: https://crates.io/crates/tokio-tungstenite | https://docs.rs/tokio-tungstenite (Accessed `2026-12-09`).
  - **Relevance:** Reliable, in-order stream transport candidate for `weft-sync` LAN peer-to-peer Automerge sync (`SyncDoc`).
- **SRC-23 — `mdns-sd` Rust Crate (`v0.22.1`):** mdns-sd Contributors. Official crate (`v0.22.1`, Apache-2.0 OR MIT License) providing runtime-independent mDNS service discovery. URLs: https://crates.io/crates/mdns-sd | https://docs.rs/mdns-sd (Accessed `2026-12-09`).
  - **Relevance:** Optional LAN peer discovery candidate complementing mandatory manual `IP:port` connections in `weft-sync`.

### Group D: Related-Systems Official Documentation (`SRC-24`..`SRC-28`)

- **SRC-24 — Yjs Official Documentation:** Yjs Project / Kevin Jahns. Shared Types (`Y.Map`, `Y.Array`, `Y.Text`), Subdocuments (`Y.Doc`), and `Y.RelativePosition` APIs (explicitly noting shared types cannot be moved once integrated). URLs: https://docs.yjs.dev/getting-started/shared-types | https://docs.yjs.dev/api/shared-types (Accessed `2026-12-09`).
  - **Relevance:** Direct comparison benchmark against Automerge (`v0.12.0`) and Weft's structural move model.
- **SRC-25 — Git Official Reference Manual:** Git Project. `git-diff` (`-M`/`--find-renames`, `-C`/`--find-copies`) and `git-log` (`--follow`, commit message history). URLs: https://git-scm.com/docs/git-diff | https://git-scm.com/docs/git-log (Accessed `2026-12-09`).
  - **Relevance:** Reference baseline for similarity-heuristic rename detection and explicit commit-time rationale messages.
- **SRC-26 — Notion Help Center:** Notion Labs, Inc. Official documentation on Page History (timeline snapshots and full-page restore) and Offline Mode (manual per-page offline caching across plans; automatic recent/favorite caching gated to Business/Enterprise plans, synced to Notion servers). URL: https://www.notion.com/help (Accessed `2026-12-09`).
  - **Relevance:** Cloud-centred hierarchical workspace baseline identified in [[Project-Charter]] problem analysis.
- **SRC-27 — Google Docs Editors Help:** Google LLC. Official documentation on Version History, browser-cache offline editing limits (same-device/profile requirement prior to server sync), and Suggesting Mode. URL: https://support.google.com/docs (Accessed `2026-12-09`).
  - **Relevance:** Real-time cloud editor baseline illustrating offline cache fragility and synchronous-first history limitations.
- **SRC-28 — Obsidian Help:** Obsidian / Dynalist Inc. Official documentation on local Markdown vault ownership, Obsidian Sync Version History (paid server-side sync), and the device-local File Recovery core plugin (plus community Git plugin workflows). URL: https://help.obsidian.md/ (Accessed `2026-12-09`).
  - **Relevance:** Local-first plain-text/Markdown baseline lacking native CRDT convergence, structural move semantics, and peer-attributed catch-up digests.


### Group E: Stage 6e Rich-Text Editor Sources (`SRC-29`..`SRC-33`)

Added on `2026-12-21` for the Stage 6e section body editor ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]).

- **SRC-29 — ProseMirror Guide:** Marijn Haverbeke and ProseMirror contributors. *ProseMirror Guide*: documents and schemas, the editor state, transactions made of steps, and decorations. The packages are MIT-licensed (`prosemirror-view` `v1.44.4` on npm). URL: https://prosemirror.net/docs/guide/ (Accessed `2026-12-21`).
  - **Relevance:** The editor model under Weft's section body: a schema-checked document, transactions as steps (so a remote change can be applied as one minimal replace step that keeps the caret and undo history), and decorations for find highlights.
- **SRC-30 — Tiptap Editor (`v3.35.3`):** Tiptap GmbH (ueberdosis) and contributors. *Install the Editor* and the `@tiptap/core`, `@tiptap/react`, `@tiptap/pm`, `@tiptap/starter-kit`, `@tiptap/extensions` packages (`v3.35.3`, MIT License per npm registry metadata). URLs: https://tiptap.dev/docs/editor/getting-started/install | https://github.com/ueberdosis/tiptap (Accessed `2026-12-21`).
  - **Relevance:** The React bindings and extensions (StarterKit, Link, Placeholder) Weft uses over ProseMirror. Weft keeps the document in `weft-core`, so no Tiptap collaboration or cloud service is used.
- **SRC-31 — `automerge` Rich Text API (`v0.12.0`):** Automerge Contributors. The `Transactable` trait in `automerge` `v0.12.0` (MIT) lists `mark`, `unmark`, `split_block`, `join_block`, `replace_block`, `update_spans` and `update_text`; the crate's own `tests/block_tests.rs` uses block maps `{type, parents, attrs}`. URL: https://docs.rs/automerge/0.12.0/automerge/transaction/trait.Transactable.html (Accessed `2026-12-21`). The Automerge website's rich-text schema page could not be loaded on that date, so the block convention was checked against the published crate source instead.
  - **Relevance:** The storage API for native rich section text: marks and block markers in the existing body `Text`, so concurrent formatting merges with no Weft-specific merge code (`FR-036`).
- **SRC-32 — Litt, Lim, Kleppmann & van Hardenberg (2022):** Geoffrey Litt, Sarah Lim, Martin Kleppmann and Peter van Hardenberg. *Peritext: A CRDT for Collaborative Rich Text Editing*. Proceedings of the ACM on Human-Computer Interaction (PACMHCI), Vol. 6, Issue CSCW2, Article 531, November 2022. DOI: `10.1145/3555644`. Ink & Switch essay: https://www.inkandswitch.com/peritext/ (Accessed `2026-12-21`).
  - **Relevance:** Explains why inline formatting must be stored as marks anchored to characters with expand rules, rather than as markup characters in plain text, so that concurrent bold, links and edits merge as users expect. Automerge's marks follow this design.
- **SRC-33 — Tauri v2 Opener Plugin (`v2.7.3`):** Tauri Programme. *Opener* plugin docs: Rust crate `tauri-plugin-opener`, JavaScript `openUrl` from `@tauri-apps/plugin-opener` (`v2.7.3`, MIT OR Apache-2.0), and the `opener:allow-open-url` permission with glob `url` scopes. URL: https://v2.tauri.app/plugin/opener/ (Accessed `2026-12-21`).
  - **Relevance:** Lets a section link open in the system browser while the capability limits it to `http`, `https` and `mailto` URLs (`FR-035`, `AC-050`).

### Group F: Stage 6f Live Collaboration Sources (`SRC-34`..`SRC-36`)

Added on `2026-12-21` for Stage 6f ([[ADR-0011-Live-Collaboration-over-iroh]]). Crate versions and licenses are those in the workspace `Cargo.lock`, read with `cargo metadata --locked`; behaviour was checked against the crate documentation on docs.rs.

- **SRC-34 — `iroh` (`v1.7.0`):** n0 and iroh contributors. Crate documentation for `Endpoint`, relay servers and `RelayMode` (MIT OR Apache-2.0). URL: https://docs.rs/iroh/ (Accessed `2026-12-21`). The documentation states that an endpoint uses a home relay to make first contact, tries to hole-punch a direct path and falls back to relays when that fails, that relays forward only encrypted packets addressed to endpoint ids and cannot read traffic, and that n0's relays are the default.
  - **Relevance:** The transport for live documents across the LAN and the internet without a server Weft runs (`FR-037`, `NFR-013`, `RISK-15`).
- **SRC-35 — `blake3` (`v1.8.9`):** BLAKE3 team and contributors. Crate documentation for `keyed_hash`, the keyed (MAC) mode taking a 256-bit key (CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception). URL: https://docs.rs/blake3 (Accessed `2026-12-21`).
  - **Relevance:** The room proof: a keyed hash of the connection's exported keying material under the room secret (`FR-038`).
- **SRC-36 — RFC 9846 (TLS 1.3), §7.5 Exporters:** E. Rescorla, IETF, July 2026; obsoletes RFC 8446. URL: https://www.rfc-editor.org/rfc/rfc9846 (Accessed `2026-12-21`).
  - **Relevance:** Keying material exported from a TLS 1.3 session is bound to that session, so a proof computed over it cannot be replayed on another connection (`NFR-013`, `TB-6` in [[System-Context]]).
