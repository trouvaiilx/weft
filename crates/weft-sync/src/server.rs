//! WebSocket-over-TCP LAN synchronization server and lifecycle handle.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_tungstenite::accept_hdr_async_with_config;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http;
use weft_core::{LocalStore, PeerAddress, SyncRoundHandler, WeftError, WeftService};

use crate::diagnostics::{
    weft_error_code, NoopDiagnosticSink, SyncDiagnosticEvent, SyncDiagnosticSink,
};
use crate::protocol::{
    build_ws_config, format_endpoint, strip_ipv6_brackets, ControlFrame, DEFAULT_IO_TIMEOUT_MS,
    DEFAULT_MAX_MESSAGE_BYTES, WS_PATH,
};
use crate::session::{
    close_ws_bounded, recv_initial_control_frame, redacted_error_summary,
    run_half_duplex_sync_loop, send_control_frame,
};

/// Connections served at once. A catalog or a sync is over in moments, so a whole team stays far
/// below this, while someone holding connections open cannot use up this computer's memory.
const MAX_CONNECTIONS: usize = 32;
/// How long to wait after a connection could not be accepted.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Incoming LAN WebSocket listener paired with shared `WeftService` access (`Component-Design.md` §3).
pub struct LanSyncServer<S: LocalStore + 'static> {
    service: Arc<Mutex<WeftService<S>>>,
    listener: TcpListener,
    bound_addr: PeerAddress,
    io_timeout_ms: u64,
    max_message_bytes: usize,
    diagnostic_sink: Arc<dyn SyncDiagnosticSink>,
}

/// Lifecycle handle for a spawned `LanSyncServer` background listener task.
pub struct LanSyncServerHandle {
    bound_addr: PeerAddress,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
    join_handle: Option<tokio::task::JoinHandle<()>>,
}

impl LanSyncServerHandle {
    /// Returns the actual bound socket address (`host`, `port`) of the spawned server.
    pub fn local_addr(&self) -> &PeerAddress {
        &self.bound_addr
    }

    /// Signals listener shutdown without awaiting task exit.
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }

    /// Signals listener shutdown and awaits clean termination of the accept loop task.
    pub async fn shutdown_and_wait(&mut self) {
        self.shutdown();
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.await;
        }
    }
}

impl Drop for LanSyncServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl<S: LocalStore + 'static> LanSyncServer<S> {
    /// As [`Self::listen`], for callers that are async already.
    pub async fn bind(
        addr: PeerAddress,
        service: Arc<Mutex<WeftService<S>>>,
    ) -> Result<Self, WeftError> {
        Self::listen(addr, service)
    }

    /// Binds a TCP listener for incoming WebSocket sync connections on `addr`, an IP address.
    /// Call it inside a Tokio runtime.
    pub fn listen(
        addr: PeerAddress,
        service: Arc<Mutex<WeftService<S>>>,
    ) -> Result<Self, WeftError> {
        let bare_host = strip_ipv6_brackets(&addr.host);
        let listener = std::net::TcpListener::bind((bare_host, addr.port))
            .and_then(|listener| {
                listener.set_nonblocking(true)?;
                TcpListener::from_std(listener)
            })
            .map_err(|err| WeftError::PersistenceError {
                operation: "lan_sync_bind".to_string(),
                detail: err.to_string(),
            })?;
        let local_sock = listener
            .local_addr()
            .map_err(|err| WeftError::PersistenceError {
                operation: "lan_sync_local_addr".to_string(),
                detail: err.to_string(),
            })?;
        let bound_addr = PeerAddress {
            host: local_sock.ip().to_string(),
            port: local_sock.port(),
        };

        Ok(Self {
            service,
            listener,
            bound_addr,
            io_timeout_ms: DEFAULT_IO_TIMEOUT_MS,
            max_message_bytes: DEFAULT_MAX_MESSAGE_BYTES,
            diagnostic_sink: Arc::new(NoopDiagnosticSink),
        })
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

    /// Attaches a privacy-safe diagnostic sink to observe server transport events.
    pub fn with_diagnostic_sink(mut self, sink: Arc<dyn SyncDiagnosticSink>) -> Self {
        self.diagnostic_sink = sink;
        self
    }

    /// Returns the bound listener address (`host`, `port`).
    pub fn local_addr(&self) -> &PeerAddress {
        &self.bound_addr
    }

    /// Runs the WebSocket accept loop for as long as the listener lives.
    pub async fn run_accept_loop(&self) -> Result<(), WeftError> {
        let (_tx, rx) = tokio::sync::oneshot::channel::<()>();
        self.run_accept_loop_until(rx).await
    }

    /// Spawns the server accept loop onto the current Tokio runtime and returns a lifecycle handle.
    pub fn spawn(self) -> LanSyncServerHandle {
        let bound_addr = self.bound_addr.clone();
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
        let join_handle = tokio::spawn(async move {
            let _ = self.run_accept_loop_until(shutdown_rx).await;
        });

        LanSyncServerHandle {
            bound_addr,
            shutdown_tx: Some(shutdown_tx),
            join_handle: Some(join_handle),
        }
    }

    async fn run_accept_loop_until(
        &self,
        mut shutdown_rx: tokio::sync::oneshot::Receiver<()>,
    ) -> Result<(), WeftError> {
        let listen_endpoint = format_endpoint(&self.bound_addr);
        self.diagnostic_sink
            .emit(SyncDiagnosticEvent::ServerListening {
                endpoint: listen_endpoint.clone(),
            });

        let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                accept_res = self.listener.accept() => {
                    match accept_res {
                        Ok((stream, remote_addr)) => {
                            // Dropping the stream closes it.
                            let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
                                continue;
                            };
                            let _ = stream.set_nodelay(true);
                            let service = Arc::clone(&self.service);
                            let sink = Arc::clone(&self.diagnostic_sink);
                            let io_timeout = Duration::from_millis(self.io_timeout_ms);
                            let max_message_bytes = self.max_message_bytes;
                            tokio::spawn(async move {
                                handle_connection(
                                    service,
                                    stream,
                                    remote_addr,
                                    io_timeout,
                                    max_message_bytes,
                                    sink,
                                )
                                .await;
                                drop(slot);
                            });
                        }
                        // One that went away before it was accepted, or too many open files here.
                        // The second lasts a while, and must not end LAN Sync for good.
                        Err(_) => tokio::time::sleep(ACCEPT_RETRY).await,
                    }
                }
            }
        }

        self.diagnostic_sink
            .emit(SyncDiagnosticEvent::ServerStopped {
                endpoint: listen_endpoint,
            });
        Ok(())
    }
}

async fn handle_connection<S: LocalStore + 'static>(
    service: Arc<Mutex<WeftService<S>>>,
    stream: TcpStream,
    remote_addr: SocketAddr,
    io_timeout: Duration,
    max_message_bytes: usize,
    diagnostic_sink: Arc<dyn SyncDiagnosticSink>,
) {
    let peer_endpoint = format_endpoint(&PeerAddress {
        host: remote_addr.ip().to_string(),
        port: remote_addr.port(),
    });
    let ws_config = build_ws_config(max_message_bytes);

    let check_request =
        |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
            let refuse = |status: http::StatusCode| {
                let mut refusal =
                    http::Response::new(status.canonical_reason().map(ToString::to_string));
                *refusal.status_mut() = status;
                Err(refusal)
            };
            // A web page may open a WebSocket to any address, this computer's included. The
            // browser then says which page it was, and Weft itself never does.
            if request.headers().contains_key(http::header::ORIGIN) {
                refuse(http::StatusCode::FORBIDDEN)
            } else if request.uri().path() != WS_PATH {
                refuse(http::StatusCode::NOT_FOUND)
            } else {
                Ok(response)
            }
        };

    let mut ws = match tokio::time::timeout(
        io_timeout,
        accept_hdr_async_with_config(stream, check_request, Some(ws_config)),
    )
    .await
    {
        Ok(Ok(ws)) => ws,
        Ok(Err(_)) => {
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint,
                doc_id: None,
                error_code: "ProtocolError".to_string(),
                partial_state_saved: None,
                inbound: true,
            });
            return;
        }
        Err(_) => {
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint,
                doc_id: None,
                error_code: "TransportInterrupted".to_string(),
                partial_state_saved: None,
                inbound: true,
            });
            return;
        }
    };

    let initial_frame = match recv_initial_control_frame(&mut ws, io_timeout, &peer_endpoint).await
    {
        Ok(Some(frame)) => frame,
        Ok(None) => return,
        Err(err) => {
            if matches!(err, WeftError::ProtocolError(_)) {
                let err_frame = ControlFrame::SyncError {
                    code: weft_error_code(&err).to_string(),
                    message: redacted_error_summary(&err).to_string(),
                };
                let _ = send_control_frame(
                    &mut ws,
                    &err_frame,
                    io_timeout.min(Duration::from_millis(500)),
                    &peer_endpoint,
                    false,
                )
                .await;
            }
            close_ws_bounded(&mut ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint,
                doc_id: None,
                error_code: weft_error_code(&err).to_string(),
                partial_state_saved: None,
                inbound: true,
            });
            return;
        }
    };

    match initial_frame {
        ControlFrame::CatalogRequest => {
            handle_catalog_request(
                service,
                &mut ws,
                &peer_endpoint,
                io_timeout,
                &diagnostic_sink,
            )
            .await;
        }
        ControlFrame::SyncStart { doc_id } => {
            let peer_key = format!("inbound:{}", remote_addr.ip());
            handle_inbound_sync(
                service,
                &mut ws,
                &peer_endpoint,
                peer_key,
                doc_id,
                io_timeout,
                &diagnostic_sink,
            )
            .await;
        }
        _ => {
            let err = WeftError::ProtocolError("unexpected initial control frame".to_string());
            let err_frame = ControlFrame::SyncError {
                code: weft_error_code(&err).to_string(),
                message: redacted_error_summary(&err).to_string(),
            };
            let _ =
                send_control_frame(&mut ws, &err_frame, io_timeout, &peer_endpoint, false).await;
            close_ws_bounded(&mut ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint,
                doc_id: None,
                error_code: weft_error_code(&err).to_string(),
                partial_state_saved: None,
                inbound: true,
            });
        }
    }
}

async fn handle_catalog_request<S: LocalStore + 'static>(
    service: Arc<Mutex<WeftService<S>>>,
    ws: &mut tokio_tungstenite::WebSocketStream<TcpStream>,
    peer_endpoint: &str,
    io_timeout: Duration,
    diagnostic_sink: &Arc<dyn SyncDiagnosticSink>,
) {
    // Acquire service mutex transiently and drop guard before any socket `.await`.
    let summaries_res = WeftService::lock_shared(&service).shared_doc_summaries();

    match summaries_res {
        Ok(shared_docs) => {
            let count = shared_docs.len();
            let resp = ControlFrame::CatalogResponse { shared_docs };
            if let Err(err) = send_control_frame(ws, &resp, io_timeout, peer_endpoint, false).await
            {
                close_ws_bounded(ws, io_timeout).await;
                diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                    endpoint: peer_endpoint.to_string(),
                    doc_id: None,
                    error_code: weft_error_code(&err).to_string(),
                    partial_state_saved: Some(false),
                    inbound: true,
                });
                return;
            }
            close_ws_bounded(ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::CatalogServed {
                endpoint: peer_endpoint.to_string(),
                shared_doc_count: count,
            });
        }
        Err(err) => {
            let err_frame = ControlFrame::SyncError {
                code: weft_error_code(&err).to_string(),
                message: redacted_error_summary(&err).to_string(),
            };
            let _ = send_control_frame(ws, &err_frame, io_timeout, peer_endpoint, false).await;
            close_ws_bounded(ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint.to_string(),
                doc_id: None,
                error_code: weft_error_code(&err).to_string(),
                partial_state_saved: Some(false),
                inbound: true,
            });
        }
    }
}

async fn handle_inbound_sync<S: LocalStore + 'static>(
    service: Arc<Mutex<WeftService<S>>>,
    ws: &mut tokio_tungstenite::WebSocketStream<TcpStream>,
    peer_endpoint: &str,
    peer_key: String,
    doc_id: weft_core::DocumentId,
    io_timeout: Duration,
    diagnostic_sink: &Arc<dyn SyncDiagnosticSink>,
) {
    diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionStarted {
        endpoint: peer_endpoint.to_string(),
        doc_id,
        inbound: true,
    });

    let mut session = match WeftService::open_inbound_sync_session(service, peer_key, doc_id) {
        Ok(session) => session,
        Err(err) => {
            let reason = match &err {
                WeftError::ProtocolError(msg) if msg == "document not shared" => msg.clone(),
                WeftError::ProtocolError(_) => "document not shared".to_string(),
                _ => weft_error_code(&err).to_string(),
            };
            let reject = ControlFrame::SyncAck {
                accepted: false,
                reason: Some(reason),
            };
            let _ = send_control_frame(ws, &reject, io_timeout, peer_endpoint, false).await;
            close_ws_bounded(ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint.to_string(),
                doc_id: Some(doc_id),
                error_code: weft_error_code(&err).to_string(),
                partial_state_saved: Some(false),
                inbound: true,
            });
            return;
        }
    };

    let ack = ControlFrame::SyncAck {
        accepted: true,
        reason: None,
    };
    if let Err(err) = send_control_frame(ws, &ack, io_timeout, peer_endpoint, false).await {
        let _ = session.finalize(false);
        close_ws_bounded(ws, io_timeout).await;
        diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
            endpoint: peer_endpoint.to_string(),
            doc_id: Some(doc_id),
            error_code: weft_error_code(&err).to_string(),
            partial_state_saved: Some(false),
            inbound: true,
        });
        return;
    }

    match run_half_duplex_sync_loop(ws, &mut session, peer_endpoint, io_timeout, false).await {
        Ok(stats) => {
            close_ws_bounded(ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionCompleted {
                endpoint: peer_endpoint.to_string(),
                doc_id,
                rounds_completed: stats.rounds_completed,
                bytes_sent: stats.bytes_sent,
                bytes_received: stats.bytes_received,
                converged: stats.converged,
                inbound: true,
            });
        }
        Err(failure) => {
            close_ws_bounded(ws, io_timeout).await;
            diagnostic_sink.emit(SyncDiagnosticEvent::SyncSessionFailed {
                endpoint: peer_endpoint.to_string(),
                doc_id: Some(doc_id),
                error_code: weft_error_code(&failure.error).to_string(),
                partial_state_saved: Some(failure.partial_state_saved),
                inbound: true,
            });
        }
    }
}
