use std::sync::{Arc, Mutex};

use weft_core::{DocumentId, PeerAddress, SharedDocSummary, WeftError};
use weft_sync::{
    build_ws_config, decode_control_frame, encode_control_frame, format_endpoint,
    format_redacted_line, format_ws_url, strip_ipv6_brackets, weft_error_code, ControlFrame,
    NoopDiagnosticSink, SyncDiagnosticEvent, SyncDiagnosticSink, DEFAULT_IO_TIMEOUT_MS,
    DEFAULT_MAX_MESSAGE_BYTES, MAX_SYNC_ROUNDS, WS_PATH,
};

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<SyncDiagnosticEvent>>,
    lines: Mutex<Vec<String>>,
}

impl SyncDiagnosticSink for RecordingSink {
    fn emit(&self, event: SyncDiagnosticEvent) {
        let line = format_redacted_line(&event);
        self.lines.lock().expect("lines lock").push(line);
        self.events.lock().expect("events lock").push(event);
    }
}

#[test]
fn control_frame_roundtrip_all_seven_variants_and_json_type_tag() {
    let doc_id = DocumentId::new();
    let summary = SharedDocSummary {
        doc_id,
        title: "Shared Architecture Outline".to_string(),
        head_count: 4,
    };

    let frames: Vec<(&str, ControlFrame)> = vec![
        ("CatalogRequest", ControlFrame::CatalogRequest),
        (
            "CatalogResponse",
            ControlFrame::CatalogResponse {
                shared_docs: vec![summary],
            },
        ),
        ("SyncStart", ControlFrame::SyncStart { doc_id }),
        (
            "SyncAck",
            ControlFrame::SyncAck {
                accepted: true,
                reason: None,
            },
        ),
        (
            "SyncAck",
            ControlFrame::SyncAck {
                accepted: false,
                reason: Some("document not shared".to_string()),
            },
        ),
        ("SyncTurnIdle", ControlFrame::SyncTurnIdle),
        ("SyncEnd", ControlFrame::SyncEnd { converged: true }),
        ("SyncEnd", ControlFrame::SyncEnd { converged: false }),
        (
            "SyncError",
            ControlFrame::SyncError {
                code: "ProtocolError".to_string(),
                message: "unexpected frame".to_string(),
            },
        ),
    ];

    for (expected_tag, frame) in &frames {
        let encoded = encode_control_frame(frame).expect("encode control frame");
        let json: serde_json::Value = serde_json::from_str(&encoded).expect("valid JSON");
        assert_eq!(
            json.get("type").and_then(|v| v.as_str()),
            Some(*expected_tag),
            "serialized ControlFrame must have exact \"type\" tag"
        );
        let decoded = decode_control_frame(&encoded).expect("decode control frame");
        assert_eq!(&decoded, frame);
    }

    // Verify canonical Persistence-and-Transport.md §4.1 payloads decode cleanly.
    assert_eq!(
        decode_control_frame(r#"{"type":"CatalogRequest"}"#).unwrap(),
        ControlFrame::CatalogRequest
    );
    assert_eq!(
        decode_control_frame(r#"{"type":"SyncTurnIdle"}"#).unwrap(),
        ControlFrame::SyncTurnIdle
    );
    assert_eq!(
        decode_control_frame(r#"{"type":"SyncEnd","converged":true}"#).unwrap(),
        ControlFrame::SyncEnd { converged: true }
    );
}

#[test]
fn decode_control_frame_rejects_malformed_json_as_protocol_error() {
    let bad_inputs = [
        "",
        "{not valid json",
        r#"{"type":"UnknownVariant"}"#,
        r#"{"type":"SyncStart"}"#,
        r#"{"type":"SyncEnd","converged":"yes"}"#,
    ];

    for raw in bad_inputs {
        let err = decode_control_frame(raw).expect_err("malformed input must error");
        assert!(
            matches!(err, WeftError::ProtocolError(_)),
            "expected ProtocolError for `{raw}`, got {err:?}"
        );
    }
}

#[test]
fn ipv4_hostname_and_ipv6_formatting_and_protocol_constants() {
    assert_eq!(WS_PATH, "/weft/v1");
    assert_eq!(MAX_SYNC_ROUNDS, 128);
    const { assert!(DEFAULT_IO_TIMEOUT_MS > 0) };
    const { assert!(DEFAULT_MAX_MESSAGE_BYTES >= 1024 * 1024) };

    assert_eq!(strip_ipv6_brackets("127.0.0.1"), "127.0.0.1");
    assert_eq!(strip_ipv6_brackets("alice.local"), "alice.local");
    assert_eq!(strip_ipv6_brackets("::1"), "::1");
    assert_eq!(strip_ipv6_brackets("[::1]"), "::1");
    assert_eq!(strip_ipv6_brackets("  [2001:db8::1]  "), "2001:db8::1");
    assert_eq!(strip_ipv6_brackets("[::1"), "[::1");

    let ipv4 = PeerAddress {
        host: "192.168.1.42".to_string(),
        port: 9000,
    };
    let hostname = PeerAddress {
        host: "peer-laptop.local".to_string(),
        port: 8443,
    };
    let ipv6_unbracketed = PeerAddress {
        host: "::1".to_string(),
        port: 9000,
    };
    let ipv6_bracketed = PeerAddress {
        host: "[2001:db8::7]".to_string(),
        port: 9123,
    };

    assert_eq!(format_endpoint(&ipv4), "192.168.1.42:9000");
    assert_eq!(format_endpoint(&hostname), "peer-laptop.local:8443");
    assert_eq!(format_endpoint(&ipv6_unbracketed), "[::1]:9000");
    assert_eq!(format_endpoint(&ipv6_bracketed), "[2001:db8::7]:9123");

    assert_eq!(format_ws_url(&ipv4), "ws://192.168.1.42:9000/weft/v1");
    assert_eq!(
        format_ws_url(&hostname),
        "ws://peer-laptop.local:8443/weft/v1"
    );
    assert_eq!(format_ws_url(&ipv6_unbracketed), "ws://[::1]:9000/weft/v1");
    assert_eq!(
        format_ws_url(&ipv6_bracketed),
        "ws://[2001:db8::7]:9123/weft/v1"
    );
}

#[test]
fn build_ws_config_applies_message_and_frame_caps() {
    let default_cfg = build_ws_config(DEFAULT_MAX_MESSAGE_BYTES);
    assert_eq!(
        default_cfg.max_message_size,
        Some(DEFAULT_MAX_MESSAGE_BYTES)
    );
    assert_eq!(default_cfg.max_frame_size, Some(DEFAULT_MAX_MESSAGE_BYTES));

    let bounded_cfg = build_ws_config(65_536);
    assert_eq!(bounded_cfg.max_message_size, Some(65_536));
    assert_eq!(bounded_cfg.max_frame_size, Some(65_536));
}

#[test]
fn diagnostics_sink_redacts_user_content_across_catalog_sync_error_and_mdns_events() {
    let noop: Arc<dyn SyncDiagnosticSink> = Arc::new(NoopDiagnosticSink);
    noop.emit(SyncDiagnosticEvent::MdnsStopped);

    let recorder = Arc::new(RecordingSink::default());
    let sink: Arc<dyn SyncDiagnosticSink> = recorder.clone();

    let doc_id = DocumentId::new();
    let endpoint = "192.168.1.42:9000".to_string();
    let secret_doc_title = "CANARY_SECRET_DOC_TITLE";
    let secret_body = "CANARY_SECRET_NODE_BODY";
    let secret_note = "CANARY_SECRET_RATIONALE_NOTE";
    let secret_display_name = "CANARY_SECRET_DISPLAY_NAME";

    // Errors that might hold arbitrary detail strings must collapse to static redacted error codes.
    let raw_error = WeftError::ProtocolError(format!(
        "{secret_doc_title} {secret_body} {secret_note} {secret_display_name}"
    ));
    let unreachable_err = WeftError::PeerUnreachable {
        endpoint: endpoint.clone(),
        detail: "connection refused".to_string(),
    };
    let interrupted_err = WeftError::TransportInterrupted {
        endpoint: endpoint.clone(),
        partial_state_saved: true,
        detail: "unexpected EOF".to_string(),
    };

    let events = vec![
        SyncDiagnosticEvent::ServerListening {
            endpoint: endpoint.clone(),
        },
        SyncDiagnosticEvent::CatalogFetched {
            endpoint: endpoint.clone(),
            shared_doc_count: 2,
        },
        SyncDiagnosticEvent::CatalogServed {
            endpoint: endpoint.clone(),
            shared_doc_count: 1,
        },
        SyncDiagnosticEvent::SyncSessionStarted {
            endpoint: endpoint.clone(),
            doc_id,
            inbound: false,
        },
        SyncDiagnosticEvent::SyncSessionCompleted {
            endpoint: endpoint.clone(),
            doc_id,
            rounds_completed: 3,
            bytes_sent: 512,
            bytes_received: 1024,
            converged: true,
            inbound: false,
        },
        SyncDiagnosticEvent::SyncSessionFailed {
            endpoint: endpoint.clone(),
            doc_id: Some(doc_id),
            error_code: weft_error_code(&raw_error).to_string(),
            partial_state_saved: Some(false),
            inbound: true,
        },
        SyncDiagnosticEvent::SyncSessionFailed {
            endpoint: endpoint.clone(),
            doc_id: None,
            error_code: weft_error_code(&unreachable_err).to_string(),
            partial_state_saved: None,
            inbound: false,
        },
        SyncDiagnosticEvent::SyncSessionFailed {
            endpoint: endpoint.clone(),
            doc_id: Some(doc_id),
            error_code: weft_error_code(&interrupted_err).to_string(),
            partial_state_saved: Some(true),
            inbound: false,
        },
        SyncDiagnosticEvent::MdnsEnabled { listen_port: 9000 },
        SyncDiagnosticEvent::MdnsFallbackDisabled {
            error_code: "MulticastUnavailable".to_string(),
        },
        SyncDiagnosticEvent::MdnsPeerDiscovered {
            endpoint: endpoint.clone(),
        },
        SyncDiagnosticEvent::MdnsPeerRemoved {
            endpoint: endpoint.clone(),
        },
        SyncDiagnosticEvent::MdnsStopped,
        SyncDiagnosticEvent::ServerStopped {
            endpoint: endpoint.clone(),
        },
        // Even if someone passes unsafe prose in error_code or endpoint directly, formatter sanitizes it.
        SyncDiagnosticEvent::SyncSessionFailed {
            endpoint: format!("bad {secret_display_name} endpoint"),
            doc_id: Some(doc_id),
            error_code: format!("unsafe {secret_doc_title} leak"),
            partial_state_saved: Some(false),
            inbound: false,
        },
    ];

    for event in &events {
        assert_eq!(event.to_string(), format_redacted_line(event));
        let json = serde_json::to_string(event).expect("serialize SyncDiagnosticEvent");
        let roundtripped: SyncDiagnosticEvent =
            serde_json::from_str(&json).expect("deserialize SyncDiagnosticEvent");
        assert_eq!(&roundtripped, event);
        sink.emit(event.clone());
    }

    let lines = recorder.lines.lock().expect("lines lock");
    assert_eq!(lines.len(), 15);
    let combined = lines.join("\n");

    for forbidden in [
        secret_doc_title,
        secret_body,
        secret_note,
        secret_display_name,
    ] {
        assert!(
            !combined.contains(forbidden),
            "diagnostic output leaked forbidden content `{forbidden}`:\n{combined}"
        );
    }

    assert!(combined.contains(&endpoint));
    assert!(combined.contains(&doc_id.to_string()));
    assert!(combined.contains("rounds=3"));
    assert!(combined.contains("bytes_sent=512"));
    assert!(combined.contains("bytes_received=1024"));
    assert!(combined.contains("converged=true"));
    assert!(combined.contains("ProtocolError"));
    assert!(combined.contains("PeerUnreachable"));
    assert!(combined.contains("TransportInterrupted"));
    assert!(combined.contains("port=9000"));
}
