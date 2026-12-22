//! Invite codes for live documents (Stage 6f, `FR-038`, `ADR-0011` §2).
//!
//! An invite names the document, carries the room's random 32-byte secret and the inviter's
//! iroh address (its public key, home relay and direct IP addresses). Anyone holding it can
//! join; nobody without it can, because every live link proves knowledge of the secret.
//! It is plain text so it can be pasted into a chat: `weft:` followed by base64url JSON.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};
use weft_core::{DocumentId, WeftError};

/// The text every invite code starts with.
pub const INVITE_PREFIX: &str = "weft:";

const INVITE_VERSION: u8 = 1;
const MAX_INVITE_CHARS: usize = 8 * 1024;

/// A decoded invite code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    /// Format version (`1`).
    pub v: u8,
    /// The live document.
    pub doc_id: DocumentId,
    /// The room secret, hex-encoded (64 characters).
    pub secret: String,
    /// The document title when the invite was made, shown before joining.
    pub title: String,
    /// The inviter's self-asserted display name (`ASM-02`).
    pub inviter_name: String,
    /// Where to reach the inviter.
    pub inviter: EndpointAddr,
}

impl Invite {
    /// Encodes the invite as `weft:<base64url JSON>`.
    pub fn encode(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        format!("{INVITE_PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }

    /// Decodes an invite code. Whitespace around it is ignored; anything malformed is
    /// `InvalidOperation` with a message that never quotes the code.
    pub fn decode(code: &str) -> Result<Self, WeftError> {
        let invalid = || WeftError::InvalidOperation("that is not a Weft invite code".into());
        let trimmed = code.trim();
        if trimmed.len() > MAX_INVITE_CHARS {
            return Err(invalid());
        }
        let body = trimmed.strip_prefix(INVITE_PREFIX).ok_or_else(invalid)?;
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        let json = URL_SAFE_NO_PAD.decode(compact).map_err(|_| invalid())?;
        let invite: Invite = serde_json::from_slice(&json).map_err(|_| invalid())?;
        if invite.v != INVITE_VERSION {
            return Err(WeftError::InvalidOperation(
                "this invite was made by a newer version of Weft".into(),
            ));
        }
        secret_from_hex(&invite.secret).ok_or_else(invalid)?;
        Ok(invite)
    }

    /// The room secret as bytes.
    pub fn secret_bytes(&self) -> Option<[u8; 32]> {
        secret_from_hex(&self.secret)
    }

    pub(crate) fn new(
        doc_id: DocumentId,
        secret: &[u8; 32],
        title: String,
        inviter_name: String,
        inviter: EndpointAddr,
    ) -> Self {
        Self {
            v: INVITE_VERSION,
            doc_id,
            secret: secret_to_hex(secret),
            title,
            inviter_name,
            inviter,
        }
    }
}

pub(crate) fn secret_to_hex(secret: &[u8; 32]) -> String {
    secret.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn secret_from_hex(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Invite {
        let key = iroh::SecretKey::generate();
        Invite::new(
            DocumentId::new(),
            &[7u8; 32],
            "Campus Hackathon Plan".into(),
            "Avery".into(),
            EndpointAddr::new(key.public()),
        )
    }

    #[test]
    fn round_trips_and_ignores_surrounding_whitespace() {
        let invite = sample();
        let code = format!("  {}\n", invite.encode());
        assert_eq!(Invite::decode(&code).expect("decode"), invite);
        assert_eq!(invite.secret_bytes(), Some([7u8; 32]));
    }

    #[test]
    fn rejects_other_text_without_quoting_it() {
        for code in ["", "weft:", "weft:!!!", "hello", "weft:e30"] {
            let err = Invite::decode(code).expect_err(code);
            assert!(!format!("{err}").contains("!!!"));
        }
    }
}
