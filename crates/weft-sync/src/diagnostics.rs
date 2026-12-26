//! Privacy-safe diagnostic events and redacted log formatting (`NFR-010`, `Persistence-and-Transport.md` §6).

use std::fmt;

use serde::{Deserialize, Serialize};
use weft_core::{DocumentId, WeftError};

/// Privacy-safe diagnostic event emitted by LAN sync transport and optional mDNS discovery.
///
/// Prohibited fields (document `title`, node `title`/`body`, rationale `note`, actor
/// `display_name`, and raw Automerge binary payloads) are excluded by construction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncDiagnosticEvent {
    /// Local WebSocket listener bound and began accepting peer connections.
    ServerListening {
        /// Bound `IP:port` endpoint string.
        endpoint: String,
    },
    /// Local WebSocket listener stopped cleanly.
    ServerStopped {
        /// Bound `IP:port` endpoint string.
        endpoint: String,
    },
    /// Outbound catalog query succeeded.
    CatalogFetched {
        /// Target peer `IP:port` endpoint string.
        endpoint: String,
        /// Number of shared documents returned (titles omitted).
        shared_doc_count: usize,
    },
    /// Inbound catalog request served to a peer.
    CatalogServed {
        /// Remote peer `IP:port` endpoint string.
        endpoint: String,
        /// Number of shared documents advertised (titles omitted).
        shared_doc_count: usize,
    },
    /// Outbound or inbound sync session started.
    SyncSessionStarted {
        /// Peer `IP:port` endpoint string.
        endpoint: String,
        /// Document identifier being synchronized.
        doc_id: DocumentId,
        /// True for server-side inbound session, false for client-side outbound session.
        inbound: bool,
    },
    /// Sync session reached terminal completion (`SyncEnd`).
    SyncSessionCompleted {
        /// Peer `IP:port` endpoint string.
        endpoint: String,
        /// Synchronized document identifier.
        doc_id: DocumentId,
        /// Number of sync rounds completed.
        rounds_completed: usize,
        /// Total encoded Automerge sync bytes transmitted.
        bytes_sent: usize,
        /// Total encoded Automerge sync bytes received.
        bytes_received: usize,
        /// Whether mutual quiescence was reached.
        converged: bool,
        /// True for server-side inbound session, false for client-side outbound session.
        inbound: bool,
    },
    /// Sync session or connection failed with a redacted error code.
    SyncSessionFailed {
        /// Peer `IP:port` endpoint string.
        endpoint: String,
        /// Document identifier when known.
        doc_id: Option<DocumentId>,
        /// Static machine-readable `WeftError` code.
        error_code: String,
        /// Whether partial incremental sync state was saved before interruption, if applicable.
        partial_state_saved: Option<bool>,
        /// True for server-side inbound failure, false for client-side outbound failure.
        inbound: bool,
    },
    /// Optional mDNS service advertisement and browse daemon started.
    MdnsEnabled {
        /// Local TCP listen port advertised over mDNS.
        listen_port: u16,
    },
    /// Optional mDNS fell back to disabled mode due to OS/network multicast restriction (`ASM-05`).
    MdnsFallbackDisabled {
        /// Static machine-readable error code.
        error_code: String,
    },
    /// Optional mDNS discovered or refreshed a peer address (instance display name omitted).
    MdnsPeerDiscovered {
        /// Resolved peer `IP:port` endpoint string.
        endpoint: String,
    },
    /// Optional mDNS removed an expired or departed peer address.
    MdnsPeerRemoved {
        /// Removed peer `IP:port` endpoint string.
        endpoint: String,
    },
    /// Optional mDNS daemon stopped cleanly.
    MdnsStopped,
}

impl fmt::Display for SyncDiagnosticEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_redacted_line(self))
    }
}

/// Thread-safe, object-safe sink for receiving privacy-safe diagnostic events.
pub trait SyncDiagnosticSink: Send + Sync {
    /// Emits a single privacy-safe diagnostic event.
    fn emit(&self, event: SyncDiagnosticEvent);
}

/// Default no-op diagnostic sink that discards all events.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopDiagnosticSink;

impl SyncDiagnosticSink for NoopDiagnosticSink {
    fn emit(&self, _event: SyncDiagnosticEvent) {}
}

/// Maps a `WeftError` variant to its stable, redacted error code string.
pub fn weft_error_code(err: &WeftError) -> &'static str {
    match err {
        WeftError::DocumentNotFound(_) => "DocumentNotFound",
        WeftError::DocumentAlreadyExists(_) => "DocumentAlreadyExists",
        WeftError::NodeNotFound(_) => "NodeNotFound",
        WeftError::NodeTombstoned(_) => "NodeTombstoned",
        WeftError::InvalidParent(_) => "InvalidParent",
        WeftError::InvalidMoveCycle { .. } => "InvalidMoveCycle",
        WeftError::InvalidOperation(_) => "InvalidOperation",
        WeftError::InvalidHeads { .. } => "InvalidHeads",
        WeftError::EmptyRationaleNote => "EmptyRationaleNote",
        WeftError::MissingLocalProfile => "MissingLocalProfile",
        WeftError::CrdtError(_) => "CrdtError",
        WeftError::PersistenceError { .. } => "PersistenceError",
        WeftError::WorkspaceInUse => "WorkspaceInUse",
        WeftError::WorkspaceTooNew => "WorkspaceTooNew",
        WeftError::ArchiveDecodeError(_) => "ArchiveDecodeError",
        WeftError::UnsupportedArchiveVersion { .. } => "UnsupportedArchiveVersion",
        WeftError::PeerUnreachable { .. } => "PeerUnreachable",
        WeftError::TransportInterrupted { .. } => "TransportInterrupted",
        WeftError::ProtocolError(_) => "ProtocolError",
    }
}

fn role_label(inbound: bool) -> &'static str {
    if inbound {
        "server"
    } else {
        "client"
    }
}

fn sanitize_code(raw: &str) -> &str {
    if !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        raw
    } else {
        "RedactedError"
    }
}

fn sanitize_endpoint(raw: &str) -> &str {
    if !raw.is_empty()
        && raw.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '[' | ']' | '-' | '_' | '%')
        })
    {
        raw
    } else {
        "redacted_endpoint"
    }
}

/// Formats a `SyncDiagnosticEvent` as a single redacted log line guaranteed to contain zero user content.
pub fn format_redacted_line(event: &SyncDiagnosticEvent) -> String {
    match event {
        SyncDiagnosticEvent::ServerListening { endpoint } => {
            format!(
                "weft-sync event=server_listening endpoint={}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::ServerStopped { endpoint } => {
            format!(
                "weft-sync event=server_stopped endpoint={}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::CatalogFetched {
            endpoint,
            shared_doc_count,
        } => {
            format!(
                "weft-sync event=catalog_fetched endpoint={} shared_docs={shared_doc_count}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::CatalogServed {
            endpoint,
            shared_doc_count,
        } => {
            format!(
                "weft-sync event=catalog_served endpoint={} shared_docs={shared_doc_count}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::SyncSessionStarted {
            endpoint,
            doc_id,
            inbound,
        } => {
            format!(
                "weft-sync event=sync_started role={} endpoint={} doc_id={doc_id}",
                role_label(*inbound),
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::SyncSessionCompleted {
            endpoint,
            doc_id,
            rounds_completed,
            bytes_sent,
            bytes_received,
            converged,
            inbound,
        } => {
            format!(
                "weft-sync event=sync_completed role={} endpoint={} doc_id={doc_id} rounds={rounds_completed} bytes_sent={bytes_sent} bytes_received={bytes_received} converged={converged}",
                role_label(*inbound),
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::SyncSessionFailed {
            endpoint,
            doc_id,
            error_code,
            partial_state_saved,
            inbound,
        } => {
            let doc = doc_id
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| "none".to_string());
            let partial = partial_state_saved
                .map(|saved| saved.to_string())
                .unwrap_or_else(|| "na".to_string());
            format!(
                "weft-sync event=sync_failed role={} endpoint={} doc_id={doc} error_code={} partial_state_saved={partial}",
                role_label(*inbound),
                sanitize_endpoint(endpoint),
                sanitize_code(error_code)
            )
        }
        SyncDiagnosticEvent::MdnsEnabled { listen_port } => {
            format!("weft-sync event=mdns_enabled port={listen_port}")
        }
        SyncDiagnosticEvent::MdnsFallbackDisabled { error_code } => {
            format!(
                "weft-sync event=mdns_fallback_disabled error_code={}",
                sanitize_code(error_code)
            )
        }
        SyncDiagnosticEvent::MdnsPeerDiscovered { endpoint } => {
            format!(
                "weft-sync event=mdns_peer_discovered endpoint={}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::MdnsPeerRemoved { endpoint } => {
            format!(
                "weft-sync event=mdns_peer_removed endpoint={}",
                sanitize_endpoint(endpoint)
            )
        }
        SyncDiagnosticEvent::MdnsStopped => "weft-sync event=mdns_stopped".to_string(),
    }
}
