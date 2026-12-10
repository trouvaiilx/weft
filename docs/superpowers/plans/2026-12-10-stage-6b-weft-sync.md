# Weft Stage 6b (`weft-sync`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement `crates/weft-sync`, delivering Weft's direct LAN peer-to-peer WebSocket transport (`LanSyncClient` implementing `weft_core::SyncTransport`, `LanSyncServer<S>` + `LanSyncServerHandle`), explicit half-duplex turn-quiescence framing (`/weft/v1`, `SyncTurnIdle`, `SyncEnd`), optional zero-configuration subnet discovery (`MdnsDiscovery` over `_weft._tcp.local.`), redacted privacy-safe diagnostics (`NFR-010`), and a Track B loopback transport latency probe (`src/bin/lan_probe.rs`) verified by strict TDD, fault injection, and lock-free concurrency tests.

**Architecture:** Workspace crate `crates/weft-sync` depends strictly on `weft-core` (never the reverse — keeping `crates/weft-core` and `crates/weft-eval` completely free of `tokio`, `tokio-tungstenite`, and `mdns-sd` per `NFR-008`), plus `tokio`, `tokio-tungstenite 0.30.0`, `futures-util`, `mdns-sd 0.22.1`, `serde`, and `serde_json`. Both `LanSyncClient` and `LanSyncServer<S>` interact with `WeftService<S>` strictly inside synchronous `SyncRoundHandler` / `shared_doc_summaries` / `open_inbound_sync_session` calls, dropping `MutexGuard` before every `.await` (`Synchronization-Design.md` §1).

**Tech Stack:** Rust `1.98.1` / Cargo, `tokio 1`, `tokio-tungstenite 0.30.0`, `futures-util 0.3`, `mdns-sd 0.22.1`, `serde 1`, `serde_json 1`, `weft-core`, Windows PowerShell 5.1.

**Spec:** `docs/superpowers/specs/2026-12-09-weft-design.md` (with binding architecture authority in `docs/04-architecture/Component-Design.md` §3, `Persistence-and-Transport.md` §§4–6, `Synchronization-Design.md` §§1–4, `ADR-0008-LAN-Transport-and-Frontend-Stack.md`, `Test-Strategy.md`, and `Performance-Evaluation.md` §3.2).

---

## Global Constraints

- **UI-independent & dependency-isolated core (`NFR-008`, `AC-040`):** Never add `tokio`, `tokio-tungstenite`, `mdns-sd`, or `tauri` to `crates/weft-core` or `crates/weft-eval`. `cargo tree -p weft-core --locked` and `cargo tree -p weft-sync --locked` must contain zero `tauri`/`wry`/`tao`/webview crates.
- **Unmodified protected scope:** Do NOT modify `crates/weft-core/`, `spikes/move-tree-spike/`, or `docs/05-quality-and-evaluation/Evaluation-Results.md` (which remains `Pending Stage 7 Execution` until Stage 7).
- **Non-negotiable exclusions:** No cloud server or hosted relay, no user authentication/accounts/roles (`ASM-02` unauthenticated LAN assumption stays explicitly documented), no auto-sync timers, no fabricated Stage 7 latencies.
- **Privacy-safe diagnostics (`NFR-010`, `AC-042`):** Diagnostic events and redacted logs may include endpoints (`IP:port`), `DocumentId`, round counts, bytes sent/received, convergence booleans, and `WeftError` codes — NEVER document `title`, node `title`/`body`, rationale `note`, actor `display_name`, or raw `Message::Binary` payload bytes.
- **Software engineering discipline:** Strict TDD per task (write tests first -> confirm RED -> implement -> verify GREEN + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo fmt --all -- --check` + `cargo tree` boundary checks -> commit on `stage-6b-weft-sync`; do NOT push to `origin` without approval). PowerShell 5.1 uses `;` instead of `&&`/`||`.

---

## Review Focus

1. **Lock held across `.await` or silent turn stall:** `LanSyncServer<S>` and `LanSyncClient` must drop `MutexGuard<WeftService<S>>` before every socket `.await` and implement the strict one-frame-per-turn `SyncTurnIdle` / `SyncEnd { converged: true }` protocol (`Synchronization-Design.md` §2.2) across already-synced, client-only, server-only, and bidirectional sessions -> pinned in Tasks 2 & 3.
2. **Pre-payload `empty_for_sync` leaks & mid-stream partial recovery:** Peer unreachable timeout, rejected `SyncAck { accepted: false }`, and mid-stream socket drops must call `handler.finalize(false)` so pre-payload pulls leave zero disk artifacts while post-frame disconnects preserve partial changes + `sync::State` and converge cleanly upon reconnect -> pinned in Tasks 2 & 3.
3. **IPv6 bracket handling & frame bounds:** `format_ws_url` vs `TcpStream::connect` / `TcpListener::bind` must handle both IPv4 and bracketed/unbracketed IPv6 cleanly, and `WebSocketConfig` must enforce maximum message/frame bounds -> pinned in Tasks 1, 2 & 3.
4. **Optional mDNS safety (`ASM-05`):** `MdnsDiscovery::new_enabled` must gracefully degrade if multicast is restricted, never advertise private document catalogs/content, avoid self-discovery collisions, and support idempotent in-place `shutdown(&mut self)` -> pinned in Task 4.

---

### Task 1: Workspace Wiring, Wire Protocol Framing (`protocol.rs`) & Redacted Diagnostics (`diagnostics.rs`)

**Files:**
- Modify: `Cargo.toml` (add `"crates/weft-sync"` to `[workspace] members`, keeping `exclude = ["spikes/move-tree-spike"]`)
- Create: `crates/weft-sync/Cargo.toml`
- Create: `crates/weft-sync/src/lib.rs`
- Create: `crates/weft-sync/src/protocol.rs`
- Create: `crates/weft-sync/src/diagnostics.rs`
- Test: `crates/weft-sync/tests/protocol_and_diagnostics_tests.rs`
- Stage: `docs/superpowers/plans/2026-12-10-stage-6b-weft-sync.md`

**Interfaces:**
- Consumes: `weft_core::{DocumentId, PeerAddress, SharedDocSummary, WeftError}`
- Produces: `WS_PATH`, `MAX_SYNC_ROUNDS`, `DEFAULT_IO_TIMEOUT_MS`, `DEFAULT_MAX_MESSAGE_BYTES`, `ControlFrame`, `format_ws_url`, `format_endpoint`, `strip_ipv6_brackets`, `encode_control_frame`, `decode_control_frame`, `build_ws_config`, `SyncDiagnosticEvent`, `SyncDiagnosticSink`, `NoopDiagnosticSink`, `format_redacted_line`.

- [ ] **Step 1: Update `Cargo.toml`, create `crates/weft-sync/Cargo.toml`, stub modules, and write failing tests in `protocol_and_diagnostics_tests.rs`**

Pin `weft-core = { path = "../weft-core" }`, `tokio = { version = "1", features = ["rt-multi-thread", "net", "time", "sync", "macros"] }`, `tokio-tungstenite = "0.30.0"`, `futures-util = "0.3"`, `mdns-sd = "0.22.1"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`.

Cover in `protocol_and_diagnostics_tests.rs`:
- JSON serde tag `"type"` roundtrip for all 7 `ControlFrame` variants (`CatalogRequest`, `CatalogResponse`, `SyncStart`, `SyncAck`, `SyncTurnIdle`, `SyncEnd`, `SyncError`) and `Err(WeftError::ProtocolError(_))` on malformed JSON.
- IPv4, hostname, unbracketed IPv6, and bracketed IPv6 handling in `format_ws_url`, `format_endpoint`, and `strip_ipv6_brackets`, plus `build_ws_config` frame/message caps.
- `SyncDiagnosticEvent` + `format_redacted_line` + `SyncDiagnosticSink` trait object emissions across catalog, sync, error, and mDNS events containing zero doc titles/bodies/notes/display names.

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-sync --test protocol_and_diagnostics_tests`
Expected: FAIL (missing/unimplemented items).

- [ ] **Step 3: Implement `protocol.rs`, `diagnostics.rs`, and `lib.rs`**

- [ ] **Step 4: Run tests, clippy, fmt, and `cargo tree` boundary checks, then commit**

Run:
```powershell
cargo test -p weft-sync --test protocol_and_diagnostics_tests; if ($LASTEXITCODE -ne 0) { throw "test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
$coreTree = cargo tree -p weft-core --locked | Out-String
if ($coreTree -match 'tauri|tokio|tungstenite|mdns-sd|proptest|criterion') { throw "Forbidden dep in weft-core:`n$coreTree" }
$syncTree = cargo tree -p weft-sync --locked | Out-String
if ($syncTree -match 'tauri|wry|tao|webview') { throw "Forbidden dep in weft-sync:`n$syncTree" }
Write-Output "TASK1_SYNC_BOUNDARY_OK"
```

Commit:
```powershell
git add Cargo.toml Cargo.lock crates/weft-sync/ docs/superpowers/plans/2026-12-10-stage-6b-weft-sync.md
git commit -m "feat(sync): scaffold weft-sync crate, WebSocket protocol framing, and redacted diagnostics"
```

---

### Task 2: `LanSyncClient` (`client.rs`) & `LanSyncServer` / `LanSyncServerHandle` (`server.rs`)

**Files:**
- Create: `crates/weft-sync/src/client.rs`
- Create: `crates/weft-sync/src/server.rs`
- Modify: `crates/weft-sync/src/lib.rs`
- Test: `crates/weft-sync/tests/lan_sync_integration_tests.rs`

**Interfaces:**
- Consumes: `weft_core::{LocalStore, SyncTransport, SyncRoundHandler, WeftService, ServiceSyncSession, WeftError, PeerAddress, DocumentId, SharedDocSummary, SyncSessionOutcome}`
- Produces: `LanSyncClient`, `LanSyncServer<S>`, `LanSyncServerHandle` matching `Component-Design.md` §3 and `Persistence-and-Transport.md` §4.

- [ ] **Step 1: Stub `client.rs` and `server.rs` and write failing integration tests in `lan_sync_integration_tests.rs`**

Cover:
- `TEST-016`: `LanSyncServer::bind` on `127.0.0.1:0`, reading `local_addr()`, spawning server, connecting via `LanSyncClient::new(2_000)`.
- `TEST-018`: `list_shared_docs` returns strictly `SharedDocSummary` entries for `set_doc_shared(doc_id, true)` omitting unshared docs; `SyncStart` on unshared doc returns `ProtocolError("document not shared")` cleanly; first-time pull of shared doc converges and initializes `ReviewState::Synced`.
- `TEST-019`: Two diverged `WeftService<FsLocalStore>` peers converge via `WeftService::sync_with_peer(&client_svc, &client, server_addr, peer_key, doc_id)` to identical `heads` and `ProjectedTree` across `FsLocalStore`.
- `TEST-047`: All 4 `SyncTurnIdle -> SyncEnd` half-duplex turn patterns (already-synced, server-only edits, client-only edits, bidirectional multi-round divergence), verifying incremental sync leaves `last_seen_heads` unchanged (`ReviewState::Unreviewed`), plus concurrent client connections and clean `LanSyncServerHandle::shutdown_and_wait` / `shutdown`.

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-sync --test lan_sync_integration_tests`
Expected: FAIL.

- [ ] **Step 3: Implement `client.rs` (`LanSyncClient` + `SyncTransport`) and `server.rs` (`LanSyncServer<S>` + `LanSyncServerHandle`)**

Key invariants:
- Validate `request.uri().path() == WS_PATH` (`/weft/v1`) via `accept_hdr_async_with_config` with bounded `WebSocketConfig` (HTTP 404 for wrong paths).
- Enforce `connect_timeout_ms` (`PeerUnreachable`) and `io_timeout_ms` (`TransportInterrupted`), plus `MAX_SYNC_ROUNDS = 128` ceiling.
- Mirror half-duplex alternating-turn `peer_quiescent` loop on client & server (`Synchronization-Design.md` §2.2), calling `handler.finalize(converged)` on `SyncEnd` and `handler.finalize(false)` on any early abort/error/disconnect.
- Never leak document titles, bodies, or internal stack traces in `SyncAck` / `SyncError` / `SyncDiagnosticEvent`.
- Strip IPv6 brackets cleanly for `TcpStream::connect` / `TcpListener::bind` while preserving `format_ws_url` for WebSocket URI.

- [ ] **Step 4: Run workspace tests, clippy, and fmt, then commit**

Run:
```powershell
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```

Commit:
```powershell
git add crates/weft-sync/
git commit -m "feat(sync): implement LanSyncClient and LanSyncServer WebSocket transport"
```

---

### Task 3: Fault Injection, Lock-Free-Over-I/O Concurrency & Redacted Diagnostics Tests

**Files:**
- Create: `crates/weft-sync/tests/fault_and_concurrency_tests.rs`
- Modify (only if fault tests uncover transport edge cases): `crates/weft-sync/src/{client.rs, server.rs, protocol.rs}`

**Interfaces:**
- Verifies `TEST-013`, `TEST-020`, `TEST-036`, `TEST-042`, `TEST-046`, `TEST-047`.

- [ ] **Step 1: Write deterministic loopback fault-injection, concurrency, and log-redaction tests**

Cover:
- `TEST-013` & `TEST-046`: (a) unreachable closed port returns `PeerUnreachable` fast; (b) silent TCP acceptor that hangs WS handshake triggers `connect_timeout_ms` -> `PeerUnreachable` while concurrent `WeftService` edits + `project_tree` complete without blocking; (c) delayed WS peer mid-exchange permits concurrent `WeftService` mutations on the calling client (proving zero `MutexGuard` across `.await`).
- `TEST-020` & `TEST-036`: Loopback TCP proxy forwarding WS handshake + 1 server binary frame and dropping the socket returns `Err(WeftError::TransportInterrupted { partial_state_saved: true, .. })`; persisted `FsLocalStore` partial state survives restart; subsequent reconnect directly to `LanSyncServer` converges to identical `heads` and `ProjectedTree` with zero lost/duplicate nodes. Also verify pre-payload disconnect / rejected `SyncAck` leaves staged `empty_for_sync` evicted from `active_docs` with zero disk files and working `list_documents()`.
- `TEST-047`: Corrupt `sync_states/<peer_key_hex>.bin` recovery over real WS; wrong WS path (`/wrong`) rejection; malformed JSON text frame -> `ProtocolError`; oversized message exceeding `with_max_message_bytes` rejected; read timeout mid-exchange -> `TransportInterrupted`.
- `TEST-042`: Canary audit capturing all `SyncDiagnosticEvent` + `format_redacted_line` strings across catalog, sync, unshared rejection, and interrupted flows asserting zero occurrences of secret canary doc titles, node bodies, rationale notes, or actor display names.

- [ ] **Step 2: Run workspace tests, clippy, and fmt, then commit**

Run:
```powershell
cargo test -p weft-sync --test fault_and_concurrency_tests -- --nocapture; if ($LASTEXITCODE -ne 0) { throw "fault test failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```

Commit:
```powershell
git add crates/weft-sync/
git commit -m "test(sync): add transport fault-injection, lock-free concurrency, and log-redaction suites"
```

---

### Task 4: Optional `MdnsDiscovery` (`mdns.rs`) & Track B Loopback Probe (`src/bin/lan_probe.rs`)

**Files:**
- Create: `crates/weft-sync/src/mdns.rs`
- Create: `crates/weft-sync/src/bin/lan_probe.rs`
- Modify: `crates/weft-sync/src/lib.rs`
- Test: `crates/weft-sync/tests/mdns_and_probe_tests.rs`

**Interfaces:**
- Produces: `MDNS_SERVICE_TYPE`, `DiscoveredPeer` (deriving `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`), `MdnsDiscovery` (`new_enabled`, `new_disabled`, `is_enabled`, `snapshot_peers`, `shutdown`, `with_diagnostic_sink`), `lan_probe` binary.

- [ ] **Step 1: Write failing tests in `mdns_and_probe_tests.rs` (plus stub `mdns.rs` and `src/bin/lan_probe.rs`)**

Cover:
- `TEST-017`: `MdnsDiscovery::new_disabled()` (`is_enabled() == false`, empty peers, idempotent `shutdown()`); blank `instance_name` or `listen_port == 0` -> `Err(WeftError::InvalidOperation(_))`; `new_enabled("Alice Laptop", port)` graceful degradation if multicast restricted + clean `shutdown()`; deterministic peer-table update/dedup/self-filter/removal tests; `DiscoveredPeer` JSON serde roundtrip.
- `lan_probe` CLI + subprocess smoke test (`CARGO_BIN_EXE_lan_probe -- --nodes 50 --changes 100`) verifying JSON parse, `converged == true`, `bytes_sent + bytes_received > 0`, `wall_time_ms >= 0.0`, and invalid CLI argument rejection.

- [ ] **Step 2: Run tests to verify RED**

Run: `cargo test -p weft-sync --test mdns_and_probe_tests`
Expected: FAIL.

- [ ] **Step 3: Implement `mdns.rs` and `src/bin/lan_probe.rs`**

- `mdns.rs`: Advertise `_weft._tcp.local.` with sanitized DNS-SD instance label and TXT `version=1` ONLY (never private workspace doc catalogs or content); maintain peer table excluding self-fullname, choosing IPv4/non-link-local address deterministically, gracefully falling back to `daemon: None` if multicast fails (`ASM-05`), and cleanly unregistering + shutting down in `shutdown(&mut self)` and `Drop`.
- `src/bin/lan_probe.rs`: Isolated Track B loopback benchmark binary using `WeftService<FsLocalStore>` + `LanSyncServer` + `LanSyncClient` over `127.0.0.1` in an isolated temp workspace cleaned up on exit.

- [ ] **Step 4: Run workspace tests, smoke run `lan_probe`, clippy, fmt, and `cargo tree` checks, then commit**

Run:
```powershell
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo run -p weft-sync --bin lan_probe -- --nodes 50 --changes 100; if ($LASTEXITCODE -ne 0) { throw "lan_probe failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```

Commit:
```powershell
git add crates/weft-sync/
git commit -m "feat(sync): add optional MdnsDiscovery and Track B loopback lan_probe"
```

---

### Task 5: Stage 6b Vault Documentation Sync & Full Verification

**Files:**
- Modify: `docs/06-implementation/Development-Log.md`
- Modify: `docs/06-implementation/Known-Limitations.md`
- Modify: `docs/00-project/Open-Questions-and-Assumptions.md`
- Modify: `docs/00-Home.md`
- Modify: `docs/00-project/Change-Log.md`

- [ ] **Step 1: Update Stage 6b vault docs with verified facts only**

- `Development-Log.md`: Fill Stage 6a Task 7 commit `59392e5`, add Stage 6b `M6` (`weft-sync`) deliverables table with real Tasks 1–4 commit SHAs and fresh `cargo test` / `clippy` / `fmt` / `lan_probe` / `cargo tree` outputs.
- `Known-Limitations.md`: Record honest Stage 6b limits (`ASM-02` unauthenticated LAN trust model, `ASM-05` OS multicast restrictions, Track B loopback vs Stage 7 multi-host `--release` matrix pending, `W_2000_*` and desktop shell pending Plan 5).
- `Open-Questions-and-Assumptions.md`: Update `OQ-06` with exact `Cargo.lock` pins for `tokio`, `tokio-tungstenite`, `mdns-sd`, and `futures-util`, keeping `tauri` & `pnpm-lock.yaml` noted as pending Plan 5.
- `docs/00-Home.md` & `docs/00-project/Change-Log.md`: Link `[[2026-12-10-stage-6b-weft-sync]]` cleanly, update Current Stage (`Stages 0–5 & Stages 6a–6b Complete; Stage 6c Desktop App Next`), and log Stage 6b milestone.
- Keep `docs/05-quality-and-evaluation/Evaluation-Results.md` untouched (`Pending Stage 7 Execution`), `crates/weft-core/` untouched, and `spikes/` untouched.

- [ ] **Step 2: Run full verification & vault wikilink audit, then commit**

Run:
```powershell
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo run -p weft-sync --bin lan_probe -- --nodes 50 --changes 100; if ($LASTEXITCODE -ne 0) { throw "lan_probe failed" }
```
Verify vault wikilinks (`BROKEN=0`), protected diffs empty (`crates/weft-core/`, `spikes/`, `Evaluation-Results.md`), and dependency trees (`weft-core`, `weft-eval`, `weft-sync`).

Commit:
```powershell
git add docs/06-implementation/ docs/00-Home.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md
git commit -m "docs(stage-6b): record weft-sync deliverables, OQ-06 lockfile pins, and known limitations"
```
