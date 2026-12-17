import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";

/**
 * Exit animations for menus, dialogs and modals.
 *
 * `<Presence value={x}>{(x) => <Dialog … />}</Presence>` mounts the dialog while
 * `x` is set and, when it clears, keeps the last one mounted in a closing state
 * until its exit animation ends. The wrapper is `display: contents` and carries
 * `data-presence="open" | "closing"`, so app.css swaps each surface's entrance
 * for its exit (`weft-*-out`, `--dur-exit`) without the surface knowing. While
 * closing, the subtree is `inert`; dialogs read `usePresence()` so they let go
 * of Escape and return focus the moment closing starts, not when it ends.
 * Reopening during an exit mounts a fresh surface. Where animations cannot run
 * (reduced motion makes them 1ms; jsdom has none), unmounting is immediate.
 */

const PresenceContext = createContext(true);

/** False while the surrounding surface is closing (true outside any Presence). */
export function usePresence(): boolean {
  return useContext(PresenceContext);
}

/** A cap, so a surface never lingers if an animation is cancelled or never starts. */
const EXIT_TIMEOUT_MS = 400;

function isExitAnimation(animation: Animation): boolean {
  const name = (animation as Animation & { animationName?: string }).animationName;
  return typeof name === "string" && name.endsWith("-out");
}

/**
 * Calls `done` once the element's exit animations (`@keyframes *-out`) have
 * finished, at once when there are none. Returns a cancel function.
 */
export function whenExitAnimationsEnd(
  element: Element,
  done: () => void,
  options: { subtree?: boolean } = {}
): () => void {
  const animations =
    typeof element.getAnimations === "function"
      ? element.getAnimations({ subtree: options.subtree ?? true }).filter(isExitAnimation)
      : [];
  let settled = false;
  if (animations.length === 0) {
    settled = true;
    done();
    return () => {};
  }
  const finish = () => {
    if (settled) return;
    settled = true;
    window.clearTimeout(timer);
    done();
  };
  const timer = window.setTimeout(finish, EXIT_TIMEOUT_MS);
  Promise.all(animations.map((animation) => animation.finished)).then(finish, finish);
  return () => {
    settled = true;
    window.clearTimeout(timer);
  };
}

type Present<T> = Exclude<T, null | undefined | false>;

interface Shown<T> {
  value: T;
  /** Bumped on every reopen, so a surface reopened mid-exit mounts fresh. */
  key: number;
  closing: boolean;
}

interface PresenceProps<T> {
  /** The surface shows while this is set (anything but null, undefined or false). */
  value: T | null | undefined | false;
  children: (value: Present<T>) => ReactNode;
}

export function Presence<T>({ value, children }: PresenceProps<T>) {
  const present = value !== null && value !== undefined && value !== false;
  const [shown, setShown] = useState<Shown<Present<T>> | null>(() =>
    present ? { value: value as Present<T>, key: 0, closing: false } : null
  );
  const wrapperRef = useRef<HTMLDivElement>(null);

  // Derived state, updated during render so open and close land in one commit.
  if (present) {
    if (shown === null || shown.closing || shown.value !== value) {
      const reopening = shown === null || shown.closing;
      setShown({
        value: value as Present<T>,
        key: reopening ? (shown?.key ?? 0) + 1 : shown.key,
        closing: false,
      });
    }
  } else if (shown !== null && !shown.closing) {
    setShown({ ...shown, closing: true });
  }

  const closing = shown?.closing ?? false;
  const shownKey = shown?.key;
  useEffect(() => {
    if (!closing) return;
    const wrapper = wrapperRef.current;
    const unmount = () =>
      setShown((current) => (current && current.closing && current.key === shownKey ? null : current));
    if (!wrapper) {
      unmount();
      return;
    }
    return whenExitAnimationsEnd(wrapper, unmount);
  }, [closing, shownKey]);

  if (!shown) return null;
  return (
    <PresenceContext.Provider value={!shown.closing}>
      <div
        key={shown.key}
        ref={wrapperRef}
        className="presence"
        data-presence={shown.closing ? "closing" : "open"}
        inert={shown.closing}
      >
        {children(shown.value)}
      </div>
    </PresenceContext.Provider>
  );
}
