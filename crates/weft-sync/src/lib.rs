//! Direct LAN WebSocket synchronization transport, wire protocol framing,
//! privacy-safe diagnostics, optional mDNS discovery, and live collaboration over iroh
//! (`live`, Stage 6f) for Weft.

pub mod client;
pub mod diagnostics;
pub mod live;
pub mod mdns;
pub mod protocol;
pub mod server;
mod session;

pub use client::LanSyncClient;
pub use diagnostics::{
    format_redacted_line, weft_error_code, NoopDiagnosticSink, SyncDiagnosticEvent,
    SyncDiagnosticSink,
};
pub use mdns::{DiscoveredPeer, MdnsDiscovery, MDNS_SERVICE_TYPE};
pub use protocol::{
    build_ws_config, decode_control_frame, encode_control_frame, format_endpoint, format_ws_url,
    strip_ipv6_brackets, ControlFrame, DEFAULT_IO_TIMEOUT_MS, DEFAULT_MAX_MESSAGE_BYTES,
    MAX_SYNC_ROUNDS, WS_PATH,
};
pub use server::{LanSyncServer, LanSyncServerHandle};
