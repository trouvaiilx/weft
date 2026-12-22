import type { CSSProperties } from "react";
import type { PathKind } from "../types/ipc";

/**
 * How collaborators are shown (Stage 6f, `FR-040`): a first name, initials,
 * and a hue derived from the Automerge actor, so the same person has the same
 * colour on every computer and in every document.
 */

/** A caret or avatar is idle (semi-transparent) this long after its last move or keystroke. */
export const IDLE_AFTER_MS = 4_000;

/** The first word of a self-asserted display name. */
export function firstName(name: string): string {
  const first = name.trim().split(/\s+/)[0] ?? "";
  return first || "Someone";
}

/** Up to two initials. */
export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  const chars = words.length === 1 ? [...words[0]].slice(0, 2) : [[...words[0]][0], [...words[words.length - 1]][0]];
  return chars.join("").toUpperCase();
}

/** A stable hue (0–359) for an actor; hex digits are hashed so nearby ids differ. */
export function peerHue(actorHex: string): number {
  let hash = 2166136261;
  for (const char of actorHex || "0") {
    hash ^= char.charCodeAt(0);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0) % 360;
}

/** Inline style carrying the person's hue; app.css turns it into `--peer`. */
export function peerStyle(actorHex: string): CSSProperties {
  return { "--peer-hue": String(peerHue(actorHex)) } as CSSProperties;
}

export function isIdle(activeAtMs: number, now: number = Date.now()): boolean {
  return now - activeAtMs >= IDLE_AFTER_MS;
}

/** How a connection path reads in the collaborator list. */
export function pathLabel(path: PathKind): string {
  switch (path) {
    case "lan":
      return "Local network";
    case "direct":
      return "Direct";
    case "relay":
      return "Relay";
    default:
      return "Reconnecting…";
  }
}
