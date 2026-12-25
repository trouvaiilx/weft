//! Live-link framing (Stage 6f, `ADR-0011` §3).
//!
//! A live link is one QUIC bidirectional stream per document per peer. Each frame is a
//! big-endian `u32` length, a one-byte kind and the payload: raw Automerge sync bytes for
//! `Sync`, JSON for the small structured frames.

use iroh::endpoint::{RecvStream, SendStream};
use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};
use weft_core::{DocumentId, NodeId, WeftError};

use super::{ActivityKind, PresenceField};

/// Largest frame accepted, as for the LAN transport (`DEFAULT_MAX_MESSAGE_BYTES`).
pub(crate) const MAX_FRAME_BYTES: usize = crate::protocol::DEFAULT_MAX_MESSAGE_BYTES;

/// Largest [`Hello`] accepted. A real one takes about 1 KiB: a proof, a name and some addresses.
const MAX_HELLO_BYTES: usize = 64 * 1024;

const KIND_HELLO: u8 = 0x01;
const KIND_WELCOME: u8 = 0x02;
const KIND_REJECT: u8 = 0x03;
const KIND_SYNC: u8 = 0x10;
const KIND_HEADS: u8 = 0x11;
const KIND_PRESENCE: u8 = 0x20;
const KIND_ACTIVITY: u8 = 0x21;
const KIND_MEMBERS: u8 = 0x22;
const KIND_BYE: u8 = 0x30;

/// Who a peer says it is (`ASM-02`: names are self-asserted) and where to reach it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PeerCard {
    pub name: String,
    pub actor_hex: String,
    pub addr: EndpointAddr,
}

/// Opens a link: the document, proof of the room secret, and the opener's card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Hello {
    pub v: u8,
    pub doc_id: DocumentId,
    pub proof: String,
    pub card: PeerCard,
}

/// Accepts a link: the acceptor's own proof and card, and the members it knows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Welcome {
    pub proof: String,
    pub card: PeerCard,
    pub members: Vec<PeerCard>,
}

/// Where a body caret is: an Automerge cursor in a body, or an offset in a title (titles are
/// single values, so an offset is all there is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub(crate) enum CaretRef {
    Body { cursor: String },
    Title { offset: u32 },
}

/// A peer's presence as sent on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WirePresence {
    pub seq: u64,
    pub node_id: Option<NodeId>,
    pub field: Option<PresenceField>,
    pub anchor: Option<CaretRef>,
    pub head: Option<CaretRef>,
    pub typing: bool,
}

/// Why a peer ends a link on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bye {
    /// It stopped live, or Weft closed there.
    Stopped,
    /// It uses a new invite code now. Builds before this reason existed send and read only the
    /// frame kind, which means `Stopped`.
    CodeChanged,
}

const BYE_CODE_CHANGED: u8 = 1;

#[derive(Debug, Clone)]
pub(crate) enum Frame {
    Hello(Hello),
    Welcome(Welcome),
    Reject(String),
    Sync(Vec<u8>),
    Heads(Vec<String>),
    Presence(WirePresence),
    Activity(ActivityKind),
    Members(Vec<PeerCard>),
    Bye(Bye),
}

fn json<T: Serialize>(kind: u8, value: &T) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend(serde_json::to_vec(value).unwrap_or_default());
    out
}

impl Frame {
    /// Encodes the frame with its length prefix.
    pub(crate) fn encode(&self) -> Vec<u8> {
        let body = match self {
            Frame::Hello(v) => json(KIND_HELLO, v),
            Frame::Welcome(v) => json(KIND_WELCOME, v),
            Frame::Reject(v) => json(KIND_REJECT, v),
            Frame::Sync(bytes) => {
                let mut out = Vec::with_capacity(bytes.len() + 1);
                out.push(KIND_SYNC);
                out.extend_from_slice(bytes);
                out
            }
            Frame::Heads(v) => json(KIND_HEADS, v),
            Frame::Presence(v) => json(KIND_PRESENCE, v),
            Frame::Activity(v) => json(KIND_ACTIVITY, v),
            Frame::Members(v) => json(KIND_MEMBERS, v),
            Frame::Bye(Bye::Stopped) => vec![KIND_BYE],
            Frame::Bye(Bye::CodeChanged) => vec![KIND_BYE, BYE_CODE_CHANGED],
        };
        let mut framed = Vec::with_capacity(body.len() + 4);
        framed.extend_from_slice(&(body.len() as u32).to_be_bytes());
        framed.extend(body);
        framed
    }

    fn decode(body: &[u8]) -> Result<Self, WeftError> {
        let (&kind, payload) = body
            .split_first()
            .ok_or_else(|| WeftError::ProtocolError("empty live frame".into()))?;
        let bad = |_| WeftError::ProtocolError("malformed live frame".into());
        Ok(match kind {
            KIND_HELLO => Frame::Hello(serde_json::from_slice(payload).map_err(bad)?),
            KIND_WELCOME => Frame::Welcome(serde_json::from_slice(payload).map_err(bad)?),
            KIND_REJECT => Frame::Reject(serde_json::from_slice(payload).map_err(bad)?),
            KIND_SYNC => Frame::Sync(payload.to_vec()),
            KIND_HEADS => Frame::Heads(serde_json::from_slice(payload).map_err(bad)?),
            KIND_PRESENCE => Frame::Presence(serde_json::from_slice(payload).map_err(bad)?),
            KIND_ACTIVITY => Frame::Activity(serde_json::from_slice(payload).map_err(bad)?),
            KIND_MEMBERS => Frame::Members(serde_json::from_slice(payload).map_err(bad)?),
            KIND_BYE if payload.first() == Some(&BYE_CODE_CHANGED) => Frame::Bye(Bye::CodeChanged),
            KIND_BYE => Frame::Bye(Bye::Stopped),
            _ => return Err(WeftError::ProtocolError("unknown live frame kind".into())),
        })
    }
}

/// Reads one frame; `Ok(None)` when the peer finished the stream cleanly.
pub(crate) async fn read_frame(recv: &mut RecvStream) -> Result<Option<Frame>, WeftError> {
    read_frame_up_to(recv, MAX_FRAME_BYTES).await
}

/// Reads the first frame of someone who has not shown that they were invited yet.
pub(crate) async fn read_hello(recv: &mut RecvStream) -> Result<Option<Frame>, WeftError> {
    read_frame_up_to(recv, MAX_HELLO_BYTES).await
}

async fn read_frame_up_to(
    recv: &mut RecvStream,
    max_bytes: usize,
) -> Result<Option<Frame>, WeftError> {
    let mut len = [0u8; 4];
    match recv.read_exact(&mut len).await {
        Ok(()) => {}
        Err(iroh::endpoint::ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(err) => return Err(interrupted(err)),
    }
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > max_bytes {
        return Err(WeftError::ProtocolError(
            "live frame size out of bounds".into(),
        ));
    }
    let mut body = vec![0u8; len];
    recv.read_exact(&mut body).await.map_err(interrupted)?;
    Frame::decode(&body).map(Some)
}

/// Writes encoded frame bytes.
pub(crate) async fn write_bytes(send: &mut SendStream, bytes: &[u8]) -> Result<(), WeftError> {
    send.write_all(bytes).await.map_err(interrupted)
}

pub(crate) fn interrupted(err: impl std::fmt::Display) -> WeftError {
    WeftError::TransportInterrupted {
        endpoint: "live".into(),
        partial_state_saved: false,
        detail: err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_and_json_frames_round_trip() {
        let frames = [
            Frame::Sync(vec![1, 2, 3]),
            Frame::Heads(vec!["ab".into()]),
            Frame::Activity(ActivityKind::Checkpoint {
                note: "Moved catering".into(),
            }),
            Frame::Bye(Bye::Stopped),
            Frame::Bye(Bye::CodeChanged),
        ];
        for frame in frames {
            let encoded = frame.encode();
            let len = u32::from_be_bytes(encoded[..4].try_into().unwrap()) as usize;
            assert_eq!(len, encoded.len() - 4);
            let decoded = Frame::decode(&encoded[4..]).expect("decode");
            assert_eq!(format!("{decoded:?}"), format!("{frame:?}"));
        }
    }

    #[test]
    fn unknown_kinds_are_protocol_errors() {
        assert!(matches!(
            Frame::decode(&[0x7f]),
            Err(WeftError::ProtocolError(_))
        ));
        assert!(Frame::decode(&[]).is_err());
    }
}
