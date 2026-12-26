---
title: System Context
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-3
  - architecture
  - system-context
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Use-Case-Diagram]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# System Context

> **Status:** `Proposed` (Defines Weft's runtime environment, external and internal actors `ACT-1`..`ACT-5`, interface boundaries, and trust limitations in alignment with [[Stakeholders-and-Actors]], [[Scope-and-Boundaries]], and [[Architecture-Overview]].)

Weft executes on a user's local desktop workstation as an offline-first application with optional peer-to-peer synchronization over a local area network (LAN) and zero dependency on cloud servers or external authentication services. Alongside interactive desktop use, an automated evaluation harness executes headlessly against `weft-core` to verify correctness, performance, and diff accuracy (`OBJ-5`).

---

## 1. System Context Diagram (`ACT-1`..`ACT-5`)

Figure 1 situates the Weft system boundary relative to all five canonical actors defined in [[Stakeholders-and-Actors]] and [[Use-Case-Diagram]].

```mermaid
flowchart LR
  ACT1["ACT-1: Local Document User (Desktop Author and Reviewer)"]
  ACT5["ACT-5: Headless Evaluation Runner (weft-eval CLI / Harness)"]

  subgraph WEFT["Weft System Boundary (Local Workstation)"]
    DESKTOP["Weft Desktop Client (apps/desktop: React + Tauri v2 Shell)"]
    CORE["Weft Domain Core (crates/weft-core: Automerge 0.12.0, Projection, Diff, Review)"]
    SYNC["Weft Sync Adapters (crates/weft-sync: LAN WebSocket Listener/Client + Optional mDNS; LiveNode over iroh, Stage 6f)"]
    DESKTOP -->|"#[tauri::command] / snapshots"| CORE
    DESKTOP -->|"On-demand sync control; opt-in live rooms"| SYNC
    SYNC -->|"SyncTransport / SyncRoundHandler"| CORE
  end

  ACT3["ACT-3: Local Filesystem Store (Automerge Bytes, sync_states, last_seen_heads, .weft)"]
  ACT4["ACT-4: LAN TCP/WebSocket + Optional Subnet mDNS; iroh QUIC (LAN, direct internet, or encrypted relay)"]
  ACT2["ACT-2: Collaborating Peer (Remote Weft Instance on the LAN, or anywhere for live documents)"]

  ACT1 -->|"Author tree, checkpoint rationale, sync, review"| DESKTOP
  ACT5 -->|"Headless proptest, criterion, diff F1 (zero Tauri)"| CORE
  CORE -->|"Atomic LocalStore R/W (zero network)"| ACT3
  SYNC <-->|"Direct IP:port WebSocket + optional mDNS; live QUIC links after Go live or Join"| ACT4
  RELAY["iroh public relays (n0): forward encrypted packets only, Stage 6f fallback"]
  ACT4 -.->|"only when no direct path"| RELAY
  ACT4 <-->|"Symmetric Automerge sync::State + shared catalog"| ACT2
```

*Figure 1: Weft system context connecting `ACT-1`..`ACT-5`, emphasizing no Weft-operated servers (iroh relays forward only end-to-end encrypted live traffic, Stage 6f), local persistence outside shared CRDT state, and headless `ACT-5` execution directly against `weft-core`.*

---

## 2. External & Internal Actor Interfaces

| Actor ID & Name | Interaction Boundary | Primary Flows | Offline / Failure Behavior | Traceability |
|---|---|---|---|---|
| **ACT-1: Local Document User** | `apps/desktop` React UI via Tauri v2 IPC (`#[tauri::command]`) | Create/open documents, mutate nodes (`add`, `edit`, `rename`, `delete`, `move`, `reorder`), attach optional rationale checkpoints, configure local `display_name`, trigger LAN sync, inspect attributed semantic diff, navigate nodes/tombstones, invoke snapshot-locked `"Mark reviewed"`, export/import `.weft`, toggle `StudyMode` | Full authoring, local review over prior history, and `.weft` export/import remain responsive when LAN is disconnected (`NFR-003`) | `FR-001`..`FR-031`, `UC-001`..`UC-035` |
| **ACT-2: Collaborating LAN Peer** | Direct LAN peer instance over `ACT-4` (`weft-sync` protocol) | Advertises optional mDNS presence (`FR-017`), exposes session-shared document catalog (`FR-018`), exchanges Automerge `sync::State` messages bidirectionally (`FR-019`); *Stage 6f:* for a live document, invite holders on any network exchange changes continuously, with presence and activity frames (`FR-037`..`FR-043`) | If unreachable or disconnected mid-sync, local client surfaces non-blocking status (`FR-013`) and persists partial progress (`FR-020`); a live link that drops is redialled and catches up by heads announcements | `FR-016`..`FR-023`, `FR-037`..`FR-043`, `NFR-001`, `NFR-004` |
| **ACT-3: Local Filesystem Store** | `LocalStore` trait implemented on local OS storage | Stores isolated per-`DocumentId` Automerge snapshots, per-peer encoded `sync::State`, local installation profile (`LocalUserId`, `display_name`, `ActorId`), the `ActorId` of each document's copy, private `(DocumentId, LocalUserId)` `last_seen_heads`, and user-triggered `.weft` archives | Write failures abort atomically before overwriting prior committed state and emit `WeftError::PersistenceError` (`FR-014`, `NFR-004`) | `FR-002`, `FR-004`, `FR-012`, `FR-014`, `FR-024`, `FR-031`, `NFR-010` |
| **ACT-4: LAN TCP/WebSocket + Optional mDNS** | `SyncTransport` boundary implemented by `crates/weft-sync` | Primary manual `IP:port` TCP/WebSocket stream (`FR-016`); optional subnet mDNS UDP multicast discovery (`FR-017`); *Stage 6f:* iroh QUIC endpoint for live documents, created on first Go live or join (`FR-037`) | Blocked multicast or absent network never blocks manual `IP:port` sync or offline authoring (`FR-013`, `ASM-05`) | `FR-013`, `FR-016`..`FR-020`, `NFR-009` |
| **ACT-5: Headless Evaluation Runner** | Rust crate API of `crates/weft-core` (and optional `crates/weft-sync`) consumed by `crates/weft-eval` | Runs deterministic-seed `proptest` convergence/invariant schedules, `criterion` scale sweeps (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes), and precision/recall/F1 ground-truth diff evaluation | Executes completely headlessly with zero Tauri runtime or display server (`NFR-008`, `NFR-011`) | `FR-032`, `NFR-001`, `NFR-002`, `NFR-005`, `NFR-006`, `NFR-008`, `NFR-011` |

---

## 3. Trust Boundaries & Security / Integrity Assumptions

Weft operates inside a scoped academic LAN threat model (`ASM-02`, `[SRC-05]`, [[Scope-and-Boundaries]]) and documents all trust assumptions explicitly rather than implying cryptographic guarantees that do not exist (`NFR-007`):

| Trust Boundary | Boundary Crossing | Threats / Edge Cases | Architectural Control & Honest Limitation |
|---|---|---|---|
| **TB-1: Unauthenticated LAN Peer (`ACT-2` <-> `ACT-4`)** | Peer catalog requests, incoming Automerge `sync::State` byte frames, and peer `actors` directory records cross from the LAN into `weft-sync` and `weft-core` | 1. Spoofed or colliding `display_name` values (`[SRC-05]`)<br>2. Skewed device-local `timestamp` values<br>3. Unshared workspace document leakage<br>4. Malformed network frames or invalid Automerge payloads | **Control:** Unshared workspace documents are strictly excluded from the peer catalog (`FR-018`); incoming frames are bounded/validated and passed through Automerge decoding with typed `WeftError::ProtocolError` / `CrdtError` rejection rather than panicking; duplicate display names are disambiguated with short `ActorId` suffixes and unmapped actors display `Unknown actor (<short-id>)` (`FR-028`).<br>**Honest Limitation (`Confirmed`):** Without accounts or PKI (`Out of scope`), Weft treats all peers on the user's selected LAN endpoint as trusted collaborators (`ASM-02`); attribution provides workspace awareness, **not** cryptographic proof of authorship. |
| **TB-2: Local Filesystem Storage (`weft-core` <-> `ACT-3`)** | Automerge bytes, encoded `sync::State`, `LocalProfile`, `last_seen_heads`, and `.weft` import/export archives cross OS disk I/O | 1. Process crash or power loss mid-write causing torn checkpoints<br>2. Leakage of private `last_seen_heads` into shared CRDT history<br>3. Malformed or incompatible `.weft` import files | **Control:** Writes use atomic temp-file + flush + rename ordering (`ADR-0005`); `last_seen_heads` and `sync::State` live in separate local state files completely outside the Automerge document (`FR-012`); `.weft` peer exports strip `last_seen_heads` by default and validate envelope schema/version (`WeftError::ArchiveDecodeError` / `UnsupportedArchiveVersion`).<br>**Limitation:** Confidentiality at rest relies on OS user-account filesystem permissions rather than built-in file encryption. |
| **TB-3: Tauri Webview <-> Rust Core (`apps/desktop`)** | User inputs and rendered document/digest JSON DTOs cross Tauri v2 IPC (`#[tauri::command]`) | 1. Untrusted webview access to arbitrary OS filesystem/network APIs<br>2. Desynchronized UI review state skipping mid-review arrivals | **Control:** Tauri v2 capability configuration restricts the frontend strictly to explicit Weft IPC commands (`[SRC-19]`), plus, since Stage 6e, the Opener plugin's `open_url` scoped to `http://*`, `https://*` and `mailto:*`, so a link in section text can only hand a web or email address to the system browser or mail app, and only on Ctrl/Cmd+click ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §6, `[SRC-33]`); the authoritative `target_heads` snapshot is pinned in Rust/IPC response so `"Mark reviewed"` advances `last_seen_heads` strictly to the reviewed `target_heads` (`FR-030`). |
| **TB-4: No External Cloud / Zero Telemetry** | Boundary between local workstation/LAN and the public Internet | Unintended outbound connections, hidden telemetry, or content leakage in diagnostic logs | **Control:** Zero cloud clients or telemetry SDKs exist in dependencies (`NFR-010`). Default diagnostic logs omit node `title`, `body`, and rationale `note` strings (`AC-042`). *Amended `2026-12-21` (Stage 6f): the only internet traffic is that of documents the user put live or joined (TB-6); this row originally also said no external relays exist.* *Amended `2026-12-25`: and the daily look for a newer version at Weft's release page on GitHub, which can be turned off. An update is installed only when its signature fits Weft's own key and the version it says it is ([[Releasing]] §4).* |
| **TB-6: Live Collaborators over the Internet (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]])** | QUIC connections to invite holders, directly or through iroh's public relays | 1. Leaked invite code<br>2. Relay operator observing metadata<br>3. Malformed frames from a member<br>4. Replay of a proof on another connection | **Control:** No document data before both sides prove the room secret with a keyed hash bound to the connection's TLS exporter; New invite revokes old codes; QUIC/TLS 1.3 end to end, so relays forward ciphertext; frames are size-bounded and decoded with typed `ProtocolError`s; no address publishing.<br>**Honest Limitation:** relays see endpoint ids, IP addresses, timing and volume; an invite is a bearer secret, not an identity, and names stay self-asserted (`ASM-02`, `RISK-15`, `RISK-16`). |
| **TB-5: Headless & Study Evaluation (`ACT-5`)** | Synthetic test data vs. human usability study sessions | Non-reproducible benchmark runs or premature human-subject data collection | **Control:** `weft-eval` pins lockfiles and RNG seeds (`NFR-011`); human usability trials (`NFR-012`, `UC-035`) remain strictly gated behind university/supervisor ethics clearance (`OQ-05`). |
