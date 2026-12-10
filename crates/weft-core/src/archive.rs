//! Portable `.weft` archive v1 serialization and validation (`FR-031`, `ADR-0005`).

use std::str::FromStr;

use automerge::{ActorId, AutoCommit, ChangeHash, ReadDoc, ROOT};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::WeftError;
use crate::projection::validate_heads;
use crate::types::DocumentId;

/// Required format tag for `.weft` v1 archive envelopes.
pub const WEFT_ARCHIVE_FORMAT: &str = "weft-archive";

/// Supported `.weft` archive schema version.
pub const WEFT_ARCHIVE_SCHEMA_VERSION: u32 = 1;

/// JSON envelope for `.weft` archive v1 files (`Persistence-and-Transport.md` §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeftArchiveV1 {
    /// Fixed format tag (`"weft-archive"`).
    pub format: String,
    /// Archive schema version (`1`).
    pub schema_version: u32,
    /// Document identifier.
    pub doc_id: DocumentId,
    /// Document title at export time.
    pub title: String,
    /// Export timestamp in Unix epoch milliseconds.
    pub exported_at_ms: i64,
    /// Base64-encoded `AutoCommit::save()` binary payload.
    pub automerge_bytes_b64: String,
    /// Optional hex-encoded `last_seen_heads` (present only for personal backups).
    pub optional_local_last_seen_heads: Option<Vec<String>>,
}

/// Encodes a `.weft` v1 archive envelope from raw Automerge bytes and optional `last_seen_heads`.
pub(crate) fn encode_weft_archive(
    doc_id: DocumentId,
    title: String,
    exported_at_ms: i64,
    automerge_bytes: &[u8],
    last_seen_heads: Option<&[ChangeHash]>,
) -> Result<Vec<u8>, WeftError> {
    let envelope = WeftArchiveV1 {
        format: WEFT_ARCHIVE_FORMAT.to_string(),
        schema_version: WEFT_ARCHIVE_SCHEMA_VERSION,
        doc_id,
        title,
        exported_at_ms,
        automerge_bytes_b64: STANDARD.encode(automerge_bytes),
        optional_local_last_seen_heads: last_seen_heads
            .map(|heads| heads.iter().map(ToString::to_string).collect()),
    };
    serde_json::to_vec_pretty(&envelope)
        .map_err(|e| WeftError::ArchiveDecodeError(format!("failed to serialize archive: {e}")))
}

/// Validates and decodes a `.weft` v1 archive completely in memory before touching `LocalStore`.
pub(crate) fn decode_weft_archive(
    archive_bytes: &[u8],
    local_actor: ActorId,
) -> Result<(DocumentId, AutoCommit, Option<Vec<ChangeHash>>), WeftError> {
    let value: serde_json::Value = serde_json::from_slice(archive_bytes)
        .map_err(|e| WeftError::ArchiveDecodeError(format!("invalid archive JSON: {e}")))?;

    let format = value
        .get("format")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| WeftError::ArchiveDecodeError("missing or non-string 'format'".into()))?;
    if format != WEFT_ARCHIVE_FORMAT {
        return Err(WeftError::ArchiveDecodeError(format!(
            "unexpected archive format '{format}'"
        )));
    }

    let version_u64 = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            WeftError::ArchiveDecodeError("missing or invalid 'schema_version'".into())
        })?;
    let found = u32::try_from(version_u64).map_err(|_| {
        WeftError::ArchiveDecodeError(format!("schema_version out of range: {version_u64}"))
    })?;
    if found != WEFT_ARCHIVE_SCHEMA_VERSION {
        return Err(WeftError::UnsupportedArchiveVersion {
            found,
            supported: WEFT_ARCHIVE_SCHEMA_VERSION,
        });
    }

    let envelope: WeftArchiveV1 = serde_json::from_value(value)
        .map_err(|e| WeftError::ArchiveDecodeError(format!("invalid v1 archive fields: {e}")))?;

    let raw_bytes = STANDARD
        .decode(&envelope.automerge_bytes_b64)
        .map_err(|e| WeftError::ArchiveDecodeError(format!("invalid base64 payload: {e}")))?;

    let doc = AutoCommit::load(&raw_bytes)
        .map_err(|e| {
            WeftError::ArchiveDecodeError(format!("invalid Automerge payload in archive: {e}"))
        })?
        .with_actor(local_actor);

    match doc.get(ROOT, "title") {
        Ok(Some((val, _))) if val.as_str().is_some() => {}
        Ok(_) => {
            return Err(WeftError::ArchiveDecodeError(
                "archive Automerge document missing root title".into(),
            ));
        }
        Err(e) => {
            return Err(WeftError::ArchiveDecodeError(format!(
                "failed reading archive document title: {e}"
            )));
        }
    }

    let optional_last_seen = match envelope.optional_local_last_seen_heads {
        None => None,
        Some(head_hexes) => {
            if head_hexes.is_empty() {
                return Err(WeftError::InvalidHeads {
                    detail: "optional_local_last_seen_heads cannot be empty".into(),
                });
            }
            let mut parsed = Vec::with_capacity(head_hexes.len());
            for hex in &head_hexes {
                let hash = ChangeHash::from_str(hex).map_err(|e| WeftError::InvalidHeads {
                    detail: format!("invalid embedded change hash '{hex}': {e}"),
                })?;
                parsed.push(hash);
            }
            validate_heads(&doc, &parsed)?;
            Some(parsed)
        }
    };

    Ok((envelope.doc_id, doc, optional_last_seen))
}
