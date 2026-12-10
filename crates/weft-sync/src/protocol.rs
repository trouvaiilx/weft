//! WebSocket wire protocol framing, endpoint formatting, and configuration helpers (`Persistence-and-Transport.md` §4).

use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use weft_core::{DocumentId, PeerAddress, SharedDocSummary, WeftError};

/// WebSocket endpoint path required for all Weft LAN sync connections.
pub const WS_PATH: &str = "/weft/v1";

/// Maximum half-duplex Automerge sync round-trips permitted per session (`Synchronization-Design.md` §4.3).
pub const MAX_SYNC_ROUNDS: usize = 128;

/// Default per-frame WebSocket I/O timeout in milliseconds.
pub const DEFAULT_IO_TIMEOUT_MS: u64 = 10_000;

/// Default defensive cap on inbound WebSocket message and frame size in bytes (16 MiB).
pub const DEFAULT_MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

/// JSON control frame envelope sent as UTF-8 `Message::Text` frames tagged by `"type"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ControlFrame {
    /// Client request for the peer's session-shared document catalog (`FR-018`).
    CatalogRequest,
    /// Server response listing documents marked shared for the active LAN session (`FR-018`).
    CatalogResponse {
        /// Shared document summaries exposed by `WeftService::shared_doc_summaries`.
        shared_docs: Vec<SharedDocSummary>,
    },
    /// Client request to begin an Automerge `sync::State` session for `doc_id` (`FR-019`).
    SyncStart {
        /// Target document identifier.
        doc_id: DocumentId,
    },
    /// Server acknowledgement accepting or rejecting a `SyncStart` request (`FR-018`).
    SyncAck {
        /// Whether the server opened an inbound sync session for the requested document.
        accepted: bool,
        /// Redacted rejection reason when `accepted` is `false`.
        reason: Option<String>,
    },
    /// Explicit half-duplex turn-handoff frame when one peer has no more sync bytes to emit.
    SyncTurnIdle,
    /// Session termination frame emitted on mutual quiescence or graceful abort.
    SyncEnd {
        /// Whether both peers reached mutual Automerge sync quiescence.
        converged: bool,
    },
    /// Protocol or storage error frame emitted before closing the WebSocket stream.
    SyncError {
        /// Stable machine-readable error code.
        code: String,
        /// Redacted diagnostic error message.
        message: String,
    },
}

/// Strips optional surrounding `[...]` brackets from an IPv6 host literal for `TcpStream`/`TcpListener`.
pub fn strip_ipv6_brackets(host: &str) -> &str {
    let trimmed = host.trim();
    trimmed
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(trimmed)
}

/// Formats `peer` as `<host>:<port>` with bracketed IPv6 literals when needed.
pub fn format_endpoint(peer: &PeerAddress) -> String {
    let bare_host = strip_ipv6_brackets(&peer.host);
    // Any colon in a bare host literal identifies an IPv6 address that requires RFC 3986 brackets before `:<port>`.
    if bare_host.contains(':') {
        format!("[{bare_host}]:{}", peer.port)
    } else {
        format!("{bare_host}:{}", peer.port)
    }
}

/// Formats `peer` into a canonical `ws://<host>:<port>/weft/v1` WebSocket URL.
pub fn format_ws_url(peer: &PeerAddress) -> String {
    format!("ws://{}{WS_PATH}", format_endpoint(peer))
}

/// Serializes a `ControlFrame` into UTF-8 JSON for transmission in `Message::Text`.
pub fn encode_control_frame(frame: &ControlFrame) -> Result<String, WeftError> {
    serde_json::to_string(frame)
        .map_err(|err| WeftError::ProtocolError(format!("failed to encode control frame: {err}")))
}

/// Parses a UTF-8 JSON `Message::Text` payload into a `ControlFrame`.
pub fn decode_control_frame(raw: &str) -> Result<ControlFrame, WeftError> {
    serde_json::from_str(raw)
        .map_err(|err| WeftError::ProtocolError(format!("invalid control frame JSON: {err}")))
}

/// Builds a bounded `WebSocketConfig` enforcing `max_message_bytes` for messages and frames.
pub fn build_ws_config(max_message_bytes: usize) -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(max_message_bytes))
        .max_frame_size(Some(max_message_bytes))
}
