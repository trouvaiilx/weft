//! Live collaboration over iroh (Stage 6f, `FR-037`..`FR-046`, `ADR-0011`).
//!
//! A document a user puts live gets a *room*: a random 32-byte secret, shared through an
//! invite code, and the set of peers editing it. Every pair of peers in a room keeps one QUIC
//! stream open (a *link*) over an iroh connection, which iroh routes over the LAN, a
//! hole-punched internet path, or an encrypted relay, whichever works best. The same Automerge
//! sync protocol as the on-demand LAN sync runs on each link, but continuously: a local
//! change is sent to every linked peer at once, and each incoming message is answered.
//!
//! Performance rules, in order of the path an edit takes:
//! - The desktop commits typing on a short timer (`commit_live`) without writing to disk; the
//!   room writes the document at most once a second (`persist_live`).
//! - A change goes straight from its author to every peer (full mesh). Peers never forward it
//!   eagerly, which would multiply traffic by the room size; instead each peer announces its
//!   heads a moment after it changes, and a peer missing something pulls it. This also heals
//!   rooms where two members cannot reach each other directly.
//! - Events to the UI are coalesced per room (`PUMP_DELAY`), and presence is sent at most
//!   every `PRESENCE_GAP` with only the latest position.
//! - The service mutex is held only for single synchronous Automerge steps, never across I/O.

mod invite;
mod wire;

use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use automerge::ChangeHash;
use iroh::endpoint::{presets, BindOpts, Connection, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey, TransportAddr};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch, Notify};
use tokio::task::JoinHandle;
use weft_core::{DocumentId, LocalStore, NodeId, WeftError, WeftService};

use invite::{secret_from_hex, secret_to_hex};
pub use invite::{Invite, INVITE_PREFIX};
use wire::{read_frame, write_bytes, CaretRef, Frame, Hello, PeerCard, Welcome, WirePresence};

/// The ALPN that identifies Weft live links.
pub const LIVE_ALPN: &[u8] = b"weft/live/1";

const WIRE_VERSION: u8 = 1;
/// Longest a burst of UI events waits so it can go out as one.
const PUMP_DELAY: Duration = Duration::from_millis(33);
/// Shortest gap between two presence frames from this peer.
const PRESENCE_GAP: Duration = Duration::from_millis(40);
/// How long after a remote change a peer announces its heads to the rest of the room.
const HEADS_ANNOUNCE_DELAY: Duration = Duration::from_millis(1200);
/// Room housekeeping tick: disk writes; connection status every 2nd tick; redials and a heads
/// announcement every 5th.
const TICK: Duration = Duration::from_secs(1);
const DIAL_TIMEOUT: Duration = Duration::from_secs(12);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
const EKM_LABEL: &[u8] = b"weft-live/1 room proof";

// ---- Public types ------------------------------------------------------------------------

/// Which part of a section a caret is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceField {
    /// The section title.
    Title,
    /// The section body.
    Body,
}

/// Where the local user is, as the UI reports it. Offsets are UTF-16 code units into the
/// title, or into the body's plain projection (block texts joined with `\n`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceUpdate {
    /// The selected section, if any.
    pub node_id: Option<NodeId>,
    /// The field holding the caret, if any.
    pub field: Option<PresenceField>,
    /// Selection anchor.
    pub anchor: Option<u32>,
    /// Selection head (the caret).
    pub head: Option<u32>,
    /// True while the user is typing.
    pub typing: bool,
}

/// Another peer's presence, resolved against this replica.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PeerPresence {
    /// The peer's iroh endpoint id.
    pub peer_id: String,
    /// Self-asserted display name (`ASM-02`).
    pub name: String,
    /// The peer's Automerge actor, for a stable colour.
    pub actor_hex: String,
    /// Section, field and selection, as for [`PresenceUpdate`]. A body caret is `None` until
    /// the text it points into has arrived here.
    pub node_id: Option<NodeId>,
    pub field: Option<PresenceField>,
    pub anchor: Option<u32>,
    pub head: Option<u32>,
    pub typing: bool,
    /// When this peer last moved or typed, in local epoch milliseconds.
    pub active_at_ms: i64,
}

/// How a linked peer is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PathKind {
    /// Not linked right now; Weft keeps trying.
    Connecting,
    /// A direct path to a private (LAN) address.
    Lan,
    /// A direct path over the internet (hole-punched).
    Direct,
    /// Through an encrypted relay.
    Relay,
}

/// A room member as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MemberStatus {
    pub peer_id: String,
    pub name: String,
    pub actor_hex: String,
    pub path: PathKind,
    /// Round-trip time on the selected path.
    pub rtt_ms: Option<u32>,
}

/// One live document's state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoomStatus {
    pub doc_id: DocumentId,
    pub title: String,
    pub members: Vec<MemberStatus>,
    /// This installation's changes no peer has confirmed yet (edits waiting to send).
    pub queued_changes: usize,
    /// True until the first catch-up of a join has finished.
    pub joining: bool,
}

/// Something a person did, for notices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActivityKind {
    /// Joined the live document.
    Joined,
    /// Left it or lost the connection.
    Left,
    /// Saved a checkpoint with this note.
    Checkpoint { note: String },
}

/// What the live engine tells the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveEvent {
    /// Peers' changes were merged into the document.
    DocChanged {
        doc_id: DocumentId,
        heads: Vec<String>,
    },
    /// A join finished its first catch-up: the document is stored here now.
    Joined { doc_id: DocumentId },
    /// The latest presence of every peer in the room.
    Presence {
        doc_id: DocumentId,
        peers: Vec<PeerPresence>,
    },
    /// Members, connection paths and queued edits changed.
    Status(RoomStatus),
    /// The document is no longer live here (stopped, deleted, or a join that failed).
    Closed { doc_id: DocumentId },
    /// A notice.
    Activity {
        doc_id: DocumentId,
        peer_id: String,
        name: String,
        actor_hex: String,
        activity: ActivityKind,
        at_ms: i64,
    },
}

/// Receives [`LiveEvent`]s; the desktop forwards them to the webview.
pub trait LiveEventSink: Send + Sync {
    fn emit(&self, event: LiveEvent);
}

/// What a room keeps across restarts so it can be resumed: its secret and who was in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRecord {
    pub doc_id: DocumentId,
    pub secret: String,
    pub title: String,
    pub members: Vec<EndpointAddr>,
}

/// Relay use for a live node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveRelay {
    /// n0's public relays (they forward encrypted packets only).
    Default,
    /// No relays: LAN or directly reachable peers only (also used by tests).
    Disabled,
}

/// How to start a [`LiveNode`].
#[derive(Debug, Clone)]
pub struct LiveConfig {
    /// The installation's iroh secret key; keep it so the endpoint id stays the same.
    pub secret_key: [u8; 32],
    pub relay: LiveRelay,
    /// Bind to `127.0.0.1` only (tests).
    pub loopback_only: bool,
    /// Preferred UDP port, `0` for any. Keeping the port of the last run keeps the direct
    /// addresses in earlier invites and member lists valid on a LAN without relays; when it is
    /// taken, any free port is used.
    pub port: u16,
}

/// A fresh random iroh secret key for [`LiveConfig::secret_key`].
pub fn generate_secret_key() -> [u8; 32] {
    SecretKey::generate().to_bytes()
}

// ---- Node --------------------------------------------------------------------------------

/// The live engine: one iroh endpoint and the rooms it serves.
pub struct LiveNode<S: LocalStore + 'static> {
    inner: Arc<Inner<S>>,
    accept_task: Mutex<Option<JoinHandle<()>>>,
}

struct Me {
    name: String,
    actor_hex: String,
}

struct Inner<S: LocalStore + 'static> {
    endpoint: Endpoint,
    service: Arc<Mutex<WeftService<S>>>,
    sink: Arc<dyn LiveEventSink>,
    rooms: Mutex<HashMap<DocumentId, Arc<Room>>>,
    conns: Mutex<HashMap<EndpointId, Connection>>,
    me: Mutex<Me>,
}

struct Known {
    card: PeerCard,
    /// Linked now or recently; a member that is not is dialled by either side.
    seen_linked: bool,
}

#[derive(Default)]
struct Flags {
    doc_changed: bool,
    presence: bool,
    status: bool,
    send_presence: bool,
}

struct Room {
    doc_id: DocumentId,
    title: Mutex<String>,
    secret: Mutex<[u8; 32]>,
    links: Mutex<HashMap<EndpointId, Arc<Link>>>,
    known: Mutex<BTreeMap<EndpointId, Known>>,
    presence: Mutex<HashMap<EndpointId, (WirePresence, i64)>>,
    local_presence: Mutex<Option<WirePresence>>,
    presence_seq: AtomicU64,
    last_presence_sent: Mutex<Option<Instant>>,
    flags: Mutex<Flags>,
    notify: Notify,
    joining: AtomicBool,
    joined: Notify,
    shared_heads: Mutex<Vec<ChangeHash>>,
    announce_pending: AtomicBool,
    last_status: Mutex<Option<RoomStatus>>,
    closed: AtomicBool,
    /// Set when the room closes, so its timers stop at once (and release the endpoint).
    closing: watch::Sender<bool>,
}

struct Link {
    peer: EndpointId,
    initiator: EndpointId,
    card: PeerCard,
    conn: Connection,
    tx: mpsc::UnboundedSender<Vec<u8>>,
    state: Mutex<automerge::sync::State>,
    closed: AtomicBool,
    stop: watch::Sender<bool>,
}

impl Link {
    fn send(&self, frame: &Frame) {
        if !self.closed.load(Ordering::Relaxed) {
            let _ = self.tx.send(frame.encode());
        }
    }

    /// Ends the link: its writer flushes what is queued (such as a goodbye), finishes the
    /// stream and stops; its reader stops.
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.stop.send_replace(true);
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl<S: LocalStore + 'static> LiveNode<S> {
    /// Binds the iroh endpoint and starts accepting live links. Nothing is dialled until a
    /// document is put live or joined.
    pub async fn start(
        config: LiveConfig,
        service: Arc<Mutex<WeftService<S>>>,
        sink: Arc<dyn LiveEventSink>,
    ) -> Result<Self, WeftError> {
        let endpoint = match bind_endpoint(&config, config.port).await {
            Ok(endpoint) => endpoint,
            Err(_) if config.port != 0 => bind_endpoint(&config, 0).await?,
            Err(err) => return Err(err),
        };

        let (name, actor_hex) = {
            let svc = lock(&service);
            svc.get_local_profile()?
                .map(|p| (p.display_name, p.actor_id_hex))
                .unwrap_or_default()
        };
        let inner = Arc::new(Inner {
            endpoint,
            service,
            sink,
            rooms: Mutex::new(HashMap::new()),
            conns: Mutex::new(HashMap::new()),
            me: Mutex::new(Me { name, actor_hex }),
        });
        let accept_inner = Arc::clone(&inner);
        let accept_task = tokio::spawn(async move { accept_loop(accept_inner).await });
        Ok(Self {
            inner,
            accept_task: Mutex::new(Some(accept_task)),
        })
    }

    /// This installation's endpoint id.
    pub fn endpoint_id(&self) -> String {
        self.inner.endpoint.id().to_string()
    }

    /// The UDP port the node is bound to, to prefer it next time ([`LiveConfig::port`]).
    pub fn bound_port(&self) -> Option<u16> {
        self.inner
            .endpoint
            .bound_sockets()
            .iter()
            .find(|a| a.is_ipv4())
            .map(|a| a.port())
    }

    /// Updates the name and actor sent to peers (after a profile change).
    pub fn set_identity(&self, name: String, actor_hex: String) {
        *lock(&self.inner.me) = Me { name, actor_hex };
    }

    /// Whether `doc_id` is live here.
    pub fn is_live(&self, doc_id: DocumentId) -> bool {
        lock(&self.inner.rooms).contains_key(&doc_id)
    }

    /// Puts a stored document live, or resumes a saved room, and returns its invite code.
    /// `record` resumes a room with its old secret (so earlier invites stay valid) and
    /// redials its members.
    pub async fn go_live(
        &self,
        doc_id: DocumentId,
        title: String,
        record: Option<RoomRecord>,
    ) -> Result<String, WeftError> {
        if let Some(room) = self.room(doc_id) {
            *lock(&room.title) = title;
            return Ok(self.invite_for(&room));
        }
        {
            let mut svc = lock(&self.inner.service);
            svc.prepare_live_doc(doc_id)?;
            if svc.live_heads(doc_id).unwrap_or_default().is_empty() {
                svc.abandon_live_doc(doc_id);
                return Err(WeftError::DocumentNotFound(doc_id));
            }
        }
        let secret = record
            .as_ref()
            .and_then(|r| secret_from_hex(&r.secret))
            .unwrap_or_else(generate_secret_key);
        let room = self.open_room(doc_id, title, secret, false);
        if let Some(record) = record {
            let mut known = lock(&room.known);
            for addr in record.members {
                if addr.id != self.inner.endpoint.id() {
                    known.insert(
                        addr.id,
                        Known {
                            card: PeerCard {
                                name: String::new(),
                                actor_hex: String::new(),
                                addr,
                            },
                            seen_linked: false,
                        },
                    );
                }
            }
        }
        redial(&self.inner, &room, true);
        Ok(self.invite_for(&room))
    }

    /// Joins a live document from an invite code. A document not stored here yet is fetched;
    /// this returns once the first catch-up has finished (or failed).
    pub async fn join(&self, code: &str) -> Result<DocumentId, WeftError> {
        let invite = Invite::decode(code)?;
        let secret = invite
            .secret_bytes()
            .ok_or_else(|| WeftError::InvalidOperation("that is not a Weft invite code".into()))?;
        if invite.inviter.id == self.inner.endpoint.id() {
            return Err(WeftError::InvalidOperation(
                "this invite was made on this computer".into(),
            ));
        }
        if self.room(invite.doc_id).is_some() {
            return Ok(invite.doc_id);
        }
        let initial = lock(&self.inner.service).prepare_live_doc(invite.doc_id)?;
        let room = self.open_room(invite.doc_id, invite.title.clone(), secret, initial);
        lock(&room.known).insert(
            invite.inviter.id,
            Known {
                card: PeerCard {
                    name: invite.inviter_name.clone(),
                    actor_hex: String::new(),
                    addr: invite.inviter.clone(),
                },
                seen_linked: false,
            },
        );

        let joined = room.joined.notified();
        let outcome = match dial(&self.inner, &room, invite.inviter.clone()).await {
            Err(err) => Err(err),
            Ok(()) if initial && room.joining.load(Ordering::SeqCst) => {
                let arrived = tokio::time::timeout(JOIN_TIMEOUT, joined).await.is_ok();
                if arrived || !room.joining.load(Ordering::SeqCst) {
                    Ok(())
                } else {
                    Err(WeftError::TransportInterrupted {
                        endpoint: "live".into(),
                        partial_state_saved: false,
                        detail: "the document did not arrive in time".into(),
                    })
                }
            }
            Ok(()) => Ok(()),
        };
        if let Err(err) = outcome {
            // Nothing half-joined stays behind: no room, and no empty document.
            self.close_room(invite.doc_id, false);
            lock(&self.inner.service).abandon_live_doc(invite.doc_id);
            return Err(err);
        }
        Ok(invite.doc_id)
    }

    /// Takes a document off live: says goodbye to peers and writes what is pending.
    pub fn stop(&self, doc_id: DocumentId) {
        self.close_room(doc_id, true);
    }

    /// Takes every document off live, writing what is pending; links flush their goodbyes in
    /// the background. For app exit, where nothing can be awaited.
    pub fn stop_all(&self) {
        let ids: Vec<DocumentId> = lock(&self.inner.rooms).keys().copied().collect();
        for doc_id in ids {
            self.close_room(doc_id, true);
        }
    }

    /// The invite code of a live document.
    pub fn invite(&self, doc_id: DocumentId) -> Option<String> {
        self.room(doc_id).map(|room| self.invite_for(&room))
    }

    /// Replaces a live document's secret: earlier invites stop working and current members
    /// are disconnected; the new invite is returned.
    pub fn reset_invite(&self, doc_id: DocumentId) -> Option<String> {
        let room = self.room(doc_id)?;
        *lock(&room.secret) = generate_secret_key();
        let links: Vec<Arc<Link>> = lock(&room.links).drain().map(|(_, l)| l).collect();
        for link in links {
            link.send(&Frame::Bye);
            link.close();
        }
        lock(&room.known).clear();
        lock(&room.presence).clear();
        room.flag(|f| {
            f.status = true;
            f.presence = true;
        });
        Some(self.invite_for(&room))
    }

    /// Records for every live room, to resume them after a restart.
    pub fn records(&self) -> Vec<RoomRecord> {
        let rooms: Vec<Arc<Room>> = lock(&self.inner.rooms).values().cloned().collect();
        rooms
            .iter()
            .map(|room| RoomRecord {
                doc_id: room.doc_id,
                secret: secret_to_hex(&lock(&room.secret)),
                title: lock(&room.title).clone(),
                members: lock(&room.known)
                    .values()
                    .map(|k| k.card.addr.clone())
                    .collect(),
            })
            .collect()
    }

    /// Current status of every live room.
    pub fn statuses(&self) -> Vec<RoomStatus> {
        let rooms: Vec<Arc<Room>> = lock(&self.inner.rooms).values().cloned().collect();
        rooms
            .iter()
            .map(|room| room_status(&self.inner, room))
            .collect()
    }

    /// Current presence of every peer in a room.
    pub fn presence(&self, doc_id: DocumentId) -> Vec<PeerPresence> {
        self.room(doc_id)
            .map(|room| resolve_presence(&self.inner, &room))
            .unwrap_or_default()
    }

    /// Tells the room that local edits are ready: commits them (without a disk write) and
    /// sends them to every linked peer.
    pub fn local_change(&self, doc_id: DocumentId) {
        let Some(room) = self.room(doc_id) else {
            return;
        };
        let _ = lock(&self.inner.service).commit_live(doc_id);
        broadcast_sync(&self.inner, &room);
        room.flag(|f| f.status = true);
    }

    /// Records where the local user is and sends it to the room (throttled).
    pub fn update_presence(&self, doc_id: DocumentId, update: PresenceUpdate) {
        let Some(room) = self.room(doc_id) else {
            return;
        };
        let caret = |offset: Option<u32>| -> Option<CaretRef> {
            let offset = offset?;
            match (update.field, update.node_id) {
                (Some(PresenceField::Title), Some(_)) => Some(CaretRef::Title { offset }),
                (Some(PresenceField::Body), Some(node)) => lock(&self.inner.service)
                    .body_cursor(doc_id, node, offset as usize)
                    .map(|cursor| CaretRef::Body { cursor }),
                _ => None,
            }
        };
        let presence = WirePresence {
            seq: room.presence_seq.fetch_add(1, Ordering::SeqCst) + 1,
            node_id: update.node_id,
            field: update.field,
            anchor: caret(update.anchor),
            head: caret(update.head),
            typing: update.typing,
        };
        *lock(&room.local_presence) = Some(presence);
        room.flag(|f| f.send_presence = true);
    }

    /// Sends a notice (such as a saved checkpoint) to the room.
    pub fn send_activity(&self, doc_id: DocumentId, activity: ActivityKind) {
        if let Some(room) = self.room(doc_id) {
            for link in lock(&room.links).values() {
                link.send(&Frame::Activity(activity.clone()));
            }
        }
    }

    /// Writes every room's pending changes, says goodbye and closes the endpoint.
    pub async fn shutdown(&self) {
        self.stop_all();
        // Let the writers flush the goodbyes.
        tokio::time::sleep(Duration::from_millis(50)).await;
        if let Some(task) = lock(&self.accept_task).take() {
            task.abort();
        }
        self.inner.endpoint.close().await;
    }

    fn room(&self, doc_id: DocumentId) -> Option<Arc<Room>> {
        lock(&self.inner.rooms).get(&doc_id).cloned()
    }

    fn invite_for(&self, room: &Room) -> String {
        Invite::new(
            room.doc_id,
            &lock(&room.secret),
            lock(&room.title).clone(),
            lock(&self.inner.me).name.clone(),
            self.inner.endpoint.addr(),
        )
        .encode()
    }

    fn open_room(
        &self,
        doc_id: DocumentId,
        title: String,
        secret: [u8; 32],
        joining: bool,
    ) -> Arc<Room> {
        let room = Arc::new(Room {
            doc_id,
            title: Mutex::new(title),
            secret: Mutex::new(secret),
            links: Mutex::new(HashMap::new()),
            known: Mutex::new(BTreeMap::new()),
            presence: Mutex::new(HashMap::new()),
            local_presence: Mutex::new(None),
            presence_seq: AtomicU64::new(0),
            last_presence_sent: Mutex::new(None),
            flags: Mutex::new(Flags::default()),
            notify: Notify::new(),
            joining: AtomicBool::new(joining),
            joined: Notify::new(),
            shared_heads: Mutex::new(Vec::new()),
            announce_pending: AtomicBool::new(false),
            last_status: Mutex::new(None),
            closed: AtomicBool::new(false),
            closing: watch::channel(false).0,
        });
        lock(&self.inner.rooms).insert(doc_id, Arc::clone(&room));
        tokio::spawn(pump_loop(Arc::clone(&self.inner), Arc::clone(&room)));
        tokio::spawn(tick_loop(Arc::clone(&self.inner), Arc::clone(&room)));
        room.flag(|f| f.status = true);
        room
    }

    /// Closes a room. Its tasks end by themselves: writers flush their goodbye and finish
    /// their stream, readers stop, and the pump and timer see `closed`.
    fn close_room(&self, doc_id: DocumentId, persist: bool) {
        let Some(room) = lock(&self.inner.rooms).remove(&doc_id) else {
            return;
        };
        room.closed.store(true, Ordering::SeqCst);
        room.closing.send_replace(true);
        if persist {
            persist_room(&self.inner, &room);
        }
        let links: Vec<Arc<Link>> = lock(&room.links).drain().map(|(_, l)| l).collect();
        for link in &links {
            link.send(&Frame::Bye);
            link.close();
        }
        room.notify.notify_one();
        self.inner.sink.emit(LiveEvent::Closed { doc_id });
    }
}

async fn bind_endpoint(config: &LiveConfig, port: u16) -> Result<Endpoint, WeftError> {
    let bad_addr = |e: iroh::endpoint::InvalidSocketAddr| {
        WeftError::InvalidOperation(format!("live bind address: {e}"))
    };
    // `Minimal`, not `N0`: peers are dialled from the addresses in invites and member lists,
    // so nothing needs publishing to n0's address-lookup DNS (`ADR-0011` §2).
    let mut builder = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&config.secret_key))
        .alpns(vec![LIVE_ALPN.to_vec()])
        .relay_mode(match config.relay {
            LiveRelay::Default => RelayMode::Default,
            LiveRelay::Disabled => RelayMode::Disabled,
        });
    if config.loopback_only {
        builder = builder
            .clear_ip_transports()
            .bind_addr(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
            .map_err(bad_addr)?;
    } else if port != 0 {
        builder = builder
            .clear_ip_transports()
            .bind_addr(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)))
            .map_err(bad_addr)?
            .bind_addr_with_opts(
                SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)),
                BindOpts::default().set_is_required(false),
            )
            .map_err(bad_addr)?;
    }
    builder
        .bind()
        .await
        .map_err(|e| WeftError::PersistenceError {
            operation: "live_bind".into(),
            detail: e.to_string(),
        })
}

impl Room {
    fn flag(&self, set: impl FnOnce(&mut Flags)) {
        set(&mut lock(&self.flags));
        self.notify.notify_one();
    }
}

// ---- Links ---------------------------------------------------------------------------------

/// Resolves once the link is asked to stop (or its handle is gone).
async fn stop_requested(stopped: &mut watch::Receiver<bool>) {
    let _ = stopped.wait_for(|stop| *stop).await;
}

fn proof(
    conn: &Connection,
    secret: &[u8; 32],
    doc_id: DocumentId,
    role: u8,
) -> Option<blake3::Hash> {
    let mut ekm = [0u8; 32];
    conn.export_keying_material(&mut ekm, EKM_LABEL, doc_id.0.as_bytes())
        .ok()?;
    let mut input = [0u8; 33];
    input[0] = role;
    input[1..].copy_from_slice(&ekm);
    Some(blake3::keyed_hash(secret, &input))
}

fn proof_matches(expected: Option<blake3::Hash>, given: &str) -> bool {
    match (expected, blake3::Hash::from_hex(given)) {
        (Some(expected), Ok(given)) => expected == given,
        _ => false,
    }
}

fn my_card<S: LocalStore>(inner: &Inner<S>) -> PeerCard {
    let me = lock(&inner.me);
    PeerCard {
        name: me.name.clone(),
        actor_hex: me.actor_hex.clone(),
        addr: inner.endpoint.addr(),
    }
}

async fn connection_to<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    addr: EndpointAddr,
) -> Result<Connection, WeftError> {
    if let Some(conn) = lock(&inner.conns).get(&addr.id).cloned() {
        if conn.close_reason().is_none() {
            return Ok(conn);
        }
    }
    let id = addr.id;
    let conn = tokio::time::timeout(DIAL_TIMEOUT, inner.endpoint.connect(addr, LIVE_ALPN))
        .await
        .map_err(|_| WeftError::PeerUnreachable {
            endpoint: "live".into(),
            detail: "connection timed out".into(),
        })?
        .map_err(|e| WeftError::PeerUnreachable {
            endpoint: "live".into(),
            detail: e.to_string(),
        })?;
    lock(&inner.conns).insert(id, conn.clone());
    // The peer may open its own links over this connection later (one per room).
    serve_connection(Arc::clone(inner), conn.clone());
    Ok(conn)
}

/// Accepts the link streams a peer opens on `conn`, whichever side dialled it.
fn serve_connection<S: LocalStore + 'static>(inner: Arc<Inner<S>>, conn: Connection) {
    tokio::spawn(async move {
        while let Ok((send, recv)) = conn.accept_bi().await {
            let inner = Arc::clone(&inner);
            let conn = conn.clone();
            tokio::spawn(async move { accept_stream(inner, conn, send, recv).await });
        }
    });
}

/// Opens a link to `addr` for `room`.
async fn dial<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    addr: EndpointAddr,
) -> Result<(), WeftError> {
    let conn = connection_to(inner, addr).await?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(wire::interrupted)?;
    let secret = *lock(&room.secret);
    let hello = Hello {
        v: WIRE_VERSION,
        doc_id: room.doc_id,
        proof: proof(&conn, &secret, room.doc_id, b'o')
            .map(|h| h.to_hex().to_string())
            .unwrap_or_default(),
        card: my_card(inner),
    };
    write_bytes(&mut send, &Frame::Hello(hello).encode()).await?;
    let reply = tokio::time::timeout(HANDSHAKE_TIMEOUT, read_frame(&mut recv))
        .await
        .map_err(|_| wire::interrupted("no answer to the live hello"))??;
    match reply {
        Some(Frame::Welcome(welcome)) => {
            if !proof_matches(proof(&conn, &secret, room.doc_id, b'a'), &welcome.proof) {
                return Err(WeftError::ProtocolError(
                    "the peer could not prove it holds this invite".into(),
                ));
            }
            let me = inner.endpoint.id();
            learn_members(inner, room, welcome.members);
            establish(inner, room, conn, send, recv, welcome.card, me);
            Ok(())
        }
        Some(Frame::Reject(reason)) => Err(WeftError::ProtocolError(reason)),
        _ => Err(WeftError::ProtocolError(
            "unexpected answer to the live hello".into(),
        )),
    }
}

async fn accept_loop<S: LocalStore + 'static>(inner: Arc<Inner<S>>) {
    while let Some(incoming) = inner.endpoint.accept().await {
        let inner = Arc::clone(&inner);
        tokio::spawn(async move {
            let Ok(accepting) = incoming.accept() else {
                return;
            };
            let Ok(conn) = accepting.await else {
                return;
            };
            lock(&inner.conns).insert(conn.remote_id(), conn.clone());
            // One stream per room on a shared connection.
            serve_connection(inner, conn);
        });
    }
}

async fn accept_stream<S: LocalStore + 'static>(
    inner: Arc<Inner<S>>,
    conn: Connection,
    mut send: SendStream,
    mut recv: RecvStream,
) {
    let Ok(Ok(Some(Frame::Hello(hello)))) =
        tokio::time::timeout(HANDSHAKE_TIMEOUT, read_frame(&mut recv)).await
    else {
        return;
    };
    let reject = |reason: &str| Frame::Reject(reason.to_string()).encode();
    let room = lock(&inner.rooms).get(&hello.doc_id).cloned();
    let Some(room) = room else {
        let _ = write_bytes(&mut send, &reject("this document is not live here")).await;
        let _ = send.finish();
        return;
    };
    let secret = *lock(&room.secret);
    if hello.v != WIRE_VERSION
        || hello.card.addr.id != conn.remote_id()
        || !proof_matches(proof(&conn, &secret, room.doc_id, b'o'), &hello.proof)
    {
        let _ = write_bytes(&mut send, &reject("the invite is not valid")).await;
        let _ = send.finish();
        return;
    }
    let welcome = Welcome {
        proof: proof(&conn, &secret, room.doc_id, b'a')
            .map(|h| h.to_hex().to_string())
            .unwrap_or_default(),
        card: my_card(&inner),
        members: lock(&room.known)
            .values()
            .filter(|k| k.card.addr.id != conn.remote_id())
            .map(|k| k.card.clone())
            .collect(),
    };
    if write_bytes(&mut send, &Frame::Welcome(welcome).encode())
        .await
        .is_err()
    {
        return;
    }
    let initiator = conn.remote_id();
    establish(&inner, &room, conn, send, recv, hello.card, initiator);
}

/// Registers a link, keeping one per peer: of two links, the one opened by the lower endpoint
/// id wins on both sides, so simultaneous dials settle on the same link.
fn establish<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    conn: Connection,
    mut send: SendStream,
    recv: RecvStream,
    card: PeerCard,
    initiator: EndpointId,
) {
    let peer = card.addr.id;
    let peer_key = format!("live:{peer}");
    let state = lock(&inner.service)
        .live_sync_state(room.doc_id, &peer_key)
        .unwrap_or_else(|_| automerge::sync::State::new());
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (stop, _) = watch::channel(false);
    let link = Arc::new(Link {
        peer,
        initiator,
        card: card.clone(),
        conn,
        tx,
        state: Mutex::new(state),
        closed: AtomicBool::new(false),
        stop,
    });

    let replaced = {
        let mut links = lock(&room.links);
        match links.get(&peer) {
            Some(existing) if existing.initiator != initiator && existing.initiator < initiator => {
                // The existing link wins; drop this one.
                link.close();
                let _ = send.finish();
                return;
            }
            _ => links.insert(peer, Arc::clone(&link)),
        }
    };
    if let Some(old) = &replaced {
        old.close();
    }

    let is_new_member = {
        let mut known = lock(&room.known);
        let entry = known.entry(peer).or_insert(Known {
            card: card.clone(),
            seen_linked: false,
        });
        entry.card = card.clone();
        let first = !entry.seen_linked;
        entry.seen_linked = true;
        first
    };

    // Writer: frames go out in order; a failed write ends the link. On close it flushes
    // what is queued (a goodbye, say) and finishes the stream, which ends the peer's reader.
    let mut stopped = link.stop.subscribe();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                next = rx.recv() => match next {
                    Some(bytes) => {
                        if write_bytes(&mut send, &bytes).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
                _ = stop_requested(&mut stopped) => {
                    while let Ok(bytes) = rx.try_recv() {
                        if write_bytes(&mut send, &bytes).await.is_err() {
                            break;
                        }
                    }
                    break;
                }
            }
        }
        let _ = send.finish();
    });
    tokio::spawn(read_loop(
        Arc::clone(inner),
        Arc::clone(room),
        Arc::clone(&link),
        recv,
    ));

    // Start the exchange, tell the newcomer who else is here, and the rest about it.
    send_sync(inner, room, &link);
    if let Some(presence) = lock(&room.local_presence).clone() {
        link.send(&Frame::Presence(presence));
    }
    let others: Vec<PeerCard> = lock(&room.known)
        .values()
        .filter(|k| k.card.addr.id != peer)
        .map(|k| k.card.clone())
        .collect();
    if !others.is_empty() {
        link.send(&Frame::Members(others));
    }
    for other in lock(&room.links).values().filter(|l| l.peer != peer) {
        other.send(&Frame::Members(vec![card.clone()]));
    }
    if is_new_member && replaced.is_none() {
        emit_activity(inner, room, &card, ActivityKind::Joined);
    }
    room.flag(|f| {
        f.status = true;
        f.presence = true;
    });
}

async fn read_loop<S: LocalStore + 'static>(
    inner: Arc<Inner<S>>,
    room: Arc<Room>,
    link: Arc<Link>,
    mut recv: RecvStream,
) {
    let mut stopped = link.stop.subscribe();
    loop {
        if link.closed.load(Ordering::Relaxed) || room.closed.load(Ordering::Relaxed) {
            break;
        }
        let frame = tokio::select! {
            frame = read_frame(&mut recv) => frame,
            _ = stop_requested(&mut stopped) => break,
        };
        match frame {
            Ok(Some(frame)) => {
                if !handle_frame(&inner, &room, &link, frame) {
                    break;
                }
            }
            _ => break,
        }
    }
    link_lost(&inner, &room, &link);
}

/// Handles one frame; false ends the link.
fn handle_frame<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    link: &Arc<Link>,
    frame: Frame,
) -> bool {
    match frame {
        Frame::Sync(bytes) => on_sync(inner, room, link, &bytes),
        Frame::Heads(heads) => {
            on_heads(inner, room, link, &heads);
            true
        }
        Frame::Presence(presence) => {
            let mut map = lock(&room.presence);
            let previous = map.get(&link.peer);
            if previous.is_some_and(|(p, _)| p.seq >= presence.seq) {
                return true;
            }
            map.insert(link.peer, (presence, now_ms()));
            drop(map);
            room.flag(|f| f.presence = true);
            true
        }
        Frame::Activity(activity) => {
            if matches!(activity, ActivityKind::Checkpoint { .. }) {
                emit_activity(inner, room, &link.card, activity);
            }
            true
        }
        Frame::Members(cards) => {
            learn_members(inner, room, cards);
            true
        }
        Frame::Bye => false,
        Frame::Hello(_) | Frame::Welcome(_) | Frame::Reject(_) => false,
    }
}

fn on_sync<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    link: &Arc<Link>,
    bytes: &[u8],
) -> bool {
    let doc_id = room.doc_id;
    let (receipt, reply) = {
        let mut state = lock(&link.state);
        let mut svc = lock(&inner.service);
        let receipt = match svc.live_receive(doc_id, &mut state, bytes) {
            Ok(receipt) => receipt,
            Err(_) => return false,
        };
        let reply = svc.live_generate(doc_id, &mut state).ok().flatten();
        (receipt, reply)
    };
    if let Some(reply) = reply {
        link.send(&Frame::Sync(reply));
    }
    if receipt.in_sync {
        let heads = lock(&inner.service).live_heads(doc_id).unwrap_or_default();
        *lock(&room.shared_heads) = heads.iter().filter_map(|h| h.parse().ok()).collect();
        if room.joining.load(Ordering::SeqCst) {
            let done = lock(&inner.service)
                .complete_live_join(doc_id)
                .unwrap_or(false);
            if done {
                room.joining.store(false, Ordering::SeqCst);
                room.joined.notify_waiters();
                inner.sink.emit(LiveEvent::Joined { doc_id });
            }
        }
        room.flag(|f| f.status = true);
    }
    if receipt.heads_changed {
        room.flag(|f| f.doc_changed = true);
        schedule_heads_announce(inner, room);
    }
    true
}

/// Anti-entropy: a peer announced its heads. If either side lacks something, restart the
/// exchange on this link. Automerge holds a new message back while an earlier one is
/// unanswered (`in_flight`), and that answer may never come when the peer had nothing to
/// reply, so the announcement clears it; recording the announced heads makes the message ask
/// for exactly what is missing here.
fn on_heads<S: LocalStore>(inner: &Inner<S>, room: &Room, link: &Link, heads: &[String]) {
    let parsed: Vec<ChangeHash> = heads.iter().filter_map(|h| h.parse().ok()).collect();
    if parsed.len() != heads.len() {
        return;
    }
    let msg = {
        let mut state = lock(&link.state);
        let mut svc = lock(&inner.service);
        let ours = svc.live_heads(room.doc_id).unwrap_or_default();
        if ours.as_slice() == heads {
            return;
        }
        if !svc.live_has_heads(room.doc_id, &parsed) {
            state.their_heads = Some(parsed);
        }
        state.in_flight = false;
        svc.live_generate(room.doc_id, &mut state).ok().flatten()
    };
    if let Some(msg) = msg {
        link.send(&Frame::Sync(msg));
    }
}

/// Generates and sends the next sync message on one link, if there is anything to send.
fn send_sync<S: LocalStore>(inner: &Inner<S>, room: &Room, link: &Link) {
    let msg = {
        let mut state = lock(&link.state);
        lock(&inner.service)
            .live_generate(room.doc_id, &mut state)
            .ok()
            .flatten()
    };
    if let Some(msg) = msg {
        link.send(&Frame::Sync(msg));
    }
}

fn broadcast_sync<S: LocalStore>(inner: &Inner<S>, room: &Room) {
    let links: Vec<Arc<Link>> = lock(&room.links).values().cloned().collect();
    for link in links {
        send_sync(inner, room, &link);
    }
}

fn schedule_heads_announce<S: LocalStore + 'static>(inner: &Arc<Inner<S>>, room: &Arc<Room>) {
    if room.announce_pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let inner = Arc::clone(inner);
    let room_ref = Arc::clone(room);
    let mut closing = room.closing.subscribe();
    tokio::spawn(async move {
        tokio::select! {
            _ = tokio::time::sleep(HEADS_ANNOUNCE_DELAY) => {}
            _ = stop_requested(&mut closing) => return,
        }
        room_ref.announce_pending.store(false, Ordering::SeqCst);
        announce_heads(&inner, &room_ref);
    });
}

/// Tells every linked peer this replica's heads (a few dozen bytes each).
fn announce_heads<S: LocalStore>(inner: &Inner<S>, room: &Room) {
    let heads = lock(&inner.service)
        .live_heads(room.doc_id)
        .unwrap_or_default();
    if heads.is_empty() {
        return;
    }
    for link in lock(&room.links).values() {
        link.send(&Frame::Heads(heads.clone()));
    }
}

fn learn_members<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    cards: Vec<PeerCard>,
) {
    let me = inner.endpoint.id();
    let mut fresh = Vec::new();
    {
        let mut known = lock(&room.known);
        for card in cards {
            if card.addr.id == me {
                continue;
            }
            match known.get_mut(&card.addr.id) {
                Some(existing) => {
                    if existing.card.name.is_empty() {
                        existing.card.name = card.name.clone();
                    }
                    if existing.card.actor_hex.is_empty() {
                        existing.card.actor_hex = card.actor_hex.clone();
                    }
                    existing.card.addr.addrs.extend(card.addr.addrs.clone());
                }
                None => {
                    fresh.push(card.addr.clone());
                    known.insert(
                        card.addr.id,
                        Known {
                            card,
                            seen_linked: false,
                        },
                    );
                }
            }
        }
    }
    // Lower ids dial at once; higher ids wait for the redial tick in case the other side
    // dials first, which avoids most duplicate links.
    for addr in fresh {
        if me < addr.id {
            let inner = Arc::clone(inner);
            let room = Arc::clone(room);
            tokio::spawn(async move {
                let _ = dial(&inner, &room, addr).await;
            });
        }
    }
    room.flag(|f| f.status = true);
}

fn link_lost<S: LocalStore + 'static>(inner: &Arc<Inner<S>>, room: &Arc<Room>, link: &Arc<Link>) {
    link.close();
    let removed = {
        let mut links = lock(&room.links);
        match links.get(&link.peer) {
            Some(current) if Arc::ptr_eq(current, link) => links.remove(&link.peer).is_some(),
            _ => false,
        }
    };
    if !removed {
        return;
    }
    // Keep its sync state for the next link.
    let state = lock(&link.state).encode();
    let _ =
        lock(&inner.service).persist_live(room.doc_id, &[(format!("live:{}", link.peer), state)]);
    lock(&room.presence).remove(&link.peer);
    if let Some(known) = lock(&room.known).get_mut(&link.peer) {
        known.seen_linked = false;
    }
    if !room.closed.load(Ordering::SeqCst) {
        emit_activity(inner, room, &link.card, ActivityKind::Left);
    }
    room.flag(|f| {
        f.status = true;
        f.presence = true;
    });
}

fn emit_activity<S: LocalStore>(
    inner: &Inner<S>,
    room: &Room,
    card: &PeerCard,
    activity: ActivityKind,
) {
    inner.sink.emit(LiveEvent::Activity {
        doc_id: room.doc_id,
        peer_id: card.addr.id.to_string(),
        name: card.name.clone(),
        actor_hex: card.actor_hex.clone(),
        activity,
        at_ms: now_ms(),
    });
}

/// Dials known members that have no link. `eager` dials every one of them; otherwise only
/// those this peer should dial first, or that stayed unlinked for a whole round.
fn redial<S: LocalStore + 'static>(inner: &Arc<Inner<S>>, room: &Arc<Room>, eager: bool) {
    let me = inner.endpoint.id();
    let missing: Vec<EndpointAddr> = {
        let links = lock(&room.links);
        lock(&room.known)
            .values()
            .filter(|k| !links.contains_key(&k.card.addr.id))
            .filter(|k| eager || me < k.card.addr.id || !k.seen_linked)
            .map(|k| k.card.addr.clone())
            .collect()
    };
    for addr in missing {
        let inner = Arc::clone(inner);
        let room = Arc::clone(room);
        tokio::spawn(async move {
            let _ = dial(&inner, &room, addr).await;
        });
    }
}

// ---- Housekeeping and UI events ------------------------------------------------------------

async fn pump_loop<S: LocalStore + 'static>(inner: Arc<Inner<S>>, room: Arc<Room>) {
    loop {
        room.notify.notified().await;
        tokio::time::sleep(PUMP_DELAY).await;
        if room.closed.load(Ordering::SeqCst) {
            return;
        }
        let flags = std::mem::take(&mut *lock(&room.flags));
        if flags.send_presence {
            send_local_presence(&room);
        }
        if flags.doc_changed {
            let heads = lock(&inner.service)
                .live_heads(room.doc_id)
                .unwrap_or_default();
            inner.sink.emit(LiveEvent::DocChanged {
                doc_id: room.doc_id,
                heads,
            });
        }
        if flags.presence || flags.doc_changed {
            inner.sink.emit(LiveEvent::Presence {
                doc_id: room.doc_id,
                peers: resolve_presence(&inner, &room),
            });
        }
        if flags.status {
            emit_status_if_changed(&inner, &room);
        }
    }
}

fn send_local_presence(room: &Arc<Room>) {
    let mut last = lock(&room.last_presence_sent);
    if last.is_some_and(|at| at.elapsed() < PRESENCE_GAP) {
        // Too soon: try again on the next pump.
        drop(last);
        room.flag(|f| f.send_presence = true);
        return;
    }
    *last = Some(Instant::now());
    drop(last);
    if let Some(presence) = lock(&room.local_presence).clone() {
        for link in lock(&room.links).values() {
            link.send(&Frame::Presence(presence.clone()));
        }
    }
}

async fn tick_loop<S: LocalStore + 'static>(inner: Arc<Inner<S>>, room: Arc<Room>) {
    let mut tick: u64 = 0;
    let mut interval = tokio::time::interval(TICK);
    let mut closing = room.closing.subscribe();
    loop {
        tokio::select! {
            _ = interval.tick() => {}
            _ = stop_requested(&mut closing) => return,
        }
        if room.closed.load(Ordering::SeqCst) {
            return;
        }
        tick += 1;
        persist_room(&inner, &room);
        if tick.is_multiple_of(2) {
            emit_status_if_changed(&inner, &room);
        }
        if tick.is_multiple_of(5) {
            redial(&inner, &room, tick.is_multiple_of(10));
            // Safety net: whatever an exchange missed heals within one round.
            announce_heads(&inner, &room);
        }
    }
}

fn persist_room<S: LocalStore>(inner: &Inner<S>, room: &Room) {
    let states: Vec<(String, Vec<u8>)> = lock(&room.links)
        .values()
        .map(|l| (format!("live:{}", l.peer), lock(&l.state).encode()))
        .collect();
    let _ = lock(&inner.service).persist_live(room.doc_id, &states);
}

fn emit_status_if_changed<S: LocalStore>(inner: &Inner<S>, room: &Room) {
    let status = room_status(inner, room);
    let mut last = lock(&room.last_status);
    if last.as_ref() != Some(&status) {
        *last = Some(status.clone());
        drop(last);
        inner.sink.emit(LiveEvent::Status(status));
    }
}

fn path_of(conn: &Connection) -> (PathKind, Option<u32>) {
    let paths = conn.paths();
    let selected = paths.iter().find(|p| p.is_selected());
    match selected {
        Some(path) => {
            let rtt = Some(path.rtt().as_millis().min(u128::from(u32::MAX)) as u32);
            let kind = match path.remote_addr() {
                TransportAddr::Ip(addr) if is_private(addr.ip()) => PathKind::Lan,
                TransportAddr::Ip(_) => PathKind::Direct,
                _ => PathKind::Relay,
            };
            (kind, rtt)
        }
        None => (PathKind::Connecting, None),
    }
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn room_status<S: LocalStore>(inner: &Inner<S>, room: &Room) -> RoomStatus {
    let links = lock(&room.links);
    let members = lock(&room.known)
        .values()
        .map(|k| {
            let (path, rtt_ms) = links
                .get(&k.card.addr.id)
                .map(|l| path_of(&l.conn))
                .unwrap_or((PathKind::Connecting, None));
            MemberStatus {
                peer_id: k.card.addr.id.to_string(),
                name: k.card.name.clone(),
                actor_hex: k.card.actor_hex.clone(),
                path,
                rtt_ms,
            }
        })
        .collect();
    drop(links);
    let since = lock(&room.shared_heads).clone();
    let queued_changes = if since.is_empty() {
        0
    } else {
        lock(&inner.service).live_local_changes_since(room.doc_id, &since)
    };
    RoomStatus {
        doc_id: room.doc_id,
        title: lock(&room.title).clone(),
        members,
        queued_changes,
        joining: room.joining.load(Ordering::SeqCst),
    }
}

fn resolve_presence<S: LocalStore>(inner: &Inner<S>, room: &Room) -> Vec<PeerPresence> {
    let entries: Vec<(EndpointId, WirePresence, i64)> = lock(&room.presence)
        .iter()
        .map(|(id, (p, at))| (*id, p.clone(), *at))
        .collect();
    let cards: HashMap<EndpointId, PeerCard> = lock(&room.links)
        .values()
        .map(|l| (l.peer, l.card.clone()))
        .collect();
    let svc = lock(&inner.service);
    let mut out: Vec<PeerPresence> = entries
        .into_iter()
        .filter_map(|(id, p, at)| {
            let card = cards.get(&id)?;
            let resolve = |caret: &Option<CaretRef>| -> Option<u32> {
                match (caret.as_ref()?, p.node_id) {
                    (CaretRef::Title { offset }, _) => Some(*offset),
                    (CaretRef::Body { cursor }, Some(node)) => svc
                        .resolve_body_cursor(room.doc_id, node, cursor)
                        .map(|o| o.min(u32::MAX as usize) as u32),
                    _ => None,
                }
            };
            Some(PeerPresence {
                peer_id: id.to_string(),
                name: card.name.clone(),
                actor_hex: card.actor_hex.clone(),
                node_id: p.node_id,
                field: p.field,
                anchor: resolve(&p.anchor),
                head: resolve(&p.head),
                typing: p.typing,
                active_at_ms: at,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.peer_id.cmp(&b.peer_id)));
    out
}
