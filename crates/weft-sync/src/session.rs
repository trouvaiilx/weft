//! Shared WebSocket framing and alternating-turn half-duplex sync loop helpers.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::error::ProtocolError;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::WebSocketStream;
use weft_core::{SyncRoundHandler, WeftError};

use crate::diagnostics::weft_error_code;
use crate::protocol::{decode_control_frame, encode_control_frame, ControlFrame, MAX_SYNC_ROUNDS};

/// Decoded WebSocket payload frame skipping control `Ping`/`Pong` traffic.
pub(crate) enum WsPayload {
    Text(String),
    Binary(Vec<u8>),
}

/// Metrics returned by a completed half-duplex Automerge sync exchange.
pub(crate) struct ExchangeStats {
    pub rounds_completed: usize,
    pub bytes_sent: usize,
    pub bytes_received: usize,
    pub converged: bool,
    pub new_heads: Vec<String>,
}

/// Failure details returned after `handler.finalize(false)` cleanup has run.
pub(crate) struct ExchangeFailure {
    pub error: WeftError,
    pub partial_state_saved: bool,
}

enum TurnAction {
    Continue,
    Ended {
        converged: bool,
        new_heads: Vec<String>,
    },
}

enum TurnPhase {
    Send,
    Recv,
}

struct LoopState {
    peer_quiescent: bool,
    rounds_completed: usize,
    bytes_sent: usize,
    bytes_received: usize,
    received_binary_frames: usize,
}

enum StepError {
    NeedsFinalize(WeftError),
    AlreadyFinalized(WeftError),
}

/// Maps a `tokio-tungstenite` stream error during an active session to `ProtocolError` or `TransportInterrupted`.
pub(crate) fn map_ws_error(endpoint: &str, partial_state_saved: bool, err: WsError) -> WeftError {
    match err {
        WsError::Protocol(
            ProtocolError::ResetWithoutClosingHandshake | ProtocolError::HandshakeIncomplete,
        ) => WeftError::TransportInterrupted {
            endpoint: endpoint.to_string(),
            partial_state_saved,
            detail: err.to_string(),
        },
        WsError::Capacity(_) | WsError::Protocol(_) | WsError::Utf8(_) | WsError::AttackAttempt => {
            WeftError::ProtocolError(format!("websocket error: {err}"))
        }
        WsError::ConnectionClosed
        | WsError::AlreadyClosed
        | WsError::Io(_)
        | WsError::Tls(_)
        | WsError::WriteBufferFull(_)
        | WsError::Url(_)
        | WsError::Http(_)
        | WsError::HttpFormat(_) => WeftError::TransportInterrupted {
            endpoint: endpoint.to_string(),
            partial_state_saved,
            detail: err.to_string(),
        },
    }
}

/// Returns a privacy-safe static summary string for outbound `ControlFrame::SyncError` payloads.
pub(crate) fn redacted_error_summary(err: &WeftError) -> &'static str {
    match err {
        WeftError::ProtocolError(_) => "protocol violation",
        WeftError::PersistenceError { .. } => "storage persistence error",
        WeftError::CrdtError(_) => "crdt sync decode error",
        WeftError::TransportInterrupted { .. } => "transport interrupted",
        WeftError::DocumentNotFound(_) => "document not found",
        _ => "sync session failed",
    }
}

/// Sends a JSON `ControlFrame` as a `Message::Text` frame bounded by `io_timeout`.
pub(crate) async fn send_control_frame(
    ws: &mut WebSocketStream<TcpStream>,
    frame: &ControlFrame,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
) -> Result<(), WeftError> {
    let encoded = encode_control_frame(frame)?;
    send_ws_message(
        ws,
        Message::Text(encoded.into()),
        io_timeout,
        endpoint,
        partial_state_saved,
    )
    .await
}

/// Sends raw Automerge `sync::Message` bytes as a `Message::Binary` frame bounded by `io_timeout`.
pub(crate) async fn send_binary_frame(
    ws: &mut WebSocketStream<TcpStream>,
    bytes: Vec<u8>,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
) -> Result<(), WeftError> {
    send_ws_message(
        ws,
        Message::Binary(bytes.into()),
        io_timeout,
        endpoint,
        partial_state_saved,
    )
    .await
}

async fn send_ws_message(
    ws: &mut WebSocketStream<TcpStream>,
    msg: Message,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
) -> Result<(), WeftError> {
    match tokio::time::timeout(io_timeout, ws.send(msg)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(err)) => Err(map_ws_error(endpoint, partial_state_saved, err)),
        Err(_) => Err(WeftError::TransportInterrupted {
            endpoint: endpoint.to_string(),
            partial_state_saved,
            detail: format!(
                "websocket write timed out after {}ms",
                io_timeout.as_millis()
            ),
        }),
    }
}

async fn recv_ws_payload_inner(
    ws: &mut WebSocketStream<TcpStream>,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
    allow_clean_eof: bool,
) -> Result<Option<WsPayload>, WeftError> {
    loop {
        let next = tokio::time::timeout(io_timeout, ws.next())
            .await
            .map_err(|_| WeftError::TransportInterrupted {
                endpoint: endpoint.to_string(),
                partial_state_saved,
                detail: format!(
                    "websocket read timed out after {}ms",
                    io_timeout.as_millis()
                ),
            })?;

        match next {
            Some(Ok(Message::Ping(_))) => {
                // `tungstenite` automatically queues the matching `Pong` upon reading `Ping`;
                // flushing delivers it promptly before waiting on the next frame.
                let _ = tokio::time::timeout(io_timeout, ws.flush()).await;
            }
            Some(Ok(Message::Pong(_))) => {}
            Some(Ok(Message::Text(text))) => return Ok(Some(WsPayload::Text(text.to_string()))),
            Some(Ok(Message::Binary(bytes))) => return Ok(Some(WsPayload::Binary(bytes.to_vec()))),
            Some(Ok(Message::Close(_))) | None => {
                if allow_clean_eof {
                    return Ok(None);
                }
                return Err(WeftError::TransportInterrupted {
                    endpoint: endpoint.to_string(),
                    partial_state_saved,
                    detail: "websocket stream closed before session completion".to_string(),
                });
            }
            Some(Ok(Message::Frame(_))) => {
                return Err(WeftError::ProtocolError(
                    "unexpected raw websocket frame".to_string(),
                ));
            }
            Some(Err(err)) => return Err(map_ws_error(endpoint, partial_state_saved, err)),
        }
    }
}

/// Reads the next text or binary payload frame, answering/skipping `Ping`/`Pong` frames cleanly.
pub(crate) async fn recv_ws_payload(
    ws: &mut WebSocketStream<TcpStream>,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
) -> Result<WsPayload, WeftError> {
    match recv_ws_payload_inner(ws, io_timeout, endpoint, partial_state_saved, false).await? {
        Some(payload) => Ok(payload),
        None => Err(WeftError::TransportInterrupted {
            endpoint: endpoint.to_string(),
            partial_state_saved,
            detail: "websocket stream closed unexpectedly".to_string(),
        }),
    }
}

/// Reads the initial request `ControlFrame`, returning `Ok(None)` on a clean pre-request close.
pub(crate) async fn recv_initial_control_frame(
    ws: &mut WebSocketStream<TcpStream>,
    io_timeout: Duration,
    endpoint: &str,
) -> Result<Option<ControlFrame>, WeftError> {
    match recv_ws_payload_inner(ws, io_timeout, endpoint, false, true).await? {
        Some(WsPayload::Text(raw)) => decode_control_frame(&raw).map(Some),
        Some(WsPayload::Binary(_)) => Err(WeftError::ProtocolError(
            "expected JSON control frame, received binary frame".to_string(),
        )),
        None => Ok(None),
    }
}

/// Reads the next payload frame expecting a JSON `ControlFrame`.
pub(crate) async fn recv_control_frame(
    ws: &mut WebSocketStream<TcpStream>,
    io_timeout: Duration,
    endpoint: &str,
    partial_state_saved: bool,
) -> Result<ControlFrame, WeftError> {
    match recv_ws_payload(ws, io_timeout, endpoint, partial_state_saved).await? {
        WsPayload::Text(raw) => decode_control_frame(&raw),
        WsPayload::Binary(_) => Err(WeftError::ProtocolError(
            "expected JSON control frame, received binary frame".to_string(),
        )),
    }
}

/// Best-effort bounded WebSocket close handshake.
pub(crate) async fn close_ws_bounded(ws: &mut WebSocketStream<TcpStream>, io_timeout: Duration) {
    let close_timeout = io_timeout.min(Duration::from_millis(500));
    let _ = tokio::time::timeout(close_timeout, ws.close(None)).await;
}

/// Executes the strict one-frame-per-turn half-duplex `peer_quiescent` Automerge sync protocol
/// (`Synchronization-Design.md` §2.2), guaranteeing `handler.finalize(...)` is called on every path.
pub(crate) async fn run_half_duplex_sync_loop(
    ws: &mut WebSocketStream<TcpStream>,
    handler: &mut dyn SyncRoundHandler,
    endpoint: &str,
    io_timeout: Duration,
    client_initiates: bool,
) -> Result<ExchangeStats, ExchangeFailure> {
    let mut state = LoopState {
        peer_quiescent: false,
        rounds_completed: 0,
        bytes_sent: 0,
        bytes_received: 0,
        received_binary_frames: 0,
    };

    for _ in 0..MAX_SYNC_ROUNDS {
        let phases = if client_initiates {
            [TurnPhase::Send, TurnPhase::Recv]
        } else {
            [TurnPhase::Recv, TurnPhase::Send]
        };

        match run_iteration(ws, handler, endpoint, io_timeout, &mut state, phases).await {
            Ok(Some(stats)) => return Ok(stats),
            Ok(None) => {}
            Err(StepError::AlreadyFinalized(error)) => {
                return Err(ExchangeFailure {
                    error,
                    partial_state_saved: state.received_binary_frames > 0,
                });
            }
            Err(StepError::NeedsFinalize(error)) => {
                return Err(abort_exchange(
                    ws,
                    handler,
                    endpoint,
                    io_timeout,
                    client_initiates,
                    &state,
                    error,
                )
                .await);
            }
        }
    }

    let limit_err = WeftError::TransportInterrupted {
        endpoint: endpoint.to_string(),
        partial_state_saved: state.received_binary_frames > 0,
        detail: format!("exceeded maximum {MAX_SYNC_ROUNDS} sync rounds"),
    };
    Err(abort_exchange(
        ws,
        handler,
        endpoint,
        io_timeout,
        client_initiates,
        &state,
        limit_err,
    )
    .await)
}

async fn run_iteration(
    ws: &mut WebSocketStream<TcpStream>,
    handler: &mut dyn SyncRoundHandler,
    endpoint: &str,
    io_timeout: Duration,
    state: &mut LoopState,
    phases: [TurnPhase; 2],
) -> Result<Option<ExchangeStats>, StepError> {
    for (idx, phase) in phases.into_iter().enumerate() {
        let action = match phase {
            TurnPhase::Send => execute_send_turn(ws, handler, endpoint, io_timeout, state).await?,
            TurnPhase::Recv => execute_recv_turn(ws, handler, endpoint, io_timeout, state).await?,
        };
        if let TurnAction::Ended {
            converged,
            new_heads,
        } = action
        {
            if idx == 1 {
                state.rounds_completed += 1;
            }
            return Ok(Some(ExchangeStats {
                rounds_completed: state.rounds_completed,
                bytes_sent: state.bytes_sent,
                bytes_received: state.bytes_received,
                converged,
                new_heads,
            }));
        }
    }
    state.rounds_completed += 1;
    Ok(None)
}

async fn execute_send_turn(
    ws: &mut WebSocketStream<TcpStream>,
    handler: &mut dyn SyncRoundHandler,
    endpoint: &str,
    io_timeout: Duration,
    state: &mut LoopState,
) -> Result<TurnAction, StepError> {
    let partial = state.received_binary_frames > 0;
    let next_msg = handler
        .generate_next_message()
        .map_err(StepError::NeedsFinalize)?;

    match next_msg {
        Some(bytes) => {
            state.peer_quiescent = false;
            let len = bytes.len();
            send_binary_frame(ws, bytes, io_timeout, endpoint, partial)
                .await
                .map_err(StepError::NeedsFinalize)?;
            state.bytes_sent += len;
            Ok(TurnAction::Continue)
        }
        None if state.peer_quiescent && handler.is_converged() => {
            send_control_frame(
                ws,
                &ControlFrame::SyncEnd { converged: true },
                io_timeout,
                endpoint,
                partial,
            )
            .await
            .map_err(StepError::NeedsFinalize)?;
            let new_heads = handler
                .finalize(true)
                .map_err(StepError::AlreadyFinalized)?;
            Ok(TurnAction::Ended {
                converged: true,
                new_heads,
            })
        }
        None => {
            send_control_frame(
                ws,
                &ControlFrame::SyncTurnIdle,
                io_timeout,
                endpoint,
                partial,
            )
            .await
            .map_err(StepError::NeedsFinalize)?;
            Ok(TurnAction::Continue)
        }
    }
}

async fn execute_recv_turn(
    ws: &mut WebSocketStream<TcpStream>,
    handler: &mut dyn SyncRoundHandler,
    endpoint: &str,
    io_timeout: Duration,
    state: &mut LoopState,
) -> Result<TurnAction, StepError> {
    let partial = state.received_binary_frames > 0;
    let payload = recv_ws_payload(ws, io_timeout, endpoint, partial)
        .await
        .map_err(StepError::NeedsFinalize)?;

    match payload {
        WsPayload::Binary(bytes) => {
            handler
                .receive_message(&bytes)
                .map_err(StepError::NeedsFinalize)?;
            state.received_binary_frames += 1;
            state.bytes_received += bytes.len();
            state.peer_quiescent = false;
            Ok(TurnAction::Continue)
        }
        WsPayload::Text(raw) => {
            let frame = decode_control_frame(&raw).map_err(StepError::NeedsFinalize)?;
            match frame {
                ControlFrame::SyncTurnIdle => {
                    state.peer_quiescent = true;
                    Ok(TurnAction::Continue)
                }
                ControlFrame::SyncEnd { converged } => {
                    let new_heads = handler
                        .finalize(converged)
                        .map_err(StepError::AlreadyFinalized)?;
                    Ok(TurnAction::Ended {
                        converged,
                        new_heads,
                    })
                }
                ControlFrame::SyncError { code, message } => Err(StepError::NeedsFinalize(
                    WeftError::ProtocolError(format!("{code}: {message}")),
                )),
                _ => Err(StepError::NeedsFinalize(WeftError::ProtocolError(
                    "unexpected control frame during sync exchange".to_string(),
                ))),
            }
        }
    }
}

async fn abort_exchange(
    ws: &mut WebSocketStream<TcpStream>,
    handler: &mut dyn SyncRoundHandler,
    endpoint: &str,
    io_timeout: Duration,
    client_initiates: bool,
    state: &LoopState,
    mut error: WeftError,
) -> ExchangeFailure {
    if !client_initiates
        && (!matches!(error, WeftError::TransportInterrupted { .. })
            || state.rounds_completed >= MAX_SYNC_ROUNDS)
    {
        let err_frame = ControlFrame::SyncError {
            code: weft_error_code(&error).to_string(),
            message: redacted_error_summary(&error).to_string(),
        };
        let short_timeout = io_timeout.min(Duration::from_millis(500));
        let _ = send_control_frame(ws, &err_frame, short_timeout, endpoint, false).await;
    }

    let finalized_heads = handler.finalize(false);
    let partial_state_saved =
        state.received_binary_frames > 0 && finalized_heads.is_ok_and(|heads| !heads.is_empty());

    if let WeftError::TransportInterrupted {
        partial_state_saved: ref mut saved,
        ..
    } = error
    {
        *saved = partial_state_saved;
    }

    ExchangeFailure {
        error,
        partial_state_saved,
    }
}
