import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import {
  CloudOff,
  Eye,
  EyeOff,
  GitCommitHorizontal,
  KeyRound,
  Link2,
  LogIn,
  LogOut,
  Radio,
  Square,
  UserPlus,
  WifiOff,
  X,
} from "lucide-react";
import { usePaneId } from "../panes/paneDom";
import type { DocumentId, MemberStatus, PeerPresence } from "../types/ipc";
import { firstName, initials, isIdle, pathLabel, peerStyle } from "./identity";
import {
  dismissNotice,
  followedIn,
  peersOf,
  roomOf,
  samePresence,
  setFollowing,
  useLive,
  type LiveNotice,
  type OutlinePresence,
} from "./liveStore";
import { useIdleNow } from "./useIdleNow";

// ---- Avatars ---------------------------------------------------------------------------------

export function Avatar({
  name,
  actorHex,
  idle = false,
  typing = false,
  size = "md",
}: {
  name: string;
  actorHex: string;
  idle?: boolean;
  typing?: boolean;
  size?: "sm" | "md";
}) {
  return (
    <span
      className={`live-avatar live-avatar--${size}`}
      style={peerStyle(actorHex)}
      data-idle={idle ? "true" : undefined}
      data-typing={typing ? "true" : undefined}
      aria-hidden="true"
    >
      {initials(name)}
    </span>
  );
}

/** At most this many avatars before "+N". */
const STACK_MAX = 4;

function AvatarStack({ members, presence }: { members: MemberStatus[]; presence: PeerPresence[] }) {
  const now = useIdleNow(presence.map((p) => p.active_at_ms));
  const shown = members.slice(0, STACK_MAX);
  const extra = members.length - shown.length;
  return (
    <span className="live-avatar-stack">
      {shown.map((member) => {
        const here = presence.find((p) => p.peer_id === member.peer_id);
        return (
          <Avatar
            key={member.peer_id}
            name={member.name}
            actorHex={member.actor_hex}
            size="sm"
            idle={!here || isIdle(here.active_at_ms, now) || member.path === "connecting"}
            typing={here?.typing ?? false}
          />
        );
      })}
      {extra > 0 && <span className="live-avatar live-avatar--sm live-avatar--more">+{extra}</span>}
    </span>
  );
}

// ---- Pane header -----------------------------------------------------------------------------

interface LiveTitleControlProps {
  docId: DocumentId | null;
  /** False before a profile exists, or with no document open. */
  canGoLive: boolean;
  onGoLive: (docId: DocumentId) => void;
  onShowInvite: (docId: DocumentId) => void;
  onStopLive: (docId: DocumentId) => void;
}

/**
 * "Go live" for a document that is not live; for one that is, who is here
 * (avatars and a count) and a panel with each person's connection (`FR-040`,
 * `FR-042`).
 */
export function LiveTitleControl({
  docId,
  canGoLive,
  onGoLive,
  onShowInvite,
  onStopLive,
}: LiveTitleControlProps) {
  const room = useLive(
    useCallback((s) => roomOf(s, docId), [docId])
  );
  const presence = useLive(
    useCallback((s) => peersOf(s, docId), [docId]),
    samePresence
  );
  const [open, setOpen] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const panelId = useId();

  useEffect(() => {
    if (!room) setOpen(false);
  }, [room]);

  if (!docId) return null;

  if (!room) {
    return (
      <button
        type="button"
        className="header-btn live-go-btn"
        aria-label="Go live"
        disabled={!canGoLive}
        data-tooltip="Edit this document together in real time"
        onClick={() => onGoLive(docId)}
      >
        <Radio size={14} aria-hidden="true" />
        <span className="pane-label">Go live</span>
      </button>
    );
  }

  const count = room.members.length;
  const label = room.joining
    ? "Joining live document"
    : count === 0
      ? "Live, no one else here yet"
      : `Live with ${count} ${count === 1 ? "other person" : "other people"}`;

  return (
    <span className="live-title-control">
      <button
        ref={buttonRef}
        type="button"
        className="header-btn live-presence-btn"
        data-focus-anchor="live"
        aria-label={label}
        data-tooltip={label}
        aria-expanded={open}
        aria-haspopup="dialog"
        aria-controls={open ? panelId : undefined}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="live-dot" data-joining={room.joining ? "true" : undefined} aria-hidden="true" />
        {count > 0 ? (
          <AvatarStack members={room.members} presence={presence} />
        ) : (
          <span>Live</span>
        )}
        {count > 0 && (
          <span className="live-count mono-tabular" aria-hidden="true">
            {count + 1}
          </span>
        )}
        {room.queued_changes > 0 && (
          <span className="live-queued-pip" aria-hidden="true" data-tooltip="Edits waiting to send" />
        )}
      </button>
      {open && (
        <CollaboratorsPanel
          id={panelId}
          docId={docId}
          anchorRef={buttonRef}
          onClose={() => setOpen(false)}
          onShowInvite={() => {
            setOpen(false);
            onShowInvite(docId);
          }}
          onStopLive={() => {
            setOpen(false);
            onStopLive(docId);
          }}
        />
      )}
    </span>
  );
}

function rttText(rtt: number | null): string {
  if (rtt === null) return "";
  return rtt < 1 ? "<1 ms" : `${Math.round(rtt)} ms`;
}

function CollaboratorsPanel({
  id,
  docId,
  anchorRef,
  onClose,
  onShowInvite,
  onStopLive,
}: {
  id: string;
  docId: DocumentId;
  anchorRef: RefObject<HTMLButtonElement | null>;
  onClose: () => void;
  onShowInvite: () => void;
  onStopLive: () => void;
}) {
  const room = useLive(useCallback((s) => roomOf(s, docId), [docId]));
  const presence = useLive(useCallback((s) => peersOf(s, docId), [docId]), samePresence);
  const paneId = usePaneId();
  const following = useLive((s) => followedIn(s, docId, paneId)?.peer_id ?? null);
  const now = useIdleNow(presence.map((p) => p.active_at_ms));
  const panelRef = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<{ top: number; right: number } | null>(null);

  useLayoutEffect(() => {
    const anchor = anchorRef.current?.getBoundingClientRect();
    if (!anchor) return;
    setPosition({ top: anchor.bottom + 6, right: Math.max(8, window.innerWidth - anchor.right) });
  }, [anchorRef]);

  useEffect(() => {
    panelRef.current?.focus();
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
        anchorRef.current?.focus();
      }
    }
    function onPointer(event: PointerEvent) {
      const target = event.target as Node;
      if (panelRef.current?.contains(target) || anchorRef.current?.contains(target)) return;
      onClose();
    }
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerdown", onPointer);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerdown", onPointer);
    };
  }, [anchorRef, onClose]);

  if (!room) return null;

  return (
    <div
      ref={panelRef}
      id={id}
      className="live-panel"
      role="dialog"
      aria-label="People in this live document"
      tabIndex={-1}
      style={position ? { top: position.top, right: position.right } : { visibility: "hidden" }}
    >
      <div className="live-panel-head">
        <span className="live-panel-title">
          <span className="live-dot" aria-hidden="true" />
          {room.joining ? "Joining…" : "Live"}
        </span>
        <span className="live-panel-meta">
          {room.members.length + 1} {room.members.length === 0 ? "person" : "people"}
        </span>
      </div>

      {room.members.length === 0 ? (
        <p className="live-panel-empty">
          {room.away > 0
            ? "No one else is live right now. The people you worked with here reconnect by themselves when they go live."
            : "No one else is here yet. Send the invite code to the people you want to work with."}
        </p>
      ) : (
        <ul className="live-member-list">
          {room.members.map((member) => {
            const here = presence.find((p) => p.peer_id === member.peer_id);
            const idle = !here || isIdle(here.active_at_ms, now);
            const isFollowed = following === member.peer_id;
            return (
              <li key={member.peer_id} className="live-member">
                <Avatar
                  name={member.name}
                  actorHex={member.actor_hex}
                  idle={idle || member.path === "connecting"}
                  typing={here?.typing ?? false}
                />
                <span className="live-member-text">
                  <span className="live-member-name" data-truncate="">
                    {member.name}
                  </span>
                  <span className="live-member-detail">
                    <span className="live-path" data-path={member.path}>
                      {pathLabel(member.path)}
                    </span>
                    {member.rtt_ms !== null && member.path !== "connecting" && (
                      <span className="mono-tabular">{rttText(member.rtt_ms)}</span>
                    )}
                    {here?.typing ? (
                      <span>typing</span>
                    ) : idle ? (
                      <span>idle</span>
                    ) : null}
                  </span>
                </span>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm live-follow-btn"
                  aria-pressed={isFollowed}
                  disabled={!here?.node_id && !isFollowed}
                  data-tooltip={
                    isFollowed
                      ? `Stop following ${firstName(member.name)}`
                      : `Go where ${firstName(member.name)} is, and stay with them`
                  }
                  onClick={() =>
                    setFollowing(isFollowed ? null : { docId, peerId: member.peer_id, paneId })
                  }
                >
                  {isFollowed ? <EyeOff size={14} aria-hidden="true" /> : <Eye size={14} aria-hidden="true" />}
                  <span>{isFollowed ? "Following" : "Follow"}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}

      {room.queued_changes > 0 && (
        <p className="live-panel-queued" role="status">
          <CloudOff size={14} aria-hidden="true" />
          <span>
            {room.queued_changes} {room.queued_changes === 1 ? "edit" : "edits"} waiting to send.
            They are saved here and go out when someone reconnects.
          </span>
        </p>
      )}

      <div className="live-panel-actions">
        <button type="button" className="btn btn-sm" onClick={onShowInvite}>
          <UserPlus size={14} aria-hidden="true" />
          <span>Invite…</span>
        </button>
        <button type="button" className="btn btn-ghost btn-sm" onClick={onStopLive}>
          <Square size={12} aria-hidden="true" />
          <span>Stop live</span>
        </button>
      </div>
    </div>
  );
}

// ---- Sidebar ---------------------------------------------------------------------------------

/** A small live mark on a document row, with how many others are there. */
export function LiveDocMark({ docId }: { docId: DocumentId }) {
  const count = useLive(
    useCallback((s) => {
      const room = s.rooms[docId];
      return room ? room.members.length : -1;
    }, [docId])
  );
  if (count < 0) return null;
  return (
    <span
      className="doc-live-mark"
      data-tooltip={count === 0 ? "Live" : `Live with ${count} ${count === 1 ? "other person" : "other people"}`}
    >
      <span className="live-dot" aria-hidden="true" />
      <span className="sr-only">Live</span>
      {count > 0 && <span className="mono-tabular">{count}</span>}
    </span>
  );
}

/** Who is in a section, in the outline (`FR-041`). */
export function OutlinePeers({ peers }: { peers: OutlinePresence[] }) {
  if (peers.length === 0) return null;
  const names = peers.map((p) => firstName(p.name));
  const shown = peers.slice(0, 3);
  return (
    <span
      className="outline-peers"
      data-tooltip={`${names.join(", ")} ${peers.length === 1 ? "is" : "are"} here`}
    >
      <span className="sr-only">{names.join(", ")} here</span>
      {shown.map((peer) => (
        <span
          key={peer.peerId}
          className="outline-peer-dot"
          style={peerStyle(peer.actorHex)}
          data-typing={peer.typing ? "true" : undefined}
          aria-hidden="true"
        />
      ))}
      {peers.length > shown.length && (
        <span className="outline-peer-more" aria-hidden="true">
          +{peers.length - shown.length}
        </span>
      )}
    </span>
  );
}

// ---- Editor ----------------------------------------------------------------------------------

/** "Following Noor" above the editor, with a way out (`FR-041`). */
export function FollowBanner({ docId }: { docId: DocumentId }) {
  const paneId = usePaneId();
  const followed = useLive(
    useCallback(
      (s) => {
        const peer = followedIn(s, docId, paneId);
        return peer ? { name: peer.name, actorHex: peer.actor_hex } : null;
      },
      [docId, paneId]
    ),
    (a, b) => a?.name === b?.name && a?.actorHex === b?.actorHex
  );
  if (!followed) return null;
  return (
    <div className="follow-banner" role="status" style={peerStyle(followed.actorHex)}>
      <Eye size={14} aria-hidden="true" />
      <span>
        Following <strong>{firstName(followed.name)}</strong>
      </span>
      <button type="button" className="btn btn-ghost btn-sm" onClick={() => setFollowing(null)}>
        Stop following
      </button>
    </div>
  );
}

/**
 * Collaborators' carets in the section title. An input cannot hold markup, so,
 * like the find highlights, the same text is laid out transparently over the
 * field, with a caret at each person's offset; it follows the field's scroll.
 */
export function TitleCarets({
  fieldRef,
  text,
  peers,
}: {
  fieldRef: RefObject<HTMLInputElement | null>;
  text: string;
  peers: PeerPresence[];
}) {
  const innerRef = useRef<HTMLSpanElement>(null);
  const now = useIdleNow(peers.map((p) => p.active_at_ms));

  useEffect(() => {
    const field = fieldRef.current;
    const inner = innerRef.current;
    if (!field || !inner) return;
    const sync = () => {
      inner.style.transform = `translateX(${-field.scrollLeft}px)`;
    };
    sync();
    field.addEventListener("scroll", sync);
    field.addEventListener("input", sync);
    field.addEventListener("select", sync);
    return () => {
      field.removeEventListener("scroll", sync);
      field.removeEventListener("input", sync);
      field.removeEventListener("select", sync);
    };
  }, [fieldRef, peers.length]);

  const carets = peers
    .filter((p) => p.head !== null)
    .map((p) => ({ ...p, at: Math.min(Math.max(p.head ?? 0, 0), text.length) }))
    .sort((a, b) => a.at - b.at);
  if (carets.length === 0) return null;

  const parts: ReactNode[] = [];
  let at = 0;
  for (const caret of carets) {
    if (caret.at > at) parts.push(text.slice(at, caret.at));
    at = caret.at;
    parts.push(
      <span
        key={caret.peer_id}
        className={`remote-caret${isIdle(caret.active_at_ms, now) ? " is-idle" : ""}`}
        style={peerStyle(caret.actor_hex)}
        data-typing={caret.typing ? "true" : "false"}
      >
        <span className="remote-caret-label">{firstName(caret.name)}</span>
      </span>
    );
  }
  if (at < text.length) parts.push(text.slice(at));

  return (
    <div className="title-carets" aria-hidden="true">
      <span ref={innerRef} className="title-carets-inner">
        {parts}
      </span>
    </div>
  );
}

// ---- Notices ---------------------------------------------------------------------------------

const NOTICE_MS = 5_000;
const CHECKPOINT_NOTICE_MS = 9_000;

function NoticeItem({
  notice,
  docTitle,
  onOpenDigest,
}: {
  notice: LiveNotice;
  docTitle: string | null;
  onOpenDigest?: () => void;
}) {
  const [paused, setPaused] = useState(false);
  useEffect(() => {
    if (paused) return;
    const timer = window.setTimeout(
      () => dismissNotice(notice.id),
      notice.activity.kind === "checkpoint" ? CHECKPOINT_NOTICE_MS : NOTICE_MS
    );
    return () => window.clearTimeout(timer);
  }, [notice, paused]);

  const name = firstName(notice.name);
  let icon: ReactNode;
  let text: ReactNode;
  switch (notice.activity.kind) {
    case "joined":
      icon = <LogIn size={14} aria-hidden="true" />;
      text = (
        <>
          <strong>{name}</strong> joined
        </>
      );
      break;
    case "left":
      icon = <LogOut size={14} aria-hidden="true" />;
      text = (
        <>
          <strong>{name}</strong> left
        </>
      );
      break;
    case "lost":
      icon = <WifiOff size={14} aria-hidden="true" />;
      text = (
        <>
          <strong>{name}</strong> lost connection. Reconnecting…
        </>
      );
      break;
    case "code_changed":
      icon = <KeyRound size={14} aria-hidden="true" />;
      text = (
        <>
          <strong>{name}</strong> uses a new invite code now. Ask for it to work with them again.
        </>
      );
      break;
    case "resumed":
      icon = <Radio size={14} aria-hidden="true" />;
      text = notice.activity.invitedBy
        ? `Live again with the code from ${firstName(notice.activity.invitedBy)}`
        : "Live again with the same invite code";
      break;
    default:
      icon = <GitCommitHorizontal size={14} aria-hidden="true" />;
      text = (
        <>
          <strong>{name}</strong> saved a checkpoint
          {notice.activity.note ? <span className="live-notice-note cut-lines">“{notice.activity.note}”</span> : null}
        </>
      );
  }

  return (
    <li
      className="live-notice"
      style={peerStyle(notice.actorHex)}
      data-kind={notice.activity.kind}
      onPointerEnter={() => setPaused(true)}
      onPointerLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
    >
      <span className="live-notice-icon">{icon}</span>
      <span className="live-notice-text">
        {text}
        {docTitle && <span className="live-notice-doc">in {docTitle}</span>}
      </span>
      {notice.activity.kind === "checkpoint" && onOpenDigest && (
        <button type="button" className="btn btn-ghost btn-sm" onClick={onOpenDigest}>
          <Link2 size={14} aria-hidden="true" />
          <span>Review</span>
        </button>
      )}
      <button
        type="button"
        className="live-notice-close"
        aria-label="Dismiss"
        onClick={() => dismissNotice(notice.id)}
      >
        <X size={14} aria-hidden="true" />
      </button>
    </li>
  );
}

/** Joined, left, reconnecting, new-code and checkpoint notices, bottom right (`FR-043`). */
export function LiveNotices({
  activeDocId,
  openDocIds,
  titleOf,
  onOpenDigest,
}: {
  activeDocId: DocumentId | null;
  openDocIds: readonly DocumentId[];
  titleOf: (docId: DocumentId) => string | null;
  /** Shown on checkpoint notices for documents on screen in Review mode. */
  onOpenDigest?: (docId: DocumentId) => void;
}) {
  const notices = useLive((s) => s.notices);
  return (
    <ol className="live-notices" aria-live="polite" aria-label="Collaboration notices">
      {notices.map((notice) => (
        <NoticeItem
          key={notice.id}
          notice={notice}
          docTitle={notice.docId === activeDocId ? null : titleOf(notice.docId)}
          onOpenDigest={
            onOpenDigest && openDocIds.includes(notice.docId)
              ? () => onOpenDigest(notice.docId)
              : undefined
          }
        />
      ))}
    </ol>
  );
}

