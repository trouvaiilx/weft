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
//! - The desktop commits typing on a short timer (`commit_live`), which appends it to a small
//!   change log; the room writes the whole document at most once a second (`persist_live`).
//! - An edit is flushed to disk before it leaves (`write_out`), so a crash cannot take back what
//!   a peer already has. Only the link's writer waits for that, never typing.
//! - A change goes straight from its author to every peer (full mesh). Peers never forward it
//!   eagerly, which would multiply traffic by the room size; instead each peer announces its
//!   heads a moment after it changes, and a peer missing something pulls it. This also heals
//!   rooms where two members cannot reach each other directly.
//! - Events to the UI are coalesced per room (`PUMP_DELAY`), and presence is sent at most
//!   every `PRESENCE_GAP` with only the latest position.
//! - The service mutex is held only for single synchronous Automerge steps, never across I/O.
//!
//! Leaving is said, not guessed (`ADR-0011` §7). A peer that stops live or closes Weft sends a
//! goodbye and disappears from everyone's list at once; only one whose link broke without it is
//! shown as reconnecting. A stopped room is remembered with its secret and members, so going
//! live again uses the same code and finds the same people. When whoever gave this installation
//! its code has replaced it, and nobody is left on it, the room closes and says so.

mod invite;
mod wire;

use std::collections::{BTreeMap, HashMap, HashSet};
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
use wire::{
    read_frame, read_hello, write_bytes, Bye, CaretRef, Frame, Hello, PeerCard, Welcome,
    WirePresence,
};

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
/// announcement every 5th; people who left are tried again every 30th (and on the 5th
/// and 15th).
const TICK: Duration = Duration::from_secs(1);
/// How long someone whose link broke without a goodbye is shown as reconnecting. After that
/// they are treated as gone, and appear again if they come back.
const RECONNECT_SHOWN: Duration = Duration::from_secs(120);
/// How long a room whose code was replaced waits for someone still using it before it closes.
const DEAD_CODE_GRACE: Duration = Duration::from_secs(2);
const DIAL_TIMEOUT: Duration = Duration::from_secs(12);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
/// How long joining waits for the inviter alone before also asking others met with that code.
const ASK_OTHERS_AFTER: Duration = Duration::from_secs(1);
const EKM_LABEL: &[u8] = b"weft-live/1 room proof";

/// Why a peer turned a link down: the document is not live there right now.
pub const REJECT_NOT_LIVE: &str = "this document is not live here";
/// Why a peer turned a link down: the document is live there with another code.
pub const REJECT_BAD_INVITE: &str = "the invite is not valid";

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
    /// Who gave this installation the code, when it joined someone else's live document.
    pub invited_by: Option<String>,
    /// People met here before who are not live now; they reconnect by themselves.
    pub away: usize,
}

/// Something a person did, for notices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActivityKind {
    /// Joined the live document.
    Joined,
    /// Stopped live or closed Weft.
    Left,
    /// The connection broke without a goodbye; Weft keeps trying.
    Lost,
    /// Uses a new invite code now, so is no longer reachable with this one.
    CodeChanged,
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
    /// The code this installation joined with no longer works: `name`, who gave it, uses another
    /// one now and nobody is left on the old one. `Closed` follows.
    CodeExpired {
        doc_id: DocumentId,
        title: String,
        name: String,
    },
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

/// Who gave this installation an invite code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inviter {
    pub peer: EndpointId,
    pub name: String,
}

/// What a room keeps, across restarts too, so it can be resumed: its secret and who was in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRecord {
    pub doc_id: DocumentId,
    pub secret: String,
    pub title: String,
    pub members: Vec<EndpointAddr>,
    /// Live now, or when Weft closed, so to be resumed at the next start. False once the user
    /// stopped it: kept only so that going live again uses the same code and people.
    #[serde(default = "live_by_default")]
    pub live: bool,
    /// Who gave this installation the code; `None` for a session started here.
    #[serde(default)]
    pub invited_by: Option<Inviter>,
    /// The code was replaced by whoever gave it, so going live needs a new one.
    #[serde(default)]
    pub expired: bool,
}

/// Records written before stopped rooms were kept hold live rooms only.
fn live_by_default() -> bool {
    true
}

/// How a document went live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveStart {
    /// A new session with a new code.
    New,
    /// The session this installation started earlier, with the same code.
    Resumed,
    /// Someone else's session, with the code they gave.
    Rejoined,
    /// Not live: the code they gave no longer works.
    Expired,
}

/// What [`LiveNode::go_live`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoneLive {
    pub start: LiveStart,
    /// The invite code; `None` when `start` is [`LiveStart::Expired`].
    pub invite: Option<String>,
    /// Who gave this installation the code, if it was given one.
    pub invited_by: Option<String>,
    /// People met in this session before, who are being reconnected.
    pub people: usize,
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
    /// The service's store, to flush without its lock.
    store: Arc<S>,
    sink: Arc<dyn LiveEventSink>,
    rooms: Mutex<HashMap<DocumentId, Arc<Room>>>,
    conns: Mutex<HashMap<EndpointId, Connection>>,
    me: Mutex<Me>,
    /// Rooms that are not live: stopped here, or saved by an earlier run.
    remembered: Mutex<HashMap<DocumentId, RoomRecord>>,
}

impl<S: LocalStore> Inner<S> {
    fn svc(&self) -> std::sync::MutexGuard<'_, WeftService<S>> {
        WeftService::lock_shared(&self.service)
    }
}

/// Someone who is or was in a room.
struct Known {
    card: PeerCard,
    /// Linked now or recently; a member that is not is dialled by either side.
    seen_linked: bool,
    /// Said goodbye, or was not live when last tried: not shown, and tried now and then.
    away: bool,
    /// Uses another code for this document now: not shown, and not tried again.
    other_code: bool,
    unlinked_since: Instant,
}

impl Known {
    fn new(card: PeerCard, away: bool) -> Self {
        Self {
            card,
            seen_linked: false,
            away,
            other_code: false,
            unlinked_since: Instant::now(),
        }
    }

    /// Someone from an earlier run: only their address is known until they answer.
    fn remembered(addr: EndpointAddr) -> Self {
        let card = PeerCard {
            name: String::new(),
            actor_hex: String::new(),
            addr,
        };
        Self::new(card, true)
    }

    /// Whether someone who has no link now belongs in the list, as reconnecting.
    fn is_expected(&self, now: Instant) -> bool {
        !self.away && !self.other_code && now.duration_since(self.unlinked_since) < RECONNECT_SHOWN
    }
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
    /// Peers being dialled now, so slow dials do not pile up.
    dialing: Mutex<HashSet<EndpointId>>,
    invited_by: Mutex<Option<Inviter>>,
    /// When whoever gave us the code was found to have replaced it.
    code_replaced: Mutex<Option<Instant>>,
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

/// A frame on its way to a peer.
struct Outgoing {
    bytes: Vec<u8>,
    /// It may carry edits made here, which must be on disk before they leave.
    edits: bool,
}

struct Link {
    peer: EndpointId,
    initiator: EndpointId,
    card: PeerCard,
    conn: Connection,
    tx: mpsc::UnboundedSender<Outgoing>,
    state: Mutex<automerge::sync::State>,
    closed: AtomicBool,
    stop: watch::Sender<bool>,
}

impl Link {
    fn send(&self, frame: &Frame) {
        if !self.closed.load(Ordering::Relaxed) {
            let _ = self.tx.send(Outgoing {
                bytes: frame.encode(),
                edits: matches!(frame, Frame::Sync(_)),
            });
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

        let (store, (name, actor_hex)) = {
            let svc = WeftService::lock_shared(&service);
            let me = svc
                .get_local_profile()?
                .map(|p| (p.display_name, p.actor_id_hex))
                .unwrap_or_default();
            (svc.store(), me)
        };
        let inner = Arc::new(Inner {
            endpoint,
            service,
            store,
            sink,
            rooms: Mutex::new(HashMap::new()),
            conns: Mutex::new(HashMap::new()),
            me: Mutex::new(Me { name, actor_hex }),
            remembered: Mutex::new(HashMap::new()),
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

    /// Loads rooms saved by an earlier run, for [`Self::go_live`] to resume. Rooms this node
    /// already has are newer and stay.
    pub fn remember(&self, records: Vec<RoomRecord>) {
        let rooms = lock(&self.inner.rooms);
        let mut remembered = lock(&self.inner.remembered);
        for record in records {
            if !rooms.contains_key(&record.doc_id) {
                remembered.entry(record.doc_id).or_insert(record);
            }
        }
    }

    /// Puts a stored document live. One that was live before continues that session: the same
    /// code, and everyone met in it is dialled. `fresh` starts a new session instead, with a new
    /// code. A code its giver has replaced is reported, and nothing goes live.
    pub async fn go_live(
        &self,
        doc_id: DocumentId,
        title: String,
        fresh: bool,
    ) -> Result<GoneLive, WeftError> {
        if let Some(room) = self.room(doc_id) {
            *lock(&room.title) = title;
            return Ok(self.gone_live(&room));
        }
        let record = lock(&self.inner.remembered)
            .get(&doc_id)
            .filter(|_| !fresh)
            .cloned();
        if let Some(record) = record.as_ref().filter(|r| r.expired) {
            return Ok(GoneLive {
                start: LiveStart::Expired,
                invite: None,
                invited_by: record.invited_by.as_ref().map(|i| i.name.clone()),
                people: 0,
            });
        }
        {
            let mut svc = self.inner.svc();
            svc.prepare_live_doc(doc_id)?;
            if svc.live_heads(doc_id).unwrap_or_default().is_empty() {
                svc.abandon_live_doc(doc_id);
                return Err(WeftError::DocumentNotFound(doc_id));
            }
        }
        let resumed = record.and_then(|r| secret_from_hex(&r.secret).map(|secret| (secret, r)));
        let Some((secret, record)) = resumed else {
            let room = self.open_room(doc_id, title, generate_secret_key(), None, false);
            return Ok(GoneLive {
                start: LiveStart::New,
                ..self.gone_live(&room)
            });
        };
        let room = self.open_room(doc_id, title, secret, record.invited_by, false);
        self.add_remembered(&room, record.members);
        redial(&self.inner, &room, Redial::Everyone);
        Ok(self.gone_live(&room))
    }

    fn gone_live(&self, room: &Room) -> GoneLive {
        let invited_by = lock(&room.invited_by).as_ref().map(|i| i.name.clone());
        GoneLive {
            start: if invited_by.is_some() {
                LiveStart::Rejoined
            } else {
                LiveStart::Resumed
            },
            invite: Some(self.invite_for(room)),
            invited_by,
            people: lock(&room.known).len(),
        }
    }

    fn add_remembered(&self, room: &Room, members: Vec<EndpointAddr>) {
        let me = self.inner.endpoint.id();
        let mut known = lock(&room.known);
        for addr in members.into_iter().filter(|addr| addr.id != me) {
            known
                .entry(addr.id)
                .or_insert_with(|| Known::remembered(addr));
        }
    }

    /// Joins a live document from an invite code. A document not stored here yet is fetched;
    /// this returns once the first catch-up has finished (or failed).
    ///
    /// Someone must accept the code before anything changes here, so a code that does not work
    /// leaves nothing behind and does not disturb a session already running on another one.
    pub async fn join(&self, code: &str) -> Result<DocumentId, WeftError> {
        let invite = Invite::decode(code)?;
        let secret = invite
            .secret_bytes()
            .ok_or_else(|| WeftError::InvalidOperation("that is not a Weft invite code".into()))?;
        let doc_id = invite.doc_id;
        if invite.inviter.id == self.inner.endpoint.id() {
            return Err(WeftError::InvalidOperation(
                "this invite was made on this computer".into(),
            ));
        }
        let same_room = |room: &Arc<Room>| *lock(&room.secret) == secret;
        if let Some(room) = self.room(doc_id).filter(same_room) {
            learn_members(&self.inner, &room, vec![inviter_card(&invite)]);
            redial(&self.inner, &room, Redial::Everyone);
            return Ok(doc_id);
        }

        // Others met with this same code can let us in when the inviter is away.
        let others: Vec<EndpointAddr> = lock(&self.inner.remembered)
            .get(&doc_id)
            .filter(|r| r.secret == invite.secret)
            .map(|r| r.members.clone())
            .unwrap_or_default();
        let accepted =
            first_handshake(&self.inner, doc_id, secret, &invite.inviter, &others).await?;

        if let Some(old) = self.room(doc_id) {
            if same_room(&old) {
                accepted.link(&self.inner, &old);
                return Ok(doc_id);
            }
            close_room(&self.inner, &old, Afterwards::Replaced);
        }
        let initial = self.inner.svc().prepare_live_doc(doc_id)?;
        let inviter = Inviter {
            peer: invite.inviter.id,
            name: invite.inviter_name.clone(),
        };
        let room = self.open_room(doc_id, invite.title.clone(), secret, Some(inviter), initial);
        lock(&room.known).insert(
            invite.inviter.id,
            Known::new(
                inviter_card(&invite),
                accepted.welcome.card.addr.id != invite.inviter.id,
            ),
        );
        self.add_remembered(&room, others);

        let joined = room.joined.notified();
        accepted.link(&self.inner, &room);
        redial(&self.inner, &room, Redial::Everyone);
        if initial && room.joining.load(Ordering::SeqCst) {
            let arrived = tokio::time::timeout(JOIN_TIMEOUT, joined).await.is_ok();
            if !arrived && room.joining.load(Ordering::SeqCst) {
                // Nothing half-joined stays behind: no room, and no empty document.
                close_room(&self.inner, &room, Afterwards::Forget);
                self.inner.svc().abandon_live_doc(doc_id);
                return Err(WeftError::TransportInterrupted {
                    endpoint: "live".into(),
                    partial_state_saved: false,
                    detail: "the document did not arrive in time".into(),
                });
            }
        }
        Ok(doc_id)
    }

    /// Takes a document off live: says goodbye to peers, writes what is pending, and remembers
    /// the session so that going live again continues it.
    pub fn stop(&self, doc_id: DocumentId) {
        if let Some(room) = self.room(doc_id) {
            close_room(&self.inner, &room, Afterwards::Remember { live: false });
        }
    }

    /// Takes a document off live if it is, and drops its session (it is being deleted here).
    pub fn forget(&self, doc_id: DocumentId) {
        if let Some(room) = self.room(doc_id) {
            close_room(&self.inner, &room, Afterwards::Forget);
        }
        lock(&self.inner.remembered).remove(&doc_id);
    }

    /// Takes every document off live, writing what is pending; links flush their goodbyes in
    /// the background. For app exit: the sessions stay marked live, to be resumed.
    pub fn stop_all(&self) {
        let rooms: Vec<Arc<Room>> = lock(&self.inner.rooms).values().cloned().collect();
        for room in rooms {
            close_room(&self.inner, &room, Afterwards::Remember { live: true });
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
            link.send(&Frame::Bye(Bye::CodeChanged));
            link.close();
        }
        lock(&room.known).clear();
        lock(&room.presence).clear();
        // The code is ours now, whoever gave us the earlier one.
        *lock(&room.invited_by) = None;
        *lock(&room.code_replaced) = None;
        room.flag(|f| {
            f.status = true;
            f.presence = true;
        });
        Some(self.invite_for(&room))
    }

    /// Every session worth keeping: the live ones, to resume them after a restart, and the
    /// stopped ones, to continue them when the user goes live again.
    pub fn records(&self) -> Vec<RoomRecord> {
        let rooms = lock(&self.inner.rooms);
        let mut records: Vec<RoomRecord> = rooms.values().map(|r| r.record(true)).collect();
        records.extend(
            lock(&self.inner.remembered)
                .values()
                .filter(|r| !rooms.contains_key(&r.doc_id))
                .cloned(),
        );
        records.sort_by_key(|r| r.doc_id);
        records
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

    /// Tells the room that local edits are ready: commits them (to the change log, not by
    /// rewriting the document) and sends them to every linked peer.
    pub fn local_change(&self, doc_id: DocumentId) {
        let Some(room) = self.room(doc_id) else {
            return;
        };
        let _ = self.inner.svc().commit_live(doc_id);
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
                (Some(PresenceField::Body), Some(node)) => self
                    .inner
                    .svc()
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
        invited_by: Option<Inviter>,
        joining: bool,
    ) -> Arc<Room> {
        let room = Arc::new(Room {
            doc_id,
            title: Mutex::new(title),
            secret: Mutex::new(secret),
            links: Mutex::new(HashMap::new()),
            known: Mutex::new(BTreeMap::new()),
            dialing: Mutex::new(HashSet::new()),
            invited_by: Mutex::new(invited_by),
            code_replaced: Mutex::new(None),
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
        lock(&self.inner.remembered).remove(&doc_id);
        tokio::spawn(pump_loop(Arc::clone(&self.inner), Arc::clone(&room)));
        tokio::spawn(tick_loop(Arc::clone(&self.inner), Arc::clone(&room)));
        room.flag(|f| f.status = true);
        room
    }
}

/// What becomes of a room's session once it closes.
enum Afterwards {
    /// Kept, to continue it; `live` resumes it at the next start.
    Remember {
        live: bool,
    },
    /// Kept as a code that no longer works.
    Expired,
    /// Dropped for a session on another code, which those still here are told.
    Replaced,
    Forget,
}

/// Closes a room. Its tasks end by themselves: writers flush their goodbye and finish their
/// stream, readers stop, and the pump and timer see `closed`.
fn close_room<S: LocalStore>(inner: &Inner<S>, room: &Arc<Room>, afterwards: Afterwards) {
    let doc_id = room.doc_id;
    let goodbye = match afterwards {
        Afterwards::Replaced => Bye::CodeChanged,
        _ => Bye::Stopped,
    };
    {
        let mut rooms = lock(&inner.rooms);
        if !rooms.get(&doc_id).is_some_and(|r| Arc::ptr_eq(r, room)) {
            return;
        }
        rooms.remove(&doc_id);
        let record = match afterwards {
            Afterwards::Remember { live } => Some(room.record(live)),
            Afterwards::Expired => Some(RoomRecord {
                expired: true,
                ..room.record(false)
            }),
            Afterwards::Replaced | Afterwards::Forget => None,
        };
        if let Some(record) = record {
            lock(&inner.remembered).insert(doc_id, record);
        }
    }
    room.closed.store(true, Ordering::SeqCst);
    room.closing.send_replace(true);
    persist_room(inner, room);
    let links: Vec<Arc<Link>> = lock(&room.links).drain().map(|(_, l)| l).collect();
    for link in &links {
        link.send(&Frame::Bye(goodbye));
        link.close();
    }
    room.notify.notify_one();
    inner.sink.emit(LiveEvent::Closed { doc_id });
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
    fn record(&self, live: bool) -> RoomRecord {
        let invited_by = lock(&self.invited_by).clone();
        // Whoever gave us the code stays, even on another code now: asking them again is how
        // going live finds out that this one is spent.
        let inviter = invited_by.as_ref().map(|i| i.peer);
        let members = lock(&self.known)
            .iter()
            .filter(|(id, k)| !k.other_code || Some(**id) == inviter)
            .map(|(_, k)| k.card.addr.clone())
            .collect();
        RoomRecord {
            doc_id: self.doc_id,
            secret: secret_to_hex(&lock(&self.secret)),
            title: lock(&self.title).clone(),
            members,
            live,
            invited_by,
            expired: false,
        }
    }

    /// The cards of those who are here or expected back, except `but`.
    fn present_cards(&self, but: EndpointId) -> Vec<PeerCard> {
        let now = Instant::now();
        let links = lock(&self.links);
        lock(&self.known)
            .iter()
            .filter(|(&id, k)| id != but && (links.contains_key(&id) || k.is_expected(now)))
            .map(|(_, k)| k.card.clone())
            .collect()
    }

    /// `peer` is not live here any more: off the list until they are back.
    fn set_away(&self, peer: EndpointId) {
        if let Some(known) = lock(&self.known).get_mut(&peer) {
            known.away = true;
        }
        self.flag(|f| f.status = true);
    }

    /// Whether the code was replaced by whoever gave it and no one is left on it.
    fn is_code_dead(&self) -> bool {
        let now = Instant::now();
        lock(&self.code_replaced).is_some_and(|at| now.duration_since(at) >= DEAD_CODE_GRACE)
            && lock(&self.links).is_empty()
            && lock(&self.dialing).is_empty()
            && !lock(&self.known).values().any(|k| k.is_expected(now))
    }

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

/// Why a link could not be opened.
enum DialFailure {
    /// The peer answered: the document is not live there.
    NotLive,
    /// The peer answered: it is live there, with another code.
    BadInvite,
    Other(WeftError),
}

impl From<WeftError> for DialFailure {
    fn from(err: WeftError) -> Self {
        Self::Other(err)
    }
}

impl From<DialFailure> for WeftError {
    fn from(failure: DialFailure) -> Self {
        match failure {
            DialFailure::NotLive => WeftError::ProtocolError(REJECT_NOT_LIVE.into()),
            DialFailure::BadInvite => WeftError::ProtocolError(REJECT_BAD_INVITE.into()),
            DialFailure::Other(err) => err,
        }
    }
}

/// A stream both sides have proved the room secret on, not yet a link.
struct Accepted {
    conn: Connection,
    send: SendStream,
    recv: RecvStream,
    welcome: Welcome,
}

impl Accepted {
    fn link<S: LocalStore + 'static>(self, inner: &Arc<Inner<S>>, room: &Arc<Room>) {
        let me = inner.endpoint.id();
        learn_members(inner, room, self.welcome.members);
        establish(
            inner,
            room,
            self.conn,
            self.send,
            self.recv,
            self.welcome.card,
            me,
        );
    }
}

/// Asks `addr` to open a link for a document, proving `secret` and checking the peer has it.
async fn handshake<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    doc_id: DocumentId,
    secret: &[u8; 32],
    addr: EndpointAddr,
) -> Result<Accepted, DialFailure> {
    let conn = connection_to(inner, addr).await?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(wire::interrupted)?;
    let hello = Hello {
        v: WIRE_VERSION,
        doc_id,
        proof: proof(&conn, secret, doc_id, b'o')
            .map(|h| h.to_hex().to_string())
            .unwrap_or_default(),
        card: my_card(inner),
    };
    write_bytes(&mut send, &Frame::Hello(hello).encode()).await?;
    let Ok(reply) = tokio::time::timeout(HANDSHAKE_TIMEOUT, read_frame(&mut recv)).await else {
        // Likely a connection to a Weft that has since restarted: the next dial makes a new one.
        let mut conns = lock(&inner.conns);
        if conns
            .get(&conn.remote_id())
            .is_some_and(|c| c.stable_id() == conn.stable_id())
        {
            conns.remove(&conn.remote_id());
        }
        return Err(wire::interrupted("no answer to the live hello").into());
    };
    match reply? {
        Some(Frame::Welcome(welcome)) => {
            if !proof_matches(proof(&conn, secret, doc_id, b'a'), &welcome.proof) {
                return Err(WeftError::ProtocolError(
                    "the peer could not prove it holds this invite".into(),
                )
                .into());
            }
            Ok(Accepted {
                conn,
                send,
                recv,
                welcome,
            })
        }
        Some(Frame::Reject(reason)) => Err(match reason.as_str() {
            REJECT_NOT_LIVE => DialFailure::NotLive,
            REJECT_BAD_INVITE => DialFailure::BadInvite,
            _ => WeftError::ProtocolError(reason).into(),
        }),
        _ => Err(WeftError::ProtocolError("unexpected answer to the live hello".into()).into()),
    }
}

/// The first of the inviter and `others` to accept `secret`; the others are asked only when the
/// inviter has not answered at once. When no one accepts, the inviter's answer is the one to
/// report.
async fn first_handshake<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    doc_id: DocumentId,
    secret: [u8; 32],
    inviter: &EndpointAddr,
    others: &[EndpointAddr],
) -> Result<Accepted, WeftError> {
    let mut asked = tokio::task::JoinSet::new();
    let candidates = others.iter().filter(|a| a.id != inviter.id);
    for addr in std::iter::once(inviter).chain(candidates).cloned() {
        let inner = Arc::clone(inner);
        let is_inviter = addr.id == inviter.id;
        asked.spawn(async move {
            if !is_inviter {
                tokio::time::sleep(ASK_OTHERS_AFTER).await;
            }
            (is_inviter, handshake(&inner, doc_id, &secret, addr).await)
        });
    }
    let mut answer = None;
    while let Some(result) = asked.join_next().await {
        match result {
            Ok((_, Ok(accepted))) => return Ok(accepted),
            Ok((true, Err(failure))) => answer = Some(failure),
            _ => {}
        }
    }
    Err(answer.map_or_else(|| wire::interrupted("no one answered"), WeftError::from))
}

/// Dials `addr` for `room` in the background, unless that is already happening.
fn spawn_dial<S: LocalStore + 'static>(
    inner: &Arc<Inner<S>>,
    room: &Arc<Room>,
    addr: EndpointAddr,
) {
    let peer = addr.id;
    if !lock(&room.dialing).insert(peer) {
        return;
    }
    let inner = Arc::clone(inner);
    let room = Arc::clone(room);
    tokio::spawn(async move {
        let secret = *lock(&room.secret);
        let answer = handshake(&inner, room.doc_id, &secret, addr).await;
        let current = *lock(&room.secret) == secret;
        match answer {
            // Also when the room has closed meanwhile: the peer counts us in from its side, so
            // it needs the goodbye that linking to a closed room sends.
            Ok(accepted) if current => accepted.link(&inner, &room),
            Ok(mut accepted) => {
                let bye = Frame::Bye(Bye::CodeChanged).encode();
                let _ = write_bytes(&mut accepted.send, &bye).await;
                let _ = accepted.send.finish();
            }
            Err(DialFailure::NotLive) if current => room.set_away(peer),
            Err(DialFailure::BadInvite) if current => code_changed_by(&inner, &room, peer),
            _ => {}
        }
        lock(&room.dialing).remove(&peer);
    });
}

/// `peer` uses another code for this document now. If they gave us ours, it no longer works,
/// and the room closes once no one is left on it (`Room::is_code_dead`).
fn code_changed_by<S: LocalStore>(inner: &Inner<S>, room: &Room, peer: EndpointId) {
    let card = {
        let mut known = lock(&room.known);
        let Some(known) = known.get_mut(&peer).filter(|k| !k.other_code) else {
            return;
        };
        known.other_code = true;
        known.card.clone()
    };
    let inviter = lock(&room.invited_by).clone().filter(|i| i.peer == peer);
    if inviter.is_some() {
        *lock(&room.code_replaced) = Some(Instant::now());
    }
    // Someone from an earlier run has not told us their name yet.
    let name = inviter.map(|i| i.name).unwrap_or_default();
    let card = PeerCard {
        name: if card.name.is_empty() {
            name
        } else {
            card.name
        },
        ..card
    };
    if !card.name.is_empty() {
        emit_activity(inner, room, &card, ActivityKind::CodeChanged);
    }
    room.flag(|f| f.status = true);
}

fn inviter_card(invite: &Invite) -> PeerCard {
    PeerCard {
        name: invite.inviter_name.clone(),
        actor_hex: String::new(),
        addr: invite.inviter.clone(),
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
        tokio::time::timeout(HANDSHAKE_TIMEOUT, read_hello(&mut recv)).await
    else {
        return;
    };
    let reject = |reason: &str| Frame::Reject(reason.to_string()).encode();
    let room = lock(&inner.rooms).get(&hello.doc_id).cloned();
    let Some(room) = room else {
        let _ = write_bytes(&mut send, &reject(REJECT_NOT_LIVE)).await;
        let _ = send.finish();
        return;
    };
    let secret = *lock(&room.secret);
    let refusal = if hello.v != WIRE_VERSION || hello.card.addr.id != conn.remote_id() {
        Some("this live hello is not understood here")
    } else if !proof_matches(proof(&conn, &secret, room.doc_id, b'o'), &hello.proof) {
        Some(REJECT_BAD_INVITE)
    } else {
        None
    };
    if let Some(reason) = refusal {
        let _ = write_bytes(&mut send, &reject(reason)).await;
        let _ = send.finish();
        return;
    }
    let welcome = Welcome {
        proof: proof(&conn, &secret, room.doc_id, b'a')
            .map(|h| h.to_hex().to_string())
            .unwrap_or_default(),
        card: my_card(&inner),
        members: room.present_cards(conn.remote_id()),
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
    let state = inner
        .svc()
        .live_sync_state(room.doc_id, &peer_key)
        .unwrap_or_else(|_| automerge::sync::State::new());
    let (tx, mut rx) = mpsc::unbounded_channel::<Outgoing>();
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
            Some(existing)
                if existing.initiator < initiator && !existing.closed.load(Ordering::SeqCst) =>
            {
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
        let entry = known
            .entry(peer)
            .or_insert_with(|| Known::new(card.clone(), false));
        entry.card = card.clone();
        entry.away = false;
        entry.other_code = false;
        !std::mem::replace(&mut entry.seen_linked, true)
    };
    // Whoever gave us the code is here with it, so it works.
    if lock(&room.invited_by)
        .as_ref()
        .is_some_and(|i| i.peer == peer)
    {
        *lock(&room.code_replaced) = None;
    }
    // A session starts its presence count again, so what an earlier one sent must not win.
    lock(&room.presence).remove(&peer);

    // Writer: frames go out in order; a failed write ends the link. On close it flushes
    // what is queued (a goodbye, say) and finishes the stream, which ends the peer's reader.
    let mut stopped = link.stop.subscribe();
    let (store, doc_id) = (Arc::clone(&inner.store), room.doc_id);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                next = rx.recv() => match next {
                    Some(frame) => {
                        if write_out(&store, doc_id, &mut send, frame).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
                _ = stop_requested(&mut stopped) => {
                    while let Ok(frame) = rx.try_recv() {
                        if write_out(&store, doc_id, &mut send, frame).await.is_err() {
                            break;
                        }
                    }
                    break;
                }
            }
        }
        let _ = send.finish();
    });
    // Stopped while this was being set up: say goodbye here, as `close_room` has already run.
    if room.closed.load(Ordering::SeqCst) {
        lock(&room.links).remove(&peer);
        link.send(&Frame::Bye(Bye::Stopped));
        link.close();
        return;
    }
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
    let others = room.present_cards(peer);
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

/// Writes a frame to a peer. One that may carry edits first waits until the document's change log
/// is on the disk itself, so that not even a power loss can take back what a peer has
/// (`ADR-0011` §9). The wait is here so that typing and the service lock never wait for a disk.
async fn write_out<S: LocalStore + 'static>(
    store: &Arc<S>,
    doc_id: DocumentId,
    send: &mut SendStream,
    frame: Outgoing,
) -> Result<(), WeftError> {
    if frame.edits {
        let store = Arc::clone(store);
        tokio::task::spawn_blocking(move || store.flush_doc_changes(&doc_id))
            .await
            .map_err(wire::interrupted)??;
    }
    write_bytes(send, &frame.bytes).await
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
        Frame::Bye(reason) => {
            // Not if a newer link has replaced this one: then they left and are back already.
            let current = lock(&room.links)
                .get(&link.peer)
                .is_some_and(|l| Arc::ptr_eq(l, link));
            if current {
                room.set_away(link.peer);
                if reason == Bye::CodeChanged {
                    code_changed_by(inner, room, link.peer);
                }
            }
            false
        }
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
        let mut svc = inner.svc();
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
        let heads = inner.svc().live_heads(doc_id).unwrap_or_default();
        *lock(&room.shared_heads) = heads.iter().filter_map(|h| h.parse().ok()).collect();
        if room.joining.load(Ordering::SeqCst) {
            let done = inner.svc().complete_live_join(doc_id).unwrap_or(false);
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
        let mut svc = inner.svc();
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
        inner
            .svc()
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
    let heads = inner.svc().live_heads(room.doc_id).unwrap_or_default();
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
    let mut back = Vec::new();
    let now = Instant::now();
    {
        let links = lock(&room.links);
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
                    if !links.contains_key(&card.addr.id)
                        && !existing.is_expected(now)
                        && !existing.other_code
                    {
                        // Someone else has them back; see for ourselves before listing them.
                        back.push(existing.card.addr.clone());
                    }
                }
                None => {
                    fresh.push(card.addr.clone());
                    known.insert(card.addr.id, Known::new(card, false));
                }
            }
        }
    }
    // Lower ids dial at once; higher ids wait for the redial tick in case the other side
    // dials first, which avoids most duplicate links.
    fresh.retain(|addr| me < addr.id);
    for addr in fresh.into_iter().chain(back) {
        spawn_dial(inner, room, addr);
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
    let _ = inner
        .svc()
        .persist_live(room.doc_id, &[(format!("live:{}", link.peer), state)]);
    lock(&room.presence).remove(&link.peer);
    let activity = match lock(&room.known).get_mut(&link.peer) {
        Some(known) => {
            known.seen_linked = false;
            known.unlinked_since = Instant::now();
            match (known.other_code, known.away) {
                // Said when they changed it.
                (true, _) => None,
                (_, true) => Some(ActivityKind::Left),
                _ => Some(ActivityKind::Lost),
            }
        }
        None => Some(ActivityKind::Left),
    };
    if let Some(activity) = activity.filter(|_| !room.closed.load(Ordering::SeqCst)) {
        emit_activity(inner, room, &link.card, activity);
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

/// Which members without a link to dial.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Redial {
    /// Those expected back that this side should dial first, or that stayed unlinked a round.
    Expected,
    /// Everyone expected back.
    AllExpected,
    /// And everyone who left, in case they are live again but cannot reach us.
    Everyone,
}

fn redial<S: LocalStore + 'static>(inner: &Arc<Inner<S>>, room: &Arc<Room>, who: Redial) {
    let me = inner.endpoint.id();
    let now = Instant::now();
    let missing: Vec<EndpointAddr> = {
        let links = lock(&room.links);
        lock(&room.known)
            .iter()
            .filter(|(&id, k)| !links.contains_key(&id) && !k.other_code)
            .filter(|(id, k)| match who {
                Redial::Everyone => true,
                Redial::AllExpected => k.is_expected(now),
                Redial::Expected => k.is_expected(now) && (me < **id || !k.seen_linked),
            })
            .map(|(_, k)| k.card.addr.clone())
            .collect()
    };
    for addr in missing {
        spawn_dial(inner, room, addr);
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
            let heads = inner.svc().live_heads(room.doc_id).unwrap_or_default();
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
        if room.is_code_dead() {
            let inviter = lock(&room.invited_by).clone();
            inner.sink.emit(LiveEvent::CodeExpired {
                doc_id: room.doc_id,
                title: lock(&room.title).clone(),
                name: inviter.map(|i| i.name).unwrap_or_default(),
            });
            close_room(&inner, &room, Afterwards::Expired);
            return;
        }
        if tick.is_multiple_of(2) {
            emit_status_if_changed(&inner, &room);
        }
        if tick.is_multiple_of(5) {
            // Sooner at first: a resumed session may have dialled before the network was ready.
            let who = if tick.is_multiple_of(30) || tick == 5 || tick == 15 {
                Redial::Everyone
            } else if tick.is_multiple_of(10) {
                Redial::AllExpected
            } else {
                Redial::Expected
            };
            redial(&inner, &room, who);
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
    let _ = inner.svc().persist_live(room.doc_id, &states);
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
    let now = Instant::now();
    let mut members = Vec::new();
    let mut away = 0;
    {
        let links = lock(&room.links);
        for (id, k) in lock(&room.known).iter() {
            let (path, rtt_ms) = match links.get(id) {
                Some(link) => path_of(&link.conn),
                None if k.is_expected(now) => (PathKind::Connecting, None),
                None => {
                    away += usize::from(!k.other_code);
                    continue;
                }
            };
            members.push(MemberStatus {
                peer_id: id.to_string(),
                name: k.card.name.clone(),
                actor_hex: k.card.actor_hex.clone(),
                path,
                rtt_ms,
            });
        }
    }
    let since = lock(&room.shared_heads).clone();
    let queued_changes = if since.is_empty() {
        0
    } else {
        inner.svc().live_local_changes_since(room.doc_id, &since)
    };
    RoomStatus {
        doc_id: room.doc_id,
        title: lock(&room.title).clone(),
        members,
        queued_changes,
        joining: room.joining.load(Ordering::SeqCst),
        invited_by: lock(&room.invited_by).as_ref().map(|i| i.name.clone()),
        away,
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
    let svc = inner.svc();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn known(away: bool) -> Known {
        let addr = EndpointAddr::new(SecretKey::generate().public());
        Known {
            away,
            ..Known::remembered(addr)
        }
    }

    /// Someone whose link broke is "reconnecting" for a while, not for ever; someone who left is
    /// not shown at all.
    #[test]
    fn a_broken_link_is_shown_as_reconnecting_for_a_while_only() {
        let lost = known(false);
        assert!(lost.is_expected(lost.unlinked_since));
        assert!(lost.is_expected(lost.unlinked_since + RECONNECT_SHOWN - TICK));
        assert!(!lost.is_expected(lost.unlinked_since + RECONNECT_SHOWN));
        let left = known(true);
        assert!(!left.is_expected(left.unlinked_since));
        let elsewhere = Known {
            other_code: true,
            ..known(false)
        };
        assert!(!elsewhere.is_expected(elsewhere.unlinked_since));
    }

    #[test]
    fn records_from_before_stopped_rooms_were_kept_still_resume() {
        let record = RoomRecord {
            doc_id: DocumentId::new(),
            secret: "ab".repeat(32),
            title: "Plan".into(),
            members: Vec::new(),
            live: true,
            invited_by: None,
            expired: false,
        };
        let mut json = serde_json::to_value(&record).expect("json");
        let fields = json.as_object_mut().expect("object");
        for added in ["live", "invited_by", "expired"] {
            fields.remove(added);
        }
        let read: RoomRecord = serde_json::from_value(json).expect("parse");
        assert_eq!(read, record);
    }
}
