//! Optional subnet mDNS discovery adapter (`FR-017`, `ASM-05`, `Persistence-and-Transport.md` §5).

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use mdns_sd::{DaemonEvent, ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use weft_core::{PeerAddress, WeftError};

use crate::diagnostics::{NoopDiagnosticSink, SyncDiagnosticEvent, SyncDiagnosticSink};
use crate::protocol::format_endpoint;

/// DNS-SD service type advertised and browsed for optional Weft LAN peer discovery.
pub const MDNS_SERVICE_TYPE: &str = "_weft._tcp.local.";

const FALLBACK_INSTANCE_LABEL: &str = "weft-peer";
const MAX_DNS_LABEL_BYTES: usize = 63;

/// Discovered LAN peer record surfaced by optional mDNS (`FR-017`, `Component-Design.md` §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    /// Human-readable peer instance label (unescaped first label of DNS-SD fullname).
    pub instance_name: String,
    /// Preferred resolved LAN TCP endpoint (`host`, `port`).
    pub address: PeerAddress,
}

/// Outcome of applying a resolved mDNS service entry to [`PeerRegistry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryUpsertOutcome {
    /// Ignored because the fullname matched this local instance.
    IgnoredSelf,
    /// Ignored because port was zero or no usable non-unspecified/non-multicast IP existed.
    IgnoredInvalidAddress,
    /// Entry already existed with identical peer name and address.
    Unchanged,
    /// New peer added to the registry.
    Inserted(DiscoveredPeer),
    /// Existing peer updated with a new name or preferred address.
    Updated(DiscoveredPeer),
}

/// Pure, deterministic in-memory peer table tracking discovered mDNS peers by fullname.
#[derive(Debug, Clone)]
pub struct PeerRegistry {
    self_fullname_lower: String,
    self_aliases_lower: BTreeSet<String>,
    entries: BTreeMap<String, DiscoveredPeer>,
}

impl PeerRegistry {
    /// Creates an empty registry filtering out `self_fullname` (case-insensitive).
    pub fn new(self_fullname: impl Into<String>) -> Self {
        let primary = self_fullname.into().trim().to_lowercase();
        let mut self_aliases_lower = BTreeSet::new();
        if !primary.is_empty() {
            self_aliases_lower.insert(primary.clone());
        }
        Self {
            self_fullname_lower: primary,
            self_aliases_lower,
            entries: BTreeMap::new(),
        }
    }

    /// Registers an alternate local fullname (e.g. after RFC 6762 name conflict resolution) to ignore.
    pub fn add_self_alias(&mut self, fullname: impl Into<String>) {
        let alias = fullname.into().trim().to_lowercase();
        if !alias.is_empty() {
            self.self_aliases_lower.insert(alias);
        }
    }

    /// Returns the primary lowercased local fullname filtered by this registry.
    pub fn self_fullname(&self) -> &str {
        &self.self_fullname_lower
    }

    /// Inserts or updates a resolved peer record, ignoring self and invalid addresses.
    pub fn upsert_resolved(
        &mut self,
        fullname: &str,
        instance_name: &str,
        port: u16,
        addrs: &[IpAddr],
    ) -> RegistryUpsertOutcome {
        let key = fullname.trim().to_lowercase();
        if key.is_empty() || self.self_aliases_lower.contains(&key) {
            return RegistryUpsertOutcome::IgnoredSelf;
        }
        if port == 0 {
            return RegistryUpsertOutcome::IgnoredInvalidAddress;
        }
        let Some(best_ip) = select_preferred_ip(addrs.iter().copied()) else {
            return RegistryUpsertOutcome::IgnoredInvalidAddress;
        };

        let clean_name = {
            let trimmed = instance_name.trim();
            if trimmed.is_empty() {
                "peer".to_string()
            } else {
                trimmed.to_string()
            }
        };

        let peer = DiscoveredPeer {
            instance_name: clean_name,
            address: PeerAddress {
                host: best_ip.to_string(),
                port,
            },
        };

        match self.entries.get(&key) {
            Some(existing) if existing == &peer => RegistryUpsertOutcome::Unchanged,
            Some(_) => {
                self.entries.insert(key, peer.clone());
                RegistryUpsertOutcome::Updated(peer)
            }
            None => {
                self.entries.insert(key, peer.clone());
                RegistryUpsertOutcome::Inserted(peer)
            }
        }
    }

    /// Removes a peer entry by DNS-SD `fullname`, returning the removed record if present.
    pub fn remove_by_fullname(&mut self, fullname: &str) -> Option<DiscoveredPeer> {
        let key = fullname.trim().to_lowercase();
        if key.is_empty() || self.self_aliases_lower.contains(&key) {
            return None;
        }
        self.entries.remove(&key)
    }

    /// Clears all discovered peer entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns a deterministically sorted, endpoint-deduplicated snapshot of live peers.
    pub fn snapshot_peers(&self) -> Vec<DiscoveredPeer> {
        let mut sorted: Vec<DiscoveredPeer> = self.entries.values().cloned().collect();
        sorted.sort_by(|a, b| {
            (
                a.instance_name.as_str(),
                a.address.host.as_str(),
                a.address.port,
            )
                .cmp(&(
                    b.instance_name.as_str(),
                    b.address.host.as_str(),
                    b.address.port,
                ))
        });

        let mut seen_addrs = BTreeSet::new();
        sorted.retain(|peer| seen_addrs.insert((peer.address.host.clone(), peer.address.port)));
        sorted
    }
}

/// Sanitizes an arbitrary display name into a valid, safe ASCII DNS-SD instance label (`<= 63` bytes).
pub fn sanitize_instance_label(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(MAX_DNS_LABEL_BYTES));

    for ch in raw.trim().chars() {
        if out.len() >= MAX_DNS_LABEL_BYTES {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if ch == ' ' {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else if !out.is_empty() && !out.ends_with('-') && !out.ends_with(' ') {
            out.push('-');
        }
    }

    let trimmed = out.trim_matches(|c| c == ' ' || c == '-');
    if trimmed.is_empty() {
        FALLBACK_INSTANCE_LABEL.to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_local_hostname(sanitized_label: &str, listen_port: u16) -> String {
    let mut slug = String::with_capacity(sanitized_label.len());
    for ch in sanitized_label.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() {
        FALLBACK_INSTANCE_LABEL
    } else {
        slug
    };
    let port_suffix = format!("-{listen_port}");
    let max_base_len = MAX_DNS_LABEL_BYTES.saturating_sub(port_suffix.len());
    let truncated = base[..base.len().min(max_base_len)].trim_end_matches('-');
    let host_label = if truncated.is_empty() {
        format!("weft{port_suffix}")
    } else {
        format!("{truncated}{port_suffix}")
    };
    format!("{host_label}.local.")
}

fn is_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    }
}

fn is_usable_peer_ip(ip: IpAddr) -> bool {
    if ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    if let IpAddr::V4(v4) = ip {
        if v4.is_broadcast() {
            return false;
        }
    }
    true
}

fn ip_preference_rank(ip: IpAddr) -> u8 {
    let link_local = is_link_local(ip);
    match (ip.is_ipv4(), ip.is_loopback(), link_local) {
        (true, false, false) => 0,
        (false, false, false) => 1,
        (true, true, false) => 2,
        (false, true, false) => 3,
        (true, false, true) => 4,
        _ => 5,
    }
}

/// Selects the best reachable peer IP address from candidate mDNS addresses.
///
/// Unspecified, multicast, and broadcast addresses are discarded, and routable
/// non-link-local IPv4/IPv6 addresses are preferred ahead of loopback and link-local addresses.
pub fn select_preferred_ip<I>(ips: I) -> Option<IpAddr>
where
    I: IntoIterator<Item = IpAddr>,
{
    ips.into_iter()
        .filter(|ip| is_usable_peer_ip(*ip))
        .min_by(|a, b| (ip_preference_rank(*a), *a).cmp(&(ip_preference_rank(*b), *b)))
}

fn emit_to_slot(sink_slot: &Arc<Mutex<Arc<dyn SyncDiagnosticSink>>>, event: SyncDiagnosticEvent) {
    if let Ok(guard) = sink_slot.lock() {
        guard.emit(event);
    }
}

/// Optional subnet mDNS discovery adapter; never required for manual `IP:port` sync (`FR-017`, `ASM-05`).
pub struct MdnsDiscovery {
    daemon: Option<ServiceDaemon>,
    registered_fullname: Option<String>,
    registry: Arc<Mutex<PeerRegistry>>,
    browse_thread: Option<JoinHandle<()>>,
    sink_slot: Arc<Mutex<Arc<dyn SyncDiagnosticSink>>>,
    pending_startup_event: Option<SyncDiagnosticEvent>,
}

impl std::fmt::Debug for MdnsDiscovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MdnsDiscovery")
            .field("enabled", &self.daemon.is_some())
            .finish()
    }
}

fn build_service_info(instance_name: &str, listen_port: u16) -> Result<ServiceInfo, WeftError> {
    if instance_name.trim().is_empty() {
        return Err(WeftError::InvalidOperation(
            "mDNS instance_name cannot be blank".to_string(),
        ));
    }
    if listen_port == 0 {
        return Err(WeftError::InvalidOperation(
            "mDNS listen_port must be non-zero".to_string(),
        ));
    }

    let sanitized_label = sanitize_instance_label(instance_name);
    let host_name = build_local_hostname(&sanitized_label, listen_port);
    // Only advertise protocol version in TXT metadata—never document catalogs or user content (`FR-018`, `NFR-010`).
    let txt_properties = [("version", "1")];
    let service_info = ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &sanitized_label,
        &host_name,
        "",
        listen_port,
        &txt_properties[..],
    )
    .map_err(|err| WeftError::InvalidOperation(format!("invalid mDNS service descriptor: {err}")))?
    .enable_addr_auto();

    Ok(service_info)
}

impl MdnsDiscovery {
    /// Starts optional mDNS advertisement and discovery, degrading gracefully to disabled if multicast fails (`ASM-05`).
    pub fn new_enabled(instance_name: &str, listen_port: u16) -> Result<Self, WeftError> {
        Self::new_enabled_inner(instance_name, listen_port, None)
    }

    /// Starts optional mDNS advertisement and discovery with a diagnostic sink attached before startup events.
    pub fn new_enabled_with_sink(
        instance_name: &str,
        listen_port: u16,
        sink: Arc<dyn SyncDiagnosticSink>,
    ) -> Result<Self, WeftError> {
        Self::new_enabled_inner(instance_name, listen_port, Some(sink))
    }

    fn new_enabled_inner(
        instance_name: &str,
        listen_port: u16,
        initial_sink: Option<Arc<dyn SyncDiagnosticSink>>,
    ) -> Result<Self, WeftError> {
        let service_info = build_service_info(instance_name, listen_port)?;

        let self_fullname = service_info.get_fullname().to_string();
        let registry = Arc::new(Mutex::new(PeerRegistry::new(self_fullname.clone())));
        let has_initial_sink = initial_sink.is_some();
        let sink_slot: Arc<Mutex<Arc<dyn SyncDiagnosticSink>>> = Arc::new(Mutex::new(
            initial_sink.unwrap_or_else(|| Arc::new(NoopDiagnosticSink)),
        ));

        let Ok(daemon) = ServiceDaemon::new() else {
            return Ok(Self::degraded_fallback(
                registry,
                sink_slot,
                has_initial_sink,
            ));
        };

        let monitor_rx = daemon.monitor().ok();
        if daemon.register(service_info).is_err() {
            let _ = daemon.shutdown();
            return Ok(Self::degraded_fallback(
                registry,
                sink_slot,
                has_initial_sink,
            ));
        }

        let Ok(browse_rx) = daemon.browse(MDNS_SERVICE_TYPE) else {
            let _ = daemon.unregister(&self_fullname);
            let _ = daemon.shutdown();
            return Ok(Self::degraded_fallback(
                registry,
                sink_slot,
                has_initial_sink,
            ));
        };

        let thread_registry = Arc::clone(&registry);
        let thread_sink = Arc::clone(&sink_slot);
        let browse_thread = std::thread::Builder::new()
            .name("weft-mdns-browse".to_string())
            .spawn(move || {
                run_browse_loop(browse_rx, monitor_rx, thread_registry, thread_sink);
            })
            .ok();

        let startup_event = SyncDiagnosticEvent::MdnsEnabled { listen_port };
        let pending_startup_event = if has_initial_sink {
            emit_to_slot(&sink_slot, startup_event);
            None
        } else {
            Some(startup_event)
        };

        Ok(Self {
            daemon: Some(daemon),
            registered_fullname: Some(self_fullname),
            registry,
            browse_thread,
            sink_slot,
            pending_startup_event,
        })
    }

    fn degraded_fallback(
        registry: Arc<Mutex<PeerRegistry>>,
        sink_slot: Arc<Mutex<Arc<dyn SyncDiagnosticSink>>>,
        has_initial_sink: bool,
    ) -> Self {
        let fallback_event = SyncDiagnosticEvent::MdnsFallbackDisabled {
            error_code: "MulticastUnavailable".to_string(),
        };
        let pending_startup_event = if has_initial_sink {
            emit_to_slot(&sink_slot, fallback_event);
            None
        } else {
            Some(fallback_event)
        };
        Self {
            daemon: None,
            registered_fullname: None,
            registry,
            browse_thread: None,
            sink_slot,
            pending_startup_event,
        }
    }

    /// Creates a dormant mDNS adapter with `daemon: None` (`is_enabled() == false`).
    pub fn new_disabled() -> Self {
        Self {
            daemon: None,
            registered_fullname: None,
            registry: Arc::new(Mutex::new(PeerRegistry::new(""))),
            browse_thread: None,
            sink_slot: Arc::new(Mutex::new(Arc::new(NoopDiagnosticSink))),
            pending_startup_event: None,
        }
    }

    /// Attaches a privacy-safe diagnostic sink for mDNS lifecycle and peer discovery events.
    pub fn with_diagnostic_sink(mut self, sink: Arc<dyn SyncDiagnosticSink>) -> Self {
        if let Ok(mut guard) = self.sink_slot.lock() {
            *guard = Arc::clone(&sink);
        }
        if let Some(event) = self.pending_startup_event.take() {
            sink.emit(event);
        }
        self
    }

    /// Returns `true` when the underlying `ServiceDaemon` is active.
    pub fn is_enabled(&self) -> bool {
        self.daemon.is_some()
    }

    /// Returns a deterministically sorted snapshot of currently discovered peers.
    pub fn snapshot_peers(&self) -> Vec<DiscoveredPeer> {
        match self.registry.lock() {
            Ok(guard) => guard.snapshot_peers(),
            Err(_) => Vec::new(),
        }
    }

    /// Unregisters the local advertisement and shuts down the mDNS daemon in place (no-op when disabled).
    pub fn shutdown(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            if let Some(fullname) = self.registered_fullname.take() {
                if let Ok(rx) = daemon.unregister(&fullname) {
                    let _ = rx.recv_timeout(Duration::from_millis(200));
                }
            }
            if let Ok(rx) = daemon.shutdown() {
                let _ = rx.recv_timeout(Duration::from_millis(500));
            }
            if let Some(handle) = self.browse_thread.take() {
                let _ = handle.join();
            }
            if let Ok(mut guard) = self.registry.lock() {
                guard.clear();
            }
            emit_to_slot(&self.sink_slot, SyncDiagnosticEvent::MdnsStopped);
        }
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_browse_loop(
    browse_rx: mdns_sd::Receiver<ServiceEvent>,
    monitor_rx: Option<mdns_sd::Receiver<DaemonEvent>>,
    registry: Arc<Mutex<PeerRegistry>>,
    sink_slot: Arc<Mutex<Arc<dyn SyncDiagnosticSink>>>,
) {
    while let Ok(event) = browse_rx.recv() {
        if let Some(ref mon) = monitor_rx {
            while let Ok(d_ev) = mon.try_recv() {
                if let DaemonEvent::NameChange(change) = d_ev {
                    if let Ok(mut reg) = registry.lock() {
                        reg.add_self_alias(change.new_name);
                    }
                }
            }
        }

        match event {
            ServiceEvent::ServiceResolved(resolved) => {
                let fullname = resolved.get_fullname().to_string();
                let instance_name = mdns_sd::instance_name_unescaped(&fullname);
                let port = resolved.get_port();
                let addrs: Vec<IpAddr> = resolved
                    .get_addresses()
                    .iter()
                    .map(|scoped| scoped.to_ip_addr())
                    .collect();

                let outcome = match registry.lock() {
                    Ok(mut reg) => reg.upsert_resolved(&fullname, &instance_name, port, &addrs),
                    Err(_) => continue,
                };
                match outcome {
                    RegistryUpsertOutcome::Inserted(peer)
                    | RegistryUpsertOutcome::Updated(peer) => {
                        emit_to_slot(
                            &sink_slot,
                            SyncDiagnosticEvent::MdnsPeerDiscovered {
                                endpoint: format_endpoint(&peer.address),
                            },
                        );
                    }
                    RegistryUpsertOutcome::IgnoredSelf
                    | RegistryUpsertOutcome::IgnoredInvalidAddress
                    | RegistryUpsertOutcome::Unchanged => {}
                }
            }
            ServiceEvent::ServiceRemoved(_ty, fullname) => {
                let removed = match registry.lock() {
                    Ok(mut reg) => reg.remove_by_fullname(&fullname),
                    Err(_) => continue,
                };
                if let Some(peer) = removed {
                    emit_to_slot(
                        &sink_slot,
                        SyncDiagnosticEvent::MdnsPeerRemoved {
                            endpoint: format_endpoint(&peer.address),
                        },
                    );
                }
            }
            ServiceEvent::SearchStopped(_) => break,
            ServiceEvent::SearchStarted(_) | ServiceEvent::ServiceFound(_, _) => {}
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn host_label_construction_satisfies_rfc_1123_and_length_bounds() {
        let label = sanitize_instance_label("Alice's Super Long Workspace Laptop Name 2026!");
        assert!(label.len() <= 63);
        let host = build_local_hostname(&label, 49152);
        assert!(host.ends_with(".local."));
        let host_prefix = host.strip_suffix(".local.").expect("suffix");
        assert!(host_prefix.len() <= 63);
        assert!(host_prefix
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
        assert!(!host_prefix.starts_with('-') && !host_prefix.ends_with('-'));
    }

    #[test]
    fn select_preferred_ip_ignores_broadcast_and_orders_loopback_after_lan() {
        assert_eq!(
            select_preferred_ip([
                IpAddr::V4(Ipv4Addr::BROADCAST),
                IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                IpAddr::V6("::1".parse::<Ipv6Addr>().unwrap()),
                IpAddr::V4(Ipv4Addr::LOCALHOST),
            ]),
            Some(IpAddr::V4(Ipv4Addr::LOCALHOST))
        );
    }

    #[test]
    fn build_service_info_sets_addr_auto_and_only_version_txt_property() {
        let info = build_service_info("Dr. Alice's Laptop", 9443).expect("valid ServiceInfo");
        assert_eq!(info.get_type(), MDNS_SERVICE_TYPE);
        assert_eq!(info.get_port(), 9443);
        assert!(info.is_addr_auto());
        assert_eq!(info.get_properties().len(), 1);
        assert_eq!(info.get_property_val_str("version"), Some("1"));
        assert!(info.get_fullname().ends_with(MDNS_SERVICE_TYPE));
    }

    #[test]
    fn new_enabled_with_sink_delivers_startup_and_single_shutdown_event() {
        struct Sink(Mutex<Vec<SyncDiagnosticEvent>>);
        impl SyncDiagnosticSink for Sink {
            fn emit(&self, event: SyncDiagnosticEvent) {
                self.0.lock().unwrap().push(event);
            }
        }

        let sink = Arc::new(Sink(Mutex::new(Vec::new())));
        let mut mdns =
            MdnsDiscovery::new_enabled_with_sink("UnitTestNode", 49153, sink.clone()).unwrap();
        let was_enabled = mdns.is_enabled();
        mdns.shutdown();
        drop(mdns);

        let events = sink.0.lock().unwrap();
        if was_enabled {
            assert!(events
                .iter()
                .any(|e| matches!(e, SyncDiagnosticEvent::MdnsEnabled { listen_port: 49153 })));
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, SyncDiagnosticEvent::MdnsStopped))
                    .count(),
                1
            );
        } else {
            assert!(events
                .iter()
                .any(|e| matches!(e, SyncDiagnosticEvent::MdnsFallbackDisabled { .. })));
        }
    }
}
