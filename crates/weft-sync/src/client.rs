//! WebSocket-over-TCP LAN synchronization client implementing `weft_core::SyncTransport`.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::error::ProtocolError;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::{client_async_with_config, WebSocketStream};
use weft_core::{
    BoxFuture, DocumentId, PeerAddress, SharedDocSummary, SyncRoundHandler, SyncSessionOutcome,
    SyncTransport, WeftError,
};

use crate::diagnostics::{
    weft_error_code, NoopDiagnosticSink, SyncDiagnosticEvent, SyncDiagnosticSink,
};
use crate::protocol::{
    build_ws_config, format_endpoint, format_ws_url, strip_ipv6_brackets, ControlFrame,
    DEFAULT_IO_TIMEOUT_MS, DEFAULT_MAX_MESSAGE_BYTES,
};
use crate::session::{
    close_ws_bounded, recv_control_frame, run_half_duplex_sync_loop, send_control_frame,
};

/// WebSocket-over-TCP client implementing `weft_core::SyncTransport` (`Component-Design.md` §3).
#[derive(Clone)]
pub struct LanSyncClient {
    connect_timeout_ms: u64,
    io_timeout_ms: u64,
    max_message_bytes: usize,
    diagnostic_sink: Arc<dyn SyncDiagnosticSink>,
}

impl fmt::Debug for LanSyncClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LanSyncClient")
            .field("connect_timeout_ms", &self.connect_timeout_ms)
            .field("io_timeout_ms", &self.io_timeout_ms)
            .field("max_message_bytes", &self.max_message_bytes)
            .finish()
    }
}

impl LanSyncClient {
    /// Creates a new `LanSyncClient` with the specified TCP/WebSocket connection timeout.
    pub fn new(connect_timeout_ms: u64) -> Self {
        Self {
            connect_timeout_ms,
            io_timeout_ms: DEFAULT_IO_TIMEOUT_MS,
            max_message_bytes: DEFAULT_MAX_MESSAGE_BYTES,
            diagnostic_sink: Arc::new(NoopDiagnosticSink),
        }
    }

    /// Configures the per-frame WebSocket read/write timeout in milliseconds.
    pub fn with_io_timeout_ms(mut self, io_timeout_ms: u64) -> Self {
        self.io_timeout_ms = io_timeout_ms;
        self
    }

    /// Configures the maximum accepted WebSocket message and frame size in bytes.
    pub fn with_max_message_bytes(mut self, max_message_bytes: usize) -> Self {
        self.max_message_bytes = max_message_bytes;
        self
    }

    /// Attaches a privacy-safe diagnostic sink to observe client transport events.
    pub fn with_diagnostic_sink(mut self, sink: Arc<dyn SyncDiagnosticSink>) -> Self {
        self.diagnostic_sink = sink;
        self
    }

    fn io_timeout(&self) -> Duration {
        Duration::from_millis(self.io_timeout_ms)
    }

    async fn connect_ws(
        &self,
        peer: &PeerAddress,
    ) -> Result<WebSocketStream<TcpStream>, WeftError> {
        let endpoint = format_endpoint(peer);
        let ws_url = format_ws_url(peer);
        let bare_host = strip_ipv6_brackets(&peer.host);
        let ws_config = build_ws_config(self.max_message_bytes);
        let connect_timeout = Duration::from_millis(self.connect_timeout_ms);

        let connect_fut = async {
            let tcp = TcpStream::connect((bare_host, peer.port))
                .await
                .map_err(|err| WeftError::PeerUnreachable {
                    endpoint: endpoint.clone(),
                    detail: err.to_string(),
                })?;
            let _ = tcp.set_nodelay(true);
            let (ws, _resp) = client_async_with_config(ws_url, tcp, Some(ws_config))
                .await
                .map_err(|err| map_handshake_ws_err(&endpoint, err))?;
            Ok(ws)
        };

        match tokio::time::timeout(connect_timeout, connect_fut).await {
            Ok(result) => result,
            Err(_) => Err(WeftError::PeerUnreachable {
                endpoint,
                detail: format!("connection timed out after {}ms", self.connect_timeout_ms),
            }),
        }
    }

    fn emit_failure(
        &self,
        endpoint: &str,
        doc_id: Option<DocumentId>,
        err: &WeftError,
        partial_state_saved: Option<bool>,
    ) {
        self.diagnostic_sink
            .emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: endpoint.to_string(),
                doc_id,
                error_code: weft_error_code(err).to_string(),
                partial_state_saved,
                inbound: false,
            });
    }
}

impl SyncTransport for LanSyncClient {
    fn list_shared_docs<'a>(
        &'a self,
        peer: &'a PeerAddress,
    ) -> BoxFuture<'a, Result<Vec<SharedDocSummary>, WeftError>> {
        Box::pin(async move {
            let endpoint = format_endpoint(peer);
            let io_timeout = self.io_timeout();

            let mut ws = match self.connect_ws(peer).await {
                Ok(ws) => ws,
                Err(err) => {
                    self.emit_failure(&endpoint, None, &err, None);
                    return Err(err);
                }
            };

            if let Err(err) = send_control_frame(
                &mut ws,
                &ControlFrame::CatalogRequest,
                io_timeout,
                &endpoint,
                false,
            )
            .await
            {
                close_ws_bounded(&mut ws, io_timeout).await;
                self.emit_failure(&endpoint, None, &err, Some(false));
                return Err(err);
            }

            let response = match recv_control_frame(&mut ws, io_timeout, &endpoint, false).await {
                Ok(frame) => frame,
                Err(err) => {
                    close_ws_bounded(&mut ws, io_timeout).await;
                    self.emit_failure(&endpoint, None, &err, Some(false));
                    return Err(err);
                }
            };

            close_ws_bounded(&mut ws, io_timeout).await;

            match response {
                ControlFrame::CatalogResponse { shared_docs } => {
                    self.diagnostic_sink
                        .emit(SyncDiagnosticEvent::CatalogFetched {
                            endpoint,
                            shared_doc_count: shared_docs.len(),
                        });
                    Ok(shared_docs)
                }
                ControlFrame::SyncError { code, message } => {
                    let err = WeftError::ProtocolError(format!("{code}: {message}"));
                    self.emit_failure(&endpoint, None, &err, Some(false));
                    Err(err)
                }
                _ => {
                    let err = WeftError::ProtocolError(
                        "unexpected control frame in response to CatalogRequest".to_string(),
                    );
                    self.emit_failure(&endpoint, None, &err, Some(false));
                    Err(err)
                }
            }
        })
    }

    fn exchange_sync_messages<'a>(
        &'a self,
        peer: &'a PeerAddress,
        doc_id: &'a DocumentId,
        handler: &'a mut dyn SyncRoundHandler,
    ) -> BoxFuture<'a, Result<SyncSessionOutcome, WeftError>> {
        Box::pin(async move {
            let endpoint = format_endpoint(peer);
            let io_timeout = self.io_timeout();

            self.diagnostic_sink
                .emit(SyncDiagnosticEvent::SyncSessionStarted {
                    endpoint: endpoint.clone(),
                    doc_id: *doc_id,
                    inbound: false,
                });

            let mut ws = match self.connect_ws(peer).await {
                Ok(ws) => ws,
                Err(err) => {
                    let _ = handler.finalize(false);
                    self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                    return Err(err);
                }
            };

            if let Err(err) = send_control_frame(
                &mut ws,
                &ControlFrame::SyncStart { doc_id: *doc_id },
                io_timeout,
                &endpoint,
                false,
            )
            .await
            {
                let _ = handler.finalize(false);
                close_ws_bounded(&mut ws, io_timeout).await;
                self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                return Err(err);
            }

            let ack = match recv_control_frame(&mut ws, io_timeout, &endpoint, false).await {
                Ok(frame) => frame,
                Err(err) => {
                    let _ = handler.finalize(false);
                    close_ws_bounded(&mut ws, io_timeout).await;
                    self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                    return Err(err);
                }
            };

            match ack {
                ControlFrame::SyncAck { accepted: true, .. } => {}
                ControlFrame::SyncAck {
                    accepted: false,
                    reason,
                } => {
                    let _ = handler.finalize(false);
                    close_ws_bounded(&mut ws, io_timeout).await;
                    let err = WeftError::ProtocolError(
                        reason.unwrap_or_else(|| "document not shared".to_string()),
                    );
                    self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                    return Err(err);
                }
                ControlFrame::SyncError { code, message } => {
                    let _ = handler.finalize(false);
                    close_ws_bounded(&mut ws, io_timeout).await;
                    let err = WeftError::ProtocolError(format!("{code}: {message}"));
                    self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                    return Err(err);
                }
                _ => {
                    let _ = handler.finalize(false);
                    close_ws_bounded(&mut ws, io_timeout).await;
                    let err = WeftError::ProtocolError(
                        "expected SyncAck in response to SyncStart".to_string(),
                    );
                    self.emit_failure(&endpoint, Some(*doc_id), &err, Some(false));
                    return Err(err);
                }
            }

            match run_half_duplex_sync_loop(&mut ws, handler, &endpoint, io_timeout, true).await {
                Ok(stats) => {
                    close_ws_bounded(&mut ws, io_timeout).await;
                    self.diagnostic_sink
                        .emit(SyncDiagnosticEvent::SyncSessionCompleted {
                            endpoint,
                            doc_id: *doc_id,
                            rounds_completed: stats.rounds_completed,
                            bytes_sent: stats.bytes_sent,
                            bytes_received: stats.bytes_received,
                            converged: stats.converged,
                            inbound: false,
                        });
                    Ok(SyncSessionOutcome {
                        doc_id: *doc_id,
                        rounds_completed: stats.rounds_completed,
                        bytes_sent: stats.bytes_sent,
                        bytes_received: stats.bytes_received,
                        converged: stats.converged,
                        new_heads: stats.new_heads,
                    })
                }
                Err(failure) => {
                    close_ws_bounded(&mut ws, io_timeout).await;
                    self.emit_failure(
                        &endpoint,
                        Some(*doc_id),
                        &failure.error,
                        Some(failure.partial_state_saved),
                    );
                    Err(failure.error)
                }
            }
        })
    }
}

fn map_handshake_ws_err(endpoint: &str, err: WsError) -> WeftError {
    match err {
        WsError::Http(resp) => WeftError::ProtocolError(format!(
            "WebSocket handshake rejected with HTTP {}",
            resp.status()
        )),
        WsError::Url(url_err) => {
            WeftError::ProtocolError(format!("invalid peer WebSocket URL: {url_err}"))
        }
        WsError::Protocol(
            ProtocolError::ResetWithoutClosingHandshake | ProtocolError::HandshakeIncomplete,
        ) => WeftError::PeerUnreachable {
            endpoint: endpoint.to_string(),
            detail: err.to_string(),
        },
        WsError::Protocol(_)
        | WsError::Capacity(_)
        | WsError::Utf8(_)
        | WsError::AttackAttempt
        | WsError::HttpFormat(_) => {
            WeftError::ProtocolError(format!("WebSocket handshake protocol error: {err}"))
        }
        WsError::Io(_)
        | WsError::ConnectionClosed
        | WsError::AlreadyClosed
        | WsError::Tls(_)
        | WsError::WriteBufferFull(_) => WeftError::PeerUnreachable {
            endpoint: endpoint.to_string(),
            detail: err.to_string(),
        },
    }
}
