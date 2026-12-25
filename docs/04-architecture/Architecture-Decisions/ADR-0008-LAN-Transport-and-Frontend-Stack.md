---
title: "ADR-0008: LAN Transport Protocol, Optional mDNS, and Frontend Stack"
status: Proposed
created: 2026-12-09
updated: 2026-12-25
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - transport
  - tauri
  - react
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[System-Context]]"
---

# ADR-0008: LAN Transport Protocol, Optional mDNS, and Frontend Stack

## Status

`Proposed` — Establishes concrete LAN transport framing (`crates/weft-sync`), desktop shell stack (`apps/desktop`), and verified candidate crate pins resolving `OQ-06` baseline pins ([[Open-Questions-and-Assumptions]]); note that exact lockfile (`Cargo.lock`, `pnpm-lock.yaml`) patch pinning completes upon workspace initialization in Stage 6 (`NFR-011`).

---

## Context & Open Question

Weft must deliver direct peer-to-peer LAN synchronization across Windows, macOS, and Linux (`FR-016`–`FR-020`, `NFR-009`, `ASM-05`) while keeping `crates/weft-core` strictly free of async network crates and desktop webview dependencies (`NFR-008`, `AC-040`). In addition, the desktop client must support rapid, clean UI iteration (including `StudyMode::Review` vs. `StudyMode::SilentMerge` in `FR-031`, `NFR-012`) without duplicating domain logic in the frontend.

Stage 1 research ([[Source-Register]] `SRC-17`–`SRC-23`, `OQ-06`) verified the `2026-12-09` stable Rust ecosystem crates:
- `automerge = "0.12.0"` (MIT)
- `tauri = "2.13.0"` (Apache-2.0 OR MIT)
- `tokio-tungstenite = "0.30.0"` (MIT)
- `mdns-sd = "0.22.1"` (Apache-2.0 OR MIT)
- `proptest = "1.12.0"` (MIT OR Apache-2.0)
- `criterion = "0.8.2"` (Apache-2.0 OR MIT)

Meanwhile, `automerge_repo` (`0.3.0`) and `samod-core` (`0.16.0`) were evaluated as higher-level networking layers (`[SRC-18]`). Two architectural selections must be locked cleanly before Stage 3d and Stage 6: (1) the wire transport and discovery architecture implementing `SyncTransport` ([[Component-Design]] §2.4, §3), and (2) the frontend UI framework inside Tauri v2 ([[Component-Design]] §5).

---

## Decision Drivers

- **Strict Core/UI & Core/Network Separation (`OBJ-2`, `NFR-008`, `AC-040`):** `weft-core` must depend only on `automerge`, `serde`, `uuid`, and `std`—never `tokio_tungstenite`, `mdns_sd`, or `tauri`.
- **Lock-Free-Over-I/O Responsiveness (`FR-013`, `AC-013`, [[Component-Design]] §2.4, §5.1):** Slow or unreachable LAN peers must never block local document editing or hold `Mutex<WeftService<S>>` across `.await` points.
- **Cross-OS Reliability Under Restricted Multicast (`FR-016`, `FR-017`, `NFR-009`, `ASM-05`):** Manual `IP:port` TCP connections must work uniformly across Windows, macOS, Linux, and VMs even when UDP mDNS is blocked or toggled off.
- **Controlled Study Comparability & Team Ergonomics (`FR-031`, `NFR-012`, [[2026-12-09-weft-design]] §3.3):** The UI stack must cleanly support `impeccable`-guided frontend design and isolate `Review` vs. `SilentMerge` study modes cleanly in presentation components.

---

## Alternatives Considered

### Transport Alternatives (`crates/weft-sync`)

1. **`automerge_repo 0.3.0` / `samod-core 0.16.0` (`[SRC-18]`):**
   - *Trade-offs:* Automates peer storage and background document sync, *but* hides per-session catalog filtering (`FR-018`), abstracts away on-demand sync boundaries (`FR-019`), complicates synchronous atomic `sync::State` persistence hooks per round (`FR-020`, [[ADR-0005-Local-Persistence-and-Crash-Recovery]]), and requires wrapping its own storage model around `last_seen_heads`.
2. **Custom Length-Prefixed Raw `tokio::net::TcpStream` Protocol:**
   - *Trade-offs:* Removes the WebSocket upgrade dependency, *but* forces reimplementing frame delimiting, text vs. binary frame multiplexing, clean close handshakes, and connection keepalives manually.
3. **`tokio-tungstenite 0.30.0` Framed WebSocket over TCP + Optional `mdns-sd 0.22.1` (Chosen):**
   - *Trade-offs:* Adds lightweight WebSocket framing overhead on top of TCP, *but* gives battle-tested message boundaries (`Message::Text` for JSON catalog/control + `Message::Binary` for Automerge `sync::Message` payloads), clear error/close semantics (`WeftError::TransportInterrupted`), and clean decoupling behind `weft-core::SyncTransport`.

### Frontend Stack Alternatives (`apps/desktop/src`)

1. **Rust WASM Frontend (`Leptos` or `Yew`) inside Tauri:**
   - *Trade-offs:* Single-language Rust stack, *but* smaller UI component ecosystem, slower webview debugging, and incompatible with React/TypeScript UI engineering workflows (`impeccable` frontend design skill in [[2026-12-09-weft-design]] §3.3).
2. **Electron + Node.js Native Addon:**
   - *Trade-offs:* Familiar JS environment, *but* ships a heavy Chromium+Node bundle and weakens the clean Rust-owned backend boundary enforced natively by Tauri v2 (`[SRC-19]`).
3. **Tauri `2.13.0` + `Svelte`:**
   - *Trade-offs:* Minimal bundle size, *but* less familiar across the 3-student team (`E2400077`, `E2400067`, `E2400072`) and less standard ecosystem tooling compared to React/TypeScript.
4. **Tauri `2.13.0` + React + TypeScript + Vite (Chosen):**
   - *Trade-offs:* Introduces a `pnpm` frontend workspace alongside Cargo (`NFR-011`), *but* leverages Tauri v2's capability-scoped native webview + `#[tauri::command]` IPC (`[SRC-19]`), maximizes team velocity and `impeccable` React/TS compatibility, and keeps 100% of CRDT, projection, and diff logic in Rust (`NFR-008`).

---

## Decision

### 1. Pinned Rust Crate & Stack Baseline (`OQ-06`)

| Layer / Crate | Dependency / Stack | Pinned Baseline | License |
|---|---|---|---|
| `crates/weft-core` | `automerge`, `serde`, `uuid`, `thiserror` | `automerge = "0.12.0"` (`[SRC-17]`) | MIT / Apache-2.0 |
| `crates/weft-sync` | `tokio`, `tokio-tungstenite`, `mdns-sd` | `tokio-tungstenite = "0.30.0"` (`[SRC-22]`), `mdns-sd = "0.22.1"` (`[SRC-23]`) | MIT / Apache-2.0 |
| `crates/weft-eval` | `proptest`, `criterion` | `proptest = "1.12.0"` (`[SRC-20]`), `criterion = "0.8.2"` (`[SRC-21]`) | MIT OR Apache-2.0 |
| `apps/desktop/src-tauri` | `tauri` | `tauri = "2.13.0"` (`[SRC-19]`) | Apache-2.0 OR MIT |
| `apps/desktop/src` | React + TypeScript + Vite | Managed via `pnpm`; exact patch versions locked in `pnpm-lock.yaml` at Stage 6 init (`NFR-011`) | MIT |

### 2. `weft-sync` Protocol & `SyncTransport` Implementation ([[Component-Design]] §2.4, §3)

`LanSyncClient` implements `weft_core::SyncTransport`, and `LanSyncServer<S>` accepts inbound peer sessions over `tokio_tungstenite`:

- **Endpoint Addressing & Connection Timeout (`FR-013`, `FR-016`):**
  - `LanSyncServer::bind` listens on TCP (`0.0.0.0:<port>` or user-chosen interface) and exposes `local_addr(&self) -> &PeerAddress`. Since `2026-12-25` the app calls it on the first share or discovery instead of at launch, and the server refuses browsers ([[Persistence-and-Transport]] §4).
  - `LanSyncClient::new(connect_timeout_ms)` enforces bounded TCP + WebSocket handshake timeouts; refused or timed-out connections return `Err(WeftError::PeerUnreachable { endpoint, detail })` promptly without blocking local authoring (`AC-013`).
- **Framed WebSocket Message Envelope (`ws://<host>:<port>/weft/v1`):**
  - **Control / Catalog Frames (`Message::Text` UTF-8 JSON):**
    - `CatalogRequest` -> peer responds with `CatalogResponse { shared_docs: Vec<SharedDocSummary> }` filtered strictly by `WeftService::shared_doc_summaries()` (`FR-018`, never exposing unshared workspace docs).
    - `SyncStart { doc_id }` -> server verifies `WeftService::is_doc_shared(doc_id)` (`open_inbound_sync_session`) and replies `SyncAck { accepted: true, reason: None }` or `SyncAck { accepted: false, reason: Some(...) }`.
    - `SyncTurnIdle` -> explicit half-duplex turn handoff frame when one side finishes sending before the other ([[Synchronization-Design]] §2.2).
    - `SyncEnd { converged: bool }` / `SyncError { code, message }`.
  - **Automerge Sync Payloads (`Message::Binary`):**
    - Raw bytes from `automerge::sync::Message::encode()` exchanged iteratively via `SyncRoundHandler` (`ServiceSyncSession<S>`) until both sides report mutual quiescence (`peer_quiescent && handler.is_converged()`) or socket drops (`WeftError::TransportInterrupted { endpoint, partial_state_saved, detail }`, `FR-019`, `FR-020`).
- **Lock-Free-Over-I/O Discipline ([[Component-Design]] §2.4, §5.1):**
  - Both `WeftService::sync_with_peer` and `LanSyncServer::run_accept_loop` drive `ServiceSyncSession<S>` using short synchronous mutex acquisitions inside `generate_next_message`, `receive_message`, and `finalize`. The `std::sync::MutexGuard<WeftService<S>>` is **always dropped before any socket `.await`**, eliminating UI stalls and mutual-sync deadlocks (`FR-013`).
- **Optional `MdnsDiscovery` Wrapper (`FR-017`, [[Component-Design]] §3):**
  - `MdnsDiscovery` wraps `Option<mdns_sd::ServiceDaemon>` to advertise `_weft._tcp.local.` (including display name and listen port) when enabled via `new_enabled(instance_name, listen_port)` and stays dormant via `new_disabled()` when disabled or when multicast fails (`ASM-05`).
  - `MdnsDiscovery::shutdown(&mut self)` takes `self.daemon.take()` inside `AppState::mdns: Mutex<MdnsDiscovery>`, unregisters the service advertisement, and calls `ServiceDaemon::shutdown()` cleanly in place on toggle-off or app exit; when `daemon` is `None`, `shutdown` is a zero-cost no-op.

### 3. Thin Tauri v2 + React/TypeScript Shell (`apps/desktop`, [[Component-Design]] §5)

- **Backend State (`AppState`):** Holds `service: Arc<Mutex<WeftService<FsLocalStore>>>`, `sync_client: LanSyncClient`, `sync_server: Mutex<Option<LanSyncServerHandle>>`, `mdns: Mutex<MdnsDiscovery>`, `active_doc_id: Mutex<Option<DocumentId>>`, `study_mode: Mutex<StudyMode>`, and `local_listen_addr: String`. All `#[tauri::command]` handlers delegate exclusively to `WeftService`, `LanSyncClient`, or `MdnsDiscovery` (parsing `Vec<String>` hex heads in `src-tauri`) and translate errors into typed `IpcError { code, message, recoverable }` DTOs while logging only redacted identifiers (`NFR-010`).
- **Zero Domain Logic in TypeScript (`NFR-008`):** React components render `WorkspaceSnapshot`, `ProjectedTree`, and `DiffDigest` received over Tauri IPC without touching Automerge bytes, running projection algorithms, or computing diffs in JS.
- **Controlled Study Mode (`StudyMode`, `FR-031`, `NFR-012`):** `StudyMode::SilentMerge` hides `ReviewDigestPanel` and unreviewed badges in React while executing the exact same Rust tree editor and on-demand `sync_with_peer` pipeline (human-subject evaluation remains gated on `OQ-05`).

---

## Consequences

- **Positive:**
  - Strict inward dependency boundary (`NFR-008`, `AC-040`) lets `weft-core` and `weft-eval` compile and test completely headlessly without Tauri or Tokio network deps.
  - Lock-free-over-I/O sync sessions prevent slow LAN peers from freezing local editing or causing bidirectional sync deadlocks (`FR-013`).
  - Manual `IP:port` WebSocket transport ensures cross-OS LAN reliability even when mDNS multicast is disabled (`FR-016`, `ASM-05`).
- **Negative / Costs:**
  - Dual toolchain workspace (`Cargo.toml` + `apps/desktop/package.json`) requires pinning both `Cargo.lock` and `pnpm-lock.yaml` (`NFR-011`).
  - Custom WebSocket JSON+Binary protocol framing requires explicit loopback and fault-injection tests in `weft-sync` (`FR-020`).
- **Risks & Mitigations:**
  - *Cross-OS firewall / WebView packaging drift:* Verified in Stage 6–7 cross-platform matrix across Windows, macOS, and Linux (`NFR-009`, `AC-041`), with `MdnsDiscovery` gracefully optional (`ASM-05`).
  - *Incomplete lockfile pins before Stage 6:* Cargo and `pnpm` exact lockfiles will be generated and committed at Stage 6 workspace scaffolding (`OQ-06`, `NFR-011`).

---

## Verification Plan

- **Dependency Boundary Check (`NFR-008`, `AC-040`):** Run `cargo tree -p weft-core` in Stage 6 confirming zero `tauri`, `tokio_tungstenite`, or `mdns_sd` edges inside `weft-core`.
- **Transport Integration & Fault Tests (`weft-sync` / Stage 6):**
  1. Unreachable peer timeout returns `WeftError::PeerUnreachable` without blocking `WeftService` local mutations (`AC-013`).
  2. Catalog exchange exposes shared docs only (`AC-018`) and manual `IP:port` sync converges diverged replicas (`AC-016`, `AC-019`).
  3. Mid-transfer socket termination preserves partial changes + `sync::State`, and reconnect converges cleanly (`AC-020`, `AC-036`).
  4. `MdnsDiscovery` enable/disable/shutdown toggle operates cleanly even without multicast (`AC-017`).
- **Desktop & Study-Mode Checks (`apps/desktop` / Stage 6–7):** Verify `StudyMode::Review` vs. `StudyMode::SilentMerge` toggle (`AC-031`), redacted diagnostic logs (`AC-042`), and cross-OS Windows/macOS/Linux LAN sync (`AC-041`).
