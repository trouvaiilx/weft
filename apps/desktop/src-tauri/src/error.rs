use std::fmt;
use std::str::FromStr;

use automerge::ChangeHash;
use serde::{Deserialize, Serialize};
use weft_core::WeftError;
use weft_sync::live::{REJECT_BAD_INVITE, REJECT_NOT_LIVE};

/// IPC error payload serialized cleanly to TypeScript without leaking user content or OS paths (`NFR-010`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcError {
    /// Stable machine-readable error code matching `WeftError` variants or desktop boundary codes.
    pub code: String,
    /// Redacted human-readable diagnostic safe to surface in UI alerts and logs.
    pub message: String,
    /// Whether the user can recover or retry without restarting the workspace.
    pub recoverable: bool,
}

impl IpcError {
    /// Creates a redacted persistence `IpcError` for desktop file I/O failures without exposing OS paths.
    pub fn persistence(operation: &str) -> Self {
        Self {
            code: "PersistenceError".to_string(),
            message: format!(
                "Local persistence operation '{}' failed.",
                sanitize_ident(operation)
            ),
            recoverable: true,
        }
    }

    /// Creates an internal lock-failure `IpcError` when a state mutex is poisoned.
    pub fn internal_lock(context: &str) -> Self {
        Self {
            code: "InternalStateError".to_string(),
            message: format!(
                "Internal workspace lock failed during {}.",
                sanitize_ident(context)
            ),
            recoverable: false,
        }
    }
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for IpcError {}

impl From<&WeftError> for IpcError {
    fn from(err: &WeftError) -> Self {
        match err {
            WeftError::DocumentNotFound(doc_id) => Self {
                code: "DocumentNotFound".to_string(),
                message: format!("Document {doc_id} was not found."),
                recoverable: true,
            },
            WeftError::DocumentAlreadyExists(doc_id) => Self {
                code: "DocumentAlreadyExists".to_string(),
                message: format!("Document {doc_id} already exists in the workspace."),
                recoverable: true,
            },
            WeftError::NodeNotFound(node_id) => Self {
                code: "NodeNotFound".to_string(),
                message: format!("Node {node_id} was not found."),
                recoverable: true,
            },
            WeftError::NodeTombstoned(node_id) => Self {
                code: "NodeTombstoned".to_string(),
                message: format!("Node {node_id} has already been deleted."),
                recoverable: true,
            },
            WeftError::InvalidParent(node_id) => Self {
                code: "InvalidParent".to_string(),
                message: format!("Target parent node {node_id} is invalid for this operation."),
                recoverable: true,
            },
            WeftError::InvalidMoveCycle {
                node_id,
                target_parent,
            } => Self {
                code: "InvalidMoveCycle".to_string(),
                message: format!(
                    "Cannot move node {node_id} beneath {target_parent} because it would create a cycle."
                ),
                recoverable: true,
            },
            WeftError::InvalidOperation(msg) => Self {
                code: "InvalidOperation".to_string(),
                message: safe_invalid_operation_message(msg).to_string(),
                recoverable: true,
            },
            WeftError::InvalidHeads { .. } => Self {
                code: "InvalidHeads".to_string(),
                message: "One or more Automerge head hashes are invalid or missing from document history."
                    .to_string(),
                recoverable: true,
            },
            WeftError::EmptyRationaleNote => Self {
                code: "EmptyRationaleNote".to_string(),
                message: "Rationale note cannot be empty.".to_string(),
                recoverable: true,
            },
            WeftError::MissingLocalProfile => Self {
                code: "MissingLocalProfile".to_string(),
                message: "Local display name profile must be configured first.".to_string(),
                recoverable: true,
            },
            WeftError::CrdtError(_) => Self {
                code: "CrdtError".to_string(),
                message: "An internal CRDT document error occurred.".to_string(),
                recoverable: false,
            },
            WeftError::PersistenceError { operation, .. } => Self::persistence(operation),
            WeftError::WorkspaceInUse => Self {
                code: "WorkspaceInUse".to_string(),
                message: "These documents are open in another Weft.".to_string(),
                recoverable: false,
            },
            WeftError::WorkspaceTooNew => Self {
                code: "WorkspaceTooNew".to_string(),
                message: "A newer Weft was used with these documents.".to_string(),
                recoverable: false,
            },
            WeftError::ArchiveDecodeError(_) => Self {
                code: "ArchiveDecodeError".to_string(),
                message: "The file is not a Weft document, or it is damaged.".to_string(),
                recoverable: true,
            },
            WeftError::UnsupportedArchiveVersion { found, supported } => Self {
                code: "UnsupportedArchiveVersion".to_string(),
                message: if found > supported {
                    "The file was made with a newer Weft. Update Weft to open it.".to_string()
                } else {
                    format!("Archive version {found} is not supported (expected version {supported}).")
                },
                recoverable: true,
            },
            WeftError::PeerUnreachable { endpoint, .. } => Self {
                code: "PeerUnreachable".to_string(),
                message: format!(
                    "Could not reach LAN peer at {}.",
                    sanitize_endpoint(endpoint)
                ),
                recoverable: true,
            },
            WeftError::TransportInterrupted {
                endpoint,
                partial_state_saved,
                ..
            } => {
                let safe_ep = sanitize_endpoint(endpoint);
                let message = if *partial_state_saved {
                    format!(
                        "Connection to LAN peer {safe_ep} was interrupted; partial sync progress was saved."
                    )
                } else {
                    format!(
                        "Connection to LAN peer {safe_ep} was interrupted before any sync state was saved."
                    )
                };
                Self {
                    code: "TransportInterrupted".to_string(),
                    message,
                    recoverable: true,
                }
            }
            WeftError::ProtocolError(reason) if reason.contains("document not shared") => Self {
                code: "NotShared".to_string(),
                message: "This document is not being shared from that computer any more."
                    .to_string(),
                recoverable: true,
            },
            WeftError::ProtocolError(_) => Self {
                code: "ProtocolError".to_string(),
                message: "LAN sync protocol error occurred while communicating with the peer."
                    .to_string(),
                recoverable: true,
            },
        }
    }
}

impl From<WeftError> for IpcError {
    fn from(err: WeftError) -> Self {
        Self::from(&err)
    }
}

/// Parses hex-encoded `ChangeHash` strings into Automerge `ChangeHash` values,
/// returning `WeftError::InvalidHeads` on malformed hex without echoing raw input.
pub fn parse_heads_hex(raw: &[String]) -> Result<Vec<ChangeHash>, WeftError> {
    let mut parsed = Vec::with_capacity(raw.len());
    for (idx, hex) in raw.iter().enumerate() {
        let hash = ChangeHash::from_str(hex).map_err(|_| WeftError::InvalidHeads {
            detail: format!("malformed ChangeHash hex at index {idx}"),
        })?;
        parsed.push(hash);
    }
    Ok(parsed)
}

fn sanitize_ident(raw: &str) -> &str {
    if !raw.is_empty() && raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        raw
    } else {
        "storage"
    }
}

fn sanitize_endpoint(raw: &str) -> &str {
    if raw.contains(':')
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '[' | ']' | '-' | '%'))
    {
        raw
    } else {
        "redacted_endpoint"
    }
}

fn safe_invalid_operation_message(raw: &str) -> &'static str {
    match raw {
        "document title cannot be blank" => "Document title cannot be blank.",
        "display_name cannot be blank" => "Display name cannot be blank.",
        "node title cannot be blank" => "Node title cannot be blank.",
        "after_sibling cannot equal moved node_id" => {
            "Target sibling cannot be the moved node itself."
        }
        "reorder_node sibling bound cannot equal node_id" => {
            "Reorder sibling bound cannot be the node itself."
        }
        "reorder_node requires prev_sibling to precede next_sibling" => {
            "Previous sibling must precede next sibling."
        }
        "reorder_node requires at least one sibling bound when other siblings exist" => {
            "Reordering requires at least one neighboring sibling bound."
        }
        "export path cannot be blank" => "Export file path cannot be blank.",
        "import path cannot be blank" => "Import file path cannot be blank.",
        // Stage 6e rich bodies (`weft_core::rich_text`, `FR-035`).
        "a heading needs a level from 1 to 3" => "A heading needs a level from 1 to 3.",
        "only a heading has a level" => "Only a heading has a level.",
        "a block can be nested at most 6 levels deep" => {
            "A block can be nested at most 6 levels deep."
        }
        "a link must be an http, https or mailto address of at most 2048 characters" => {
            "A link must be a web (http, https) or email (mailto) address of at most 2,048 characters."
        }
        "node body has formatting; edit it as blocks" => {
            "This section has formatting; edit it in the section editor."
        }
        // Clashing edits (`weft_core::clash`, `FR-054`).
        "these words have changed since the review opened" => {
            "These words have changed since the review opened."
        }
        // Stage 6f live collaboration (`weft_sync::live`, `FR-038`).
        "that is not a Weft invite code" => {
            "That is not a Weft invite code. Check that all of it was copied."
        }
        "this invite was made by a newer version of Weft" => {
            "This invite was made by a newer version of Weft."
        }
        "this invite was made on this computer" => {
            "This invite was made on this computer. Send it to the people you want to invite."
        }
        "document is not live" => "This document is not live.",
        _ => "The requested operation is invalid in the current state.",
    }
}

/// Maps a failure to open the LAN Sync listener.
pub fn listen_error(_: WeftError) -> IpcError {
    IpcError {
        code: "ListenFailed".to_string(),
        message: "This computer did not let Weft open a port for LAN Sync.".to_string(),
        recoverable: true,
    }
}

/// Maps a live-collaboration failure to a message about people and invites rather than LAN
/// addresses (Stage 6f, `FR-038`); nothing in it quotes the invite or an address.
pub fn live_error(err: WeftError) -> IpcError {
    match err {
        WeftError::PeerUnreachable { .. } => IpcError {
            code: "PeerUnreachable".to_string(),
            message: "Could not reach anyone in this live document. The person who invited you \
                needs Weft open with the document live."
                .to_string(),
            recoverable: true,
        },
        WeftError::ProtocolError(reason) if reason == REJECT_BAD_INVITE => IpcError {
            code: "LiveCodeExpired".to_string(),
            message: "This invite code no longer works. Ask the person who sent it for the new \
                one."
                .to_string(),
            recoverable: true,
        },
        WeftError::ProtocolError(reason) if reason == REJECT_NOT_LIVE => IpcError {
            code: "LiveNotLive".to_string(),
            message: "This document is not live right now. Ask the person who sent the code to \
                go live, then join again."
                .to_string(),
            recoverable: true,
        },
        WeftError::ProtocolError(_) => IpcError {
            code: "LiveRejected".to_string(),
            message: "The invite was not accepted. Check that everyone has the same version of \
                Weft."
                .to_string(),
            recoverable: true,
        },
        WeftError::TransportInterrupted { .. } => IpcError {
            code: "TransportInterrupted".to_string(),
            message: "The connection dropped before the document arrived. Try again.".to_string(),
            recoverable: true,
        },
        other => IpcError::from(&other),
    }
}
