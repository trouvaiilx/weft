use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::process::Command;
use std::sync::{Arc, Mutex};

use weft_core::{PeerAddress, WeftError};
use weft_sync::mdns::{
    sanitize_instance_label, select_preferred_ip, PeerRegistry, RegistryUpsertOutcome,
};
use weft_sync::{
    format_redacted_line, DiscoveredPeer, MdnsDiscovery, SyncDiagnosticEvent, SyncDiagnosticSink,
    MDNS_SERVICE_TYPE,
};

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<SyncDiagnosticEvent>>,
    lines: Mutex<Vec<String>>,
}

impl RecordingSink {
    fn snapshot_events(&self) -> Vec<SyncDiagnosticEvent> {
        self.events.lock().expect("events lock").clone()
    }

    fn snapshot_lines(&self) -> Vec<String> {
        self.lines.lock().expect("lines lock").clone()
    }
}

impl SyncDiagnosticSink for RecordingSink {
    fn emit(&self, event: SyncDiagnosticEvent) {
        let line = format_redacted_line(&event);
        self.lines.lock().expect("lines lock").push(line);
        self.events.lock().expect("events lock").push(event);
    }
}

#[test]
fn test_017_mdns_disabled_lifecycle_and_discovered_peer_serde() {
    assert_eq!(MDNS_SERVICE_TYPE, "_weft._tcp.local.");

    let mut mdns = MdnsDiscovery::new_disabled();
    assert!(!mdns.is_enabled());
    assert!(mdns.snapshot_peers().is_empty());

    // Idempotent shutdown on disabled instance must be a no-op.
    mdns.shutdown();
    mdns.shutdown();
    assert!(!mdns.is_enabled());
    assert!(mdns.snapshot_peers().is_empty());

    let peer = DiscoveredPeer {
        instance_name: "Alice Laptop".to_string(),
        address: PeerAddress {
            host: "192.168.1.42".to_string(),
            port: 9000,
        },
    };
    let json = serde_json::to_string(&peer).expect("serialize DiscoveredPeer");
    let roundtripped: DiscoveredPeer =
        serde_json::from_str(&json).expect("deserialize DiscoveredPeer");
    assert_eq!(roundtripped, peer);
}

#[test]
fn test_017_mdns_validation_rejects_blank_name_and_zero_port() {
    for bad_name in ["", "   ", "\t\n"] {
        let err = MdnsDiscovery::new_enabled(bad_name, 9000)
            .expect_err("blank instance_name must be rejected");
        assert!(
            matches!(err, WeftError::InvalidOperation(_)),
            "expected InvalidOperation for {bad_name:?}, got {err:?}"
        );
    }

    let err_port = MdnsDiscovery::new_enabled("Alice Laptop", 0)
        .expect_err("listen_port == 0 must be rejected");
    assert!(
        matches!(err_port, WeftError::InvalidOperation(_)),
        "expected InvalidOperation for port 0, got {err_port:?}"
    );
}

#[test]
fn test_017_mdns_enabled_graceful_degradation_redacted_diagnostics_and_clean_shutdown() {
    let sink = Arc::new(RecordingSink::default());
    let secret_display_name = "Alice Secret Display Name";

    let mut mdns = MdnsDiscovery::new_enabled(secret_display_name, 49152)
        .expect("new_enabled must succeed or gracefully degrade")
        .with_diagnostic_sink(sink.clone());

    let peers = mdns.snapshot_peers();
    assert!(peers.iter().all(|p| p.instance_name != secret_display_name));

    let was_enabled = mdns.is_enabled();
    mdns.shutdown();
    assert!(!mdns.is_enabled());
    // Second shutdown is idempotent.
    mdns.shutdown();
    assert!(!mdns.is_enabled());
    assert!(mdns.snapshot_peers().is_empty());

    let events = sink.snapshot_events();
    let lines = sink.snapshot_lines();
    assert!(
        !events.is_empty(),
        "must emit MdnsEnabled or MdnsFallbackDisabled"
    );
    if was_enabled {
        assert!(events
            .iter()
            .any(|e| matches!(e, SyncDiagnosticEvent::MdnsEnabled { listen_port: 49152 })));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, SyncDiagnosticEvent::MdnsStopped))
                .count(),
            1,
            "MdnsStopped must fire exactly once on shutdown"
        );
    } else {
        assert!(events
            .iter()
            .any(|e| matches!(e, SyncDiagnosticEvent::MdnsFallbackDisabled { .. })));
    }

    let combined = lines.join("\n");
    assert!(
        !combined.contains(secret_display_name),
        "mDNS diagnostic logs must never leak display_name: {combined}"
    );
}

#[test]
fn test_017_dns_sd_label_sanitization_and_address_selection() {
    // Preserves readable ASCII names and spaces while staying safe and <= 63 bytes.
    assert_eq!(sanitize_instance_label("Alice Laptop"), "Alice Laptop");
    assert_eq!(
        sanitize_instance_label("  Alice   Laptop  "),
        "Alice Laptop"
    );

    // Strips dots, backslashes, control characters, and non-ASCII bytes safely.
    let tricky = sanitize_instance_label("Dr. Alice's\\Box\n\t 🚀");
    assert!(!tricky.is_empty());
    assert!(tricky.len() <= 63);
    assert!(tricky.is_ascii());
    assert!(!tricky.contains('.'));
    assert!(!tricky.contains('\\'));
    assert!(!tricky.chars().any(|c| c.is_control()));

    // Truncates overly long names cleanly within 63 UTF-8 bytes.
    let long = "VeryLongCollaboratorWorkspaceDeviceNameThatExceedsSixtyThreeBytes123456";
    let sanitized_long = sanitize_instance_label(long);
    assert!(sanitized_long.len() <= 63);
    assert!(!sanitized_long.is_empty());

    // Pure non-ASCII or symbol input falls back to a safe non-empty ASCII label.
    assert_eq!(sanitize_instance_label("🚀✨..."), "weft-peer");

    // Address filtering: rejects unspecified/multicast and prefers non-link-local IPv4 over link-local / IPv6.
    assert_eq!(
        select_preferred_ip([
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            IpAddr::V4(Ipv4Addr::new(224, 0, 0, 251)),
            IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            IpAddr::V6("ff02::fb".parse().unwrap()),
        ]),
        None
    );

    assert_eq!(
        select_preferred_ip([
            IpAddr::V6("fe80::1".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::new(169, 254, 10, 20)),
            IpAddr::V6("fd00::10".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42)),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
        ]),
        Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42)))
    );

    // Falls back to non-link-local IPv6 before loopback/link-local when no routable IPv4 exists.
    assert_eq!(
        select_preferred_ip([
            IpAddr::V6("fe80::1".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6("fd12:3456::7".parse().unwrap()),
        ]),
        Some(IpAddr::V6("fd12:3456::7".parse().unwrap()))
    );

    // Uses loopback before link-local when only loopback and link-local exist, and link-local IPv4 before IPv6.
    assert_eq!(
        select_preferred_ip([
            IpAddr::V6("fe80::1".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::new(169, 254, 1, 2)),
        ]),
        Some(IpAddr::V4(Ipv4Addr::new(169, 254, 1, 2)))
    );
}

#[test]
fn test_017_peer_registry_add_dedup_self_filter_remove_and_sort() {
    let self_full = "Alice Laptop._weft._tcp.local.";
    let mut reg = PeerRegistry::new(self_full);

    // Self-advertisement (case-insensitive) and conflict alias must be ignored.
    assert_eq!(
        reg.upsert_resolved(
            "alice laptop._weft._tcp.local.",
            "Alice Laptop",
            9000,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10))],
        ),
        RegistryUpsertOutcome::IgnoredSelf
    );
    reg.add_self_alias("Alice Laptop (2)._weft._tcp.local.");
    assert_eq!(
        reg.upsert_resolved(
            "Alice Laptop (2)._weft._tcp.local.",
            "Alice Laptop (2)",
            9000,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10))],
        ),
        RegistryUpsertOutcome::IgnoredSelf
    );
    assert!(reg.snapshot_peers().is_empty());

    // Invalid port / invalid addresses are ignored.
    assert_eq!(
        reg.upsert_resolved(
            "BadPeer._weft._tcp.local.",
            "BadPeer",
            0,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20))],
        ),
        RegistryUpsertOutcome::IgnoredInvalidAddress
    );
    assert_eq!(
        reg.upsert_resolved(
            "ZeroIp._weft._tcp.local.",
            "ZeroIp",
            9001,
            &[IpAddr::V4(Ipv4Addr::UNSPECIFIED)],
        ),
        RegistryUpsertOutcome::IgnoredInvalidAddress
    );

    // Insert Carol and Bob (out of alphabetical order) and verify deterministic sort.
    let carol = match reg.upsert_resolved(
        "Carol._weft._tcp.local.",
        "Carol",
        9002,
        &[
            IpAddr::V6("fe80::2".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)),
        ],
    ) {
        RegistryUpsertOutcome::Inserted(p) => p,
        other => panic!("expected Inserted for Carol, got {other:?}"),
    };
    assert_eq!(carol.address.host, "192.168.1.50");

    assert!(matches!(
        reg.upsert_resolved(
            "Bob._weft._tcp.local.",
            "Bob",
            9001,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 40))],
        ),
        RegistryUpsertOutcome::Inserted(_)
    ));

    // Re-resolving Bob with identical details is Unchanged (no duplicate).
    assert_eq!(
        reg.upsert_resolved(
            "bob._weft._tcp.local.",
            "Bob",
            9001,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 40))],
        ),
        RegistryUpsertOutcome::Unchanged
    );

    // Updating Bob's IP replaces existing entry rather than duplicating.
    assert!(matches!(
        reg.upsert_resolved(
            "bob._weft._tcp.local.",
            "Bob",
            9001,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 41))],
        ),
        RegistryUpsertOutcome::Updated(ref p) if p.address.host == "192.168.1.41"
    ));

    // Duplicate PeerAddress across two distinct fullnames deduplicates cleanly in snapshot_peers.
    assert!(matches!(
        reg.upsert_resolved(
            "Bob-Alt._weft._tcp.local.",
            "Bob-Alt",
            9001,
            &[IpAddr::V4(Ipv4Addr::new(192, 168, 1, 41))],
        ),
        RegistryUpsertOutcome::Inserted(_)
    ));

    let snap = reg.snapshot_peers();
    assert_eq!(snap.len(), 2);
    assert_eq!(snap[0].instance_name, "Bob");
    assert_eq!(snap[0].address.host, "192.168.1.41");
    assert_eq!(snap[1].instance_name, "Carol");

    // Removing Bob-Alt leaves Bob intact; removing Bob removes Bob.
    assert!(reg
        .remove_by_fullname("bob-alt._weft._tcp.local.")
        .is_some());
    assert_eq!(reg.snapshot_peers().len(), 2);
    assert_eq!(
        reg.remove_by_fullname("bob._weft._tcp.local.")
            .map(|p| p.instance_name),
        Some("Bob".to_string())
    );
    assert_eq!(reg.snapshot_peers().len(), 1);
    assert_eq!(reg.snapshot_peers()[0].instance_name, "Carol");
}

#[test]
fn lan_probe_runs_isolated_loopback_benchmark_and_validates_cli_args() {
    let exe = env!("CARGO_BIN_EXE_lan_probe");

    let ok = Command::new(exe)
        .args(["--nodes", "50", "--changes", "100"])
        .output()
        .expect("run lan_probe");
    assert!(
        ok.status.success(),
        "lan_probe failed: {}",
        String::from_utf8_lossy(&ok.stderr)
    );

    let stdout = String::from_utf8(ok.stdout).expect("utf8 stdout");
    let (json_block, summary_line) = stdout
        .split_once("\nSummary:")
        .expect("lan_probe output must contain JSON block followed by Summary line");
    assert!(!summary_line.trim().is_empty());

    let val: serde_json::Value =
        serde_json::from_str(json_block.trim()).expect("lan_probe JSON must parse");
    assert_eq!(val["workload_id"], "W_50_100");
    assert_eq!(val["live_nodes"], 50);
    assert_eq!(val["total_changes"], 100);
    assert_eq!(val["converged"], true);
    assert!(val["initial_rounds"].as_u64().unwrap_or(0) >= 1);
    assert!(val["tail_rounds"].as_u64().unwrap_or(0) >= 1);
    assert!(val["initial_bytes_received"].as_u64().unwrap_or(0) > 0);
    assert!(val["tail_bytes_sent"].as_u64().unwrap_or(0) > 0);
    assert!(val["tail_bytes_received"].as_u64().unwrap_or(0) > 0);
    assert!(
        val["bytes_sent"].as_u64().unwrap_or(0) + val["bytes_received"].as_u64().unwrap_or(0) > 0
    );
    assert!(val["wall_time_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
    assert!(val["initial_wall_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
    assert!(val["tail_wall_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
    assert!(val["doc_automerge_bytes"].as_u64().unwrap_or(0) > 0);

    // Invalid CLI flags / values must exit non-zero cleanly.
    let bad_nodes = Command::new(exe)
        .args(["--nodes", "0", "--changes", "100"])
        .output()
        .expect("run bad --nodes");
    assert!(!bad_nodes.status.success());
    assert!(String::from_utf8_lossy(&bad_nodes.stderr).contains("--nodes"));

    let bad_changes = Command::new(exe)
        .args(["--nodes", "10", "--changes", "1"])
        .output()
        .expect("run bad --changes");
    assert!(!bad_changes.status.success());
    assert!(String::from_utf8_lossy(&bad_changes.stderr).contains("--changes"));

    let bad_flag = Command::new(exe)
        .args(["--bogus"])
        .output()
        .expect("run bogus flag");
    assert!(!bad_flag.status.success());
    assert!(String::from_utf8_lossy(&bad_flag.stderr).contains("unknown argument"));
}
