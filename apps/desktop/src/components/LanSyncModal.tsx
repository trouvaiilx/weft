import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import {
  AlertCircle,
  AlertTriangle,
  Check,
  Copy,
  Download,
  Network,
  Radio,
  RefreshCw,
  WifiOff,
  X,
} from "lucide-react";
import { normalizeIpcError, weftClient } from "../api/weftClient";
import type {
  DiscoveredPeer,
  DocumentId,
  DocumentSummary,
  IpcError,
  PeerAddress,
  SharedDocSummary,
  SyncSessionOutcome,
} from "../types/ipc";
import { usePresence } from "./Presence";

/** How often the open window looks at who mDNS has found; this reads a local list only. */
export const PEER_REFRESH_MS = 2_000;

interface LanSyncModalProps {
  onClose: () => void;
  documents: DocumentSummary[];
  /** Null until something has been shared. */
  localListenAddr: string | null;
  mdnsEnabled: boolean;
  onWorkspaceChanged: () => Promise<void>;
  onOpenDocument?: (docId: DocumentId) => Promise<void>;
  returnFocusTo?: HTMLElement | null;
}

function normalizeHost(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.startsWith("[") && trimmed.endsWith("]")) {
    return trimmed.slice(1, -1).trim();
  }
  return trimmed;
}

function formatPeerEndpoint(peer: PeerAddress): string {
  const bare = normalizeHost(peer.host);
  return bare.includes(":") ? `[${bare}]:${peer.port}` : `${bare}:${peer.port}`;
}

function parsePort(raw: string): number | null {
  if (!/^\d+$/.test(raw)) {
    return null;
  }
  const port = Number(raw);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    return null;
  }
  return port;
}

function countColons(value: string): number {
  let count = 0;
  for (let i = 0; i < value.length; i += 1) {
    if (value[i] === ":") count += 1;
  }
  return count;
}

function isValidStandaloneHost(host: string): boolean {
  if (!host || /\s/.test(host) || host.includes("[") || host.includes("]")) {
    return false;
  }
  const colons = countColons(host);
  if (colons === 1) {
    return false;
  }
  if (
    colons >= 2 &&
    !/^[0-9a-fA-F:]+(\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3})?(%[^\s[\]]+)?$/.test(
      host
    )
  ) {
    return false;
  }
  return true;
}

function parsePeerTarget(rawHost: string, rawPort: string): PeerAddress | null {
  const trimmedHost = rawHost.trim();
  const trimmedPort = rawPort.trim();

  if (!trimmedHost) {
    return null;
  }

  if (!trimmedPort) {
    const bracketedMatch = /^\[([^\]]+)\]:(.*)$/.exec(trimmedHost);
    if (bracketedMatch) {
      const host = bracketedMatch[1].trim();
      const port = parsePort(bracketedMatch[2].trim());
      if (
        !host ||
        !host.includes(":") ||
        !isValidStandaloneHost(host) ||
        port === null
      ) {
        return null;
      }
      return { host, port };
    }

    const ipv4OrNameMatch = /^([^:\s]+):(.*)$/.exec(trimmedHost);
    if (ipv4OrNameMatch) {
      const host = ipv4OrNameMatch[1].trim();
      const port = parsePort(ipv4OrNameMatch[2].trim());
      if (!isValidStandaloneHost(host) || port === null) {
        return null;
      }
      return { host, port };
    }

    return null;
  }

  const port = parsePort(trimmedPort);
  if (port === null) {
    return null;
  }

  const host = normalizeHost(trimmedHost);
  if (!isValidStandaloneHost(host)) {
    return null;
  }
  if (trimmedHost.startsWith("[") && !host.includes(":")) {
    return null;
  }
  return { host, port };
}

export function LanSyncModal({
  onClose,
  documents,
  localListenAddr,
  mdnsEnabled,
  onWorkspaceChanged,
  onOpenDocument,
  returnFocusTo,
}: LanSyncModalProps) {
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const mountedRef = useRef(true);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const present = usePresence();

  const [copiedAddr, setCopiedAddr] = useState(false);
  const [sharingDocId, setSharingDocId] = useState<DocumentId | null>(null);

  const [mdnsActive, setMdnsActive] = useState(mdnsEnabled);
  const [mdnsBusy, setMdnsBusy] = useState(false);
  const [peers, setPeers] = useState<DiscoveredPeer[]>([]);
  const [peersLoading, setPeersLoading] = useState(false);

  const [hostInput, setHostInput] = useState("");
  const [portInput, setPortInput] = useState("");
  const [selectedPeerEndpoint, setSelectedPeerEndpoint] = useState<string | null>(
    null
  );

  const [catalogLoading, setCatalogLoading] = useState(false);
  const [queriedPeer, setQueriedPeer] = useState<PeerAddress | null>(null);
  const [catalog, setCatalog] = useState<SharedDocSummary[] | null>(null);

  const [syncingDocId, setSyncingDocId] = useState<DocumentId | null>(null);
  const [openingDoc, setOpeningDoc] = useState(false);
  const [syncOutcome, setSyncOutcome] = useState<SyncSessionOutcome | null>(
    null
  );
  const [syncError, setSyncError] = useState<IpcError | null>(null);

  const mdnsActiveRef = useRef(mdnsActive);
  const peerScanSeqRef = useRef(0);
  const mdnsToggleSeqRef = useRef(0);

  useEffect(() => {
    mdnsActiveRef.current = mdnsEnabled;
    setMdnsActive(mdnsEnabled);
    if (!mdnsEnabled) {
      peerScanSeqRef.current += 1;
      setPeers([]);
      setPeersLoading(false);
    }
  }, [mdnsEnabled]);

  useEffect(() => {
    if (!present) return;
    mountedRef.current = true;
    const fallbackTarget =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    previousFocusRef.current = returnFocusTo ?? fallbackTarget;
    closeBtnRef.current?.focus();

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        onCloseRef.current();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      mountedRef.current = false;
      window.removeEventListener("keydown", handleKeyDown);
      if (previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus();
      }
      previousFocusRef.current = null;
    };
  }, [returnFocusTo, present]);

  const loadDiscoveredPeers = useCallback(async () => {
    if (!mdnsActiveRef.current) {
      return;
    }
    const seq = ++peerScanSeqRef.current;
    setPeersLoading(true);
    try {
      const nextPeers = await weftClient.listDiscoveredPeers();
      if (
        mountedRef.current &&
        mdnsActiveRef.current &&
        peerScanSeqRef.current === seq
      ) {
        setPeers(nextPeers);
      }
    } catch (err) {
      if (
        mountedRef.current &&
        mdnsActiveRef.current &&
        peerScanSeqRef.current === seq
      ) {
        setSyncError(normalizeIpcError(err));
      }
    } finally {
      if (mountedRef.current && peerScanSeqRef.current === seq) {
        setPeersLoading(false);
      }
    }
  }, []);

  /** Keeps the list true without a click: people who stop sharing go, people who return appear. */
  const pollDiscoveredPeers = useCallback(async () => {
    const seq = peerScanSeqRef.current;
    try {
      const nextPeers = await weftClient.listDiscoveredPeers();
      if (mountedRef.current && mdnsActiveRef.current && peerScanSeqRef.current === seq) {
        setPeers((current) =>
          JSON.stringify(current) === JSON.stringify(nextPeers) ? current : nextPeers
        );
      }
    } catch {
      // The next look, or Refresh peers, reports it.
    }
  }, []);

  useEffect(() => {
    mdnsActiveRef.current = mdnsActive;
    let poll: number | null = null;
    if (mdnsActive) {
      void loadDiscoveredPeers();
      poll = window.setInterval(() => void pollDiscoveredPeers(), PEER_REFRESH_MS);
    } else {
      peerScanSeqRef.current += 1;
      setPeers([]);
      setPeersLoading(false);
    }
    return () => {
      peerScanSeqRef.current += 1;
      if (poll !== null) window.clearInterval(poll);
    };
  }, [mdnsActive, loadDiscoveredPeers, pollDiscoveredPeers]);

  async function handleCopyListenAddr() {
    if (!localListenAddr) return;
    try {
      await navigator.clipboard.writeText(localListenAddr);
      if (mountedRef.current) {
        setCopiedAddr(true);
        window.setTimeout(() => {
          if (mountedRef.current) setCopiedAddr(false);
        }, 1600);
      }
    } catch {
      if (mountedRef.current) setCopiedAddr(false);
    }
  }

  async function handleToggleShare(docId: DocumentId, shared: boolean) {
    setSharingDocId(docId);
    setSyncError(null);
    try {
      await weftClient.setDocShared(docId, shared);
      await onWorkspaceChanged();
    } catch (err) {
      if (mountedRef.current) {
        setSyncError(normalizeIpcError(err));
      }
    } finally {
      if (mountedRef.current) {
        setSharingDocId(null);
      }
    }
  }

  async function handleToggleMdns(enabled: boolean) {
    const toggleSeq = ++mdnsToggleSeqRef.current;
    if (!enabled) {
      peerScanSeqRef.current += 1;
      mdnsActiveRef.current = false;
      setPeersLoading(false);
    }
    setMdnsBusy(true);
    setSyncError(null);
    try {
      const active = await weftClient.toggleMdns(enabled);
      if (!mountedRef.current || mdnsToggleSeqRef.current !== toggleSeq) return;
      mdnsActiveRef.current = active;
      setMdnsActive(active);
      if (!active) {
        peerScanSeqRef.current += 1;
        setPeers([]);
        setPeersLoading(false);
      }
      await onWorkspaceChanged();
    } catch (err) {
      if (mountedRef.current && mdnsToggleSeqRef.current === toggleSeq) {
        mdnsActiveRef.current = mdnsActive;
        setSyncError(normalizeIpcError(err));
      }
    } finally {
      if (mountedRef.current && mdnsToggleSeqRef.current === toggleSeq) {
        setMdnsBusy(false);
      }
    }
  }

  function handleSelectPeer(peer: DiscoveredPeer) {
    setHostInput(normalizeHost(peer.address.host));
    setPortInput(String(peer.address.port));
    setSelectedPeerEndpoint(formatPeerEndpoint(peer.address));
    setSyncError(null);
  }

  async function handleFetchCatalog(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const target = parsePeerTarget(hostInput, portInput);
    if (!target) {
      setSyncError({
        code: "InvalidOperation",
        message:
          "Enter a valid peer host (IPv4 or IPv6) and TCP port between 1 and 65535.",
        recoverable: true,
      });
      return;
    }

    setCatalogLoading(true);
    setSyncError(null);
    setSyncOutcome(null);
    try {
      const list = await weftClient.fetchPeerCatalog(target);
      if (!mountedRef.current) return;
      setQueriedPeer(target);
      setCatalog(list);
    } catch (err) {
      if (mountedRef.current) {
        setSyncError(normalizeIpcError(err));
      }
    } finally {
      if (mountedRef.current) {
        setCatalogLoading(false);
      }
    }
  }

  async function handleSyncDoc(docId: DocumentId) {
    const target = queriedPeer ?? parsePeerTarget(hostInput, portInput);
    if (!target) {
      setSyncError({
        code: "InvalidOperation",
        message: "Enter a valid peer host and port before starting sync.",
        recoverable: true,
      });
      return;
    }

    setSyncingDocId(docId);
    setOpeningDoc(false);
    setSyncError(null);
    setSyncOutcome(null);
    try {
      const outcome = await weftClient.syncWithPeer(target, docId);
      if (!mountedRef.current) return;
      setSyncOutcome(outcome);
      await onWorkspaceChanged();
    } catch (err) {
      const error = normalizeIpcError(err);
      if (mountedRef.current) setSyncError(error);
      if (error.code === "NotShared" && queriedPeer) {
        // Their catalog has changed since it was fetched: show what they share now.
        const current = await weftClient.fetchPeerCatalog(queriedPeer).catch(() => null);
        if (mountedRef.current && current) setCatalog(current);
      }
    } finally {
      if (mountedRef.current) {
        setSyncingDocId(null);
      }
    }
  }

  async function handleOpenSyncedDoc(docId: DocumentId) {
    if (!onOpenDocument || openingDoc) return;
    setOpeningDoc(true);
    setSyncError(null);
    try {
      await onOpenDocument(docId);
      if (mountedRef.current) {
        onClose();
      }
    } catch (err) {
      if (mountedRef.current) {
        setSyncError(normalizeIpcError(err));
      }
    } finally {
      if (mountedRef.current) {
        setOpeningDoc(false);
      }
    }
  }

  function renderErrorBanner(err: IpcError) {
    const isUnreachable = err.code === "PeerUnreachable";
    const isInterrupted = err.code === "TransportInterrupted";
    const isNotShared = err.code === "NotShared";
    const title = isUnreachable
      ? "Peer unreachable"
      : isInterrupted
        ? "Sync transfer interrupted"
        : isNotShared
          ? "No longer shared"
          : "Sync error";
    const guidance = isUnreachable
      ? "Your local edits are unaffected. Check the peer address and that Weft is running on that machine."
      : isInterrupted
        ? "Your local edits are unaffected. Retry to resume from the saved state."
        : isNotShared
          ? "Your copy is unaffected. Ask them to share it again, then fetch the catalog."
          : null;

    return (
      <div
        className={`lan-alert${isInterrupted ? " lan-alert--warning" : " lan-alert--error"}`}
        role="alert"
      >
        <div className="lan-alert-icon" aria-hidden="true">
          {isUnreachable ? (
            <WifiOff size={16} />
          ) : isInterrupted ? (
            <AlertTriangle size={16} />
          ) : (
            <AlertCircle size={16} />
          )}
        </div>
        <div className="lan-alert-body">
          <div className="lan-alert-title">{title}</div>
          <div className="lan-alert-message">{err.message}</div>
          {guidance && <div className="lan-alert-guidance">{guidance}</div>}
        </div>
        <button
          type="button"
          className="icon-btn"
          aria-label="Dismiss sync alert"
          onClick={() => setSyncError(null)}
        >
          <X size={14} aria-hidden="true" />
        </button>
      </div>
    );
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className="modal-panel modal-panel--lan"
        role="dialog"
        aria-modal="true"
        aria-labelledby="lan-sync-modal-title"
      >
        <div className="modal-header-row">
          <div className="lan-title-wrap">
            <Network size={18} aria-hidden="true" />
            <h2 id="lan-sync-modal-title" className="modal-title">
              LAN Sync
            </h2>
          </div>
          <button
            ref={closeBtnRef}
            type="button"
            className="icon-btn"
            aria-label="Close LAN Sync"
            onClick={onClose}
          >
            <X size={16} aria-hidden="true" />
          </button>
        </div>

        <div className="lan-modal-scroll">
          {syncError && renderErrorBanner(syncError)}

          {syncOutcome && (
            <div className="lan-outcome-banner" role="status">
              <Check size={16} aria-hidden="true" />
              <div className="lan-outcome-text">
                <strong>
                  {syncOutcome.converged ? "Sync converged" : "Sync completed"}
                </strong>
                <span className="tabular-nums">
                  {syncOutcome.rounds_completed} rounds ·{" "}
                  {syncOutcome.bytes_sent} B sent ·{" "}
                  {syncOutcome.bytes_received} B received
                </span>
              </div>
              {onOpenDocument && syncOutcome.new_heads.length > 0 && (
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={openingDoc}
                  onClick={() => {
                    void handleOpenSyncedDoc(syncOutcome.doc_id);
                  }}
                >
                  {openingDoc ? "Opening…" : "Open document"}
                </button>
              )}
            </div>
          )}

          <section className="lan-section" aria-label="Local sharing">
            <div className="lan-section-head">
              <h3 className="lan-section-title">Share from this device</h3>
              {localListenAddr && (
                <div className="lan-endpoint-pill">
                  <code className="mono-tabular">{localListenAddr}</code>
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="Copy local listen endpoint"
                    onClick={() => void handleCopyListenAddr()}
                  >
                    {copiedAddr ? (
                      <Check size={14} aria-hidden="true" />
                    ) : (
                      <Copy size={14} aria-hidden="true" />
                    )}
                  </button>
                </div>
              )}
            </div>

            {documents.length === 0 ? (
              <p className="setting-hint">
                No documents yet. Create or import one to share it.
              </p>
            ) : (
              <ul className="lan-share-list" aria-label="Local documents sharing">
                {documents.map((doc) => (
                  <li key={doc.doc_id}>
                    <label className="lan-share-row" data-truncate-anchor="">
                      <span className="lan-share-check-label">
                        <input
                          type="checkbox"
                          data-truncate-host=""
                          checked={doc.shared_for_session}
                          disabled={sharingDocId === doc.doc_id}
                          onChange={(e) =>
                            void handleToggleShare(doc.doc_id, e.target.checked)
                          }
                        />
                        <span className="lan-share-doc-title" data-truncate="">
                          {doc.title}
                        </span>
                      </span>
                      <span
                        className={`lan-share-state${doc.shared_for_session ? " lan-share-state--on" : ""}`}
                      >
                        {doc.shared_for_session ? "Shared" : "Private"}
                      </span>
                    </label>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="lan-section" aria-label="Peer discovery">
            <div className="lan-section-head">
              <label className="lan-mdns-toggle">
                <input
                  type="checkbox"
                  checked={mdnsActive}
                  disabled={mdnsBusy}
                  onChange={(e) => void handleToggleMdns(e.target.checked)}
                />
                <Radio size={14} aria-hidden="true" />
                <span>Discover peers with mDNS</span>
              </label>

              {mdnsActive && (
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={peersLoading}
                  onClick={() => void loadDiscoveredPeers()}
                >
                  <RefreshCw
                    size={14}
                    aria-hidden="true"
                    className={peersLoading ? "icon-spin" : undefined}
                  />
                  <span>{peersLoading ? "Scanning…" : "Refresh peers"}</span>
                </button>
              )}
            </div>

            {mdnsActive ? (
              peers.length === 0 ? (
                <p className="setting-hint">
                  No peers found on this subnet yet. You can still connect by
                  address below.
                </p>
              ) : (
                <div className="lan-peer-picker" aria-label="Discovered peers">
                  {peers.map((peer) => {
                    const ep = formatPeerEndpoint(peer.address);
                    const isPicked = selectedPeerEndpoint === ep;
                    return (
                      <button
                        key={`${peer.instance_name}-${ep}`}
                        type="button"
                        className={`lan-peer-btn${isPicked ? " lan-peer-btn--selected" : ""}`}
                        onClick={() => handleSelectPeer(peer)}
                      >
                        <span className="lan-peer-name">
                          {peer.instance_name}
                        </span>
                        <code className="mono-tabular lan-peer-ep">{ep}</code>
                      </button>
                    );
                  })}
                </div>
              )
            ) : (
              <p className="setting-hint">
                Off. Turn it on to list nearby peers, or enter an IPv4 or IPv6
                address below.
              </p>
            )}
          </section>

          <section className="lan-section" aria-label="Connect to peer">
            <h3 className="lan-section-title">Connect to a peer</h3>
            <form className="lan-target-form" onSubmit={handleFetchCatalog}>
              <div className="lan-target-field lan-target-field--host">
                <label htmlFor="lan-peer-host" className="setting-label">
                  Peer host
                </label>
                <input
                  id="lan-peer-host"
                  type="text"
                  className="field-input mono-tabular"
                  placeholder="192.168.1.24 or ::1"
                  value={hostInput}
                  onChange={(e) => {
                    setHostInput(e.target.value);
                    setSelectedPeerEndpoint(null);
                  }}
                />
              </div>

              <div className="lan-target-field lan-target-field--port">
                <label htmlFor="lan-peer-port" className="setting-label">
                  Port
                </label>
                <input
                  id="lan-peer-port"
                  type="text"
                  inputMode="numeric"
                  className="field-input mono-tabular"
                  placeholder="45123"
                  value={portInput}
                  onChange={(e) => {
                    setPortInput(e.target.value);
                    setSelectedPeerEndpoint(null);
                  }}
                />
              </div>

              <button
                type="submit"
                className="btn btn-primary"
                disabled={catalogLoading}
              >
                {catalogLoading ? "Fetching…" : "Fetch catalog"}
              </button>
            </form>

            {catalog !== null && queriedPeer && (
              <div className="lan-catalog">
                <div className="lan-catalog-meta">
                  Shared catalog from{" "}
                  <code className="mono-tabular">
                    {formatPeerEndpoint(queriedPeer)}
                  </code>
                </div>
                {catalog.length === 0 ? (
                  <p className="setting-hint">
                    The peer is reachable but is not sharing any documents.
                  </p>
                ) : (
                  <ul className="lan-catalog-list">
                    {catalog.map((remoteDoc) => (
                      <li
                        key={remoteDoc.doc_id}
                        className="lan-catalog-item"
                        data-truncate-anchor=""
                      >
                        <div className="lan-catalog-doc-info">
                          <span className="lan-catalog-doc-title" data-truncate="">
                            {remoteDoc.title}
                          </span>
                          <span className="lan-catalog-doc-meta mono-tabular">
                            {remoteDoc.doc_id.slice(0, 8)} ·{" "}
                            {remoteDoc.head_count}{" "}
                            {remoteDoc.head_count === 1 ? "head" : "heads"}
                          </span>
                        </div>
                        <button
                          type="button"
                          className="btn btn-primary btn-sm"
                          data-truncate-host=""
                          aria-label={`Sync ${remoteDoc.title}`}
                          disabled={syncingDocId === remoteDoc.doc_id}
                          onClick={() => void handleSyncDoc(remoteDoc.doc_id)}
                        >
                          <Download size={14} aria-hidden="true" />
                          <span>
                            {syncingDocId === remoteDoc.doc_id
                              ? "Syncing…"
                              : "Sync"}
                          </span>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
