import {
  useEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type FocusEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { announce } from "./LiveAnnouncer";

/** How long the pointer has to stay on the button before a press counts. */
export const CHARGE_MS = 1000;

type Charge = "idle" | "charging" | "ready";
/** What holds the charge: a pointer over it, the keyboard focus on it, or a tap. */
type Holder = "pointer" | "focus" | "touch";

function hasKeyboardFocus(event: FocusEvent<HTMLElement>): boolean {
  try {
    return event.currentTarget.matches(":focus-visible");
  } catch {
    return true;
  }
}

interface ChargeButtonProps {
  children: ReactNode;
  /** Read out once a press counts. */
  readyText: string;
  className?: string;
  /** The deed is being done, so neither charging nor pressing is possible. */
  disabled?: boolean;
  onPress: () => void;
}

/**
 * A button that deletes something. It fills up while the pointer rests on it
 * and only a press on the full button counts; leaving empties it again, so a
 * stray or doubled click never deletes. Keeping the keyboard focus on it fills
 * it the same way, and on a touch screen a tap does, until one lands elsewhere.
 *
 * The label is drawn twice, once for each ground, and the filled copy is
 * uncovered from the left: the words stay readable at the edge that passes.
 */
export function ChargeButton({
  children,
  readyText,
  className = "",
  disabled = false,
  onPress,
}: ChargeButtonProps) {
  const [charge, setCharge] = useState<Charge>("idle");
  const holders = useRef(new Set<Holder>());
  const timer = useRef(0);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const hintId = useId();
  const readyTextRef = useRef(readyText);
  readyTextRef.current = readyText;

  function hold(holder: Holder) {
    if (disabled || holders.current.has(holder)) return;
    holders.current.add(holder);
    if (holders.current.size > 1) return;
    setCharge("charging");
    timer.current = window.setTimeout(() => {
      setCharge("ready");
      announce(readyTextRef.current);
    }, CHARGE_MS);
  }

  function release(holder: Holder) {
    if (!holders.current.delete(holder) || holders.current.size > 0) return;
    window.clearTimeout(timer.current);
    setCharge("idle");
  }

  useEffect(() => () => window.clearTimeout(timer.current), []);

  useEffect(() => {
    if (!disabled) return;
    holders.current.clear();
    window.clearTimeout(timer.current);
    setCharge("idle");
  }, [disabled]);

  // A finger leaves the button with every tap, so a tap elsewhere is what ends it.
  const releaseRef = useRef(release);
  releaseRef.current = release;
  useEffect(() => {
    function handlePointerDown(event: PointerEvent) {
      if (!buttonRef.current?.contains(event.target as Node)) releaseRef.current("touch");
    }
    window.addEventListener("pointerdown", handlePointerDown, true);
    return () => window.removeEventListener("pointerdown", handlePointerDown, true);
  }, []);

  const holderOf = (event: ReactPointerEvent): Holder =>
    event.pointerType === "touch" ? "touch" : "pointer";

  const button = (
    <button
      ref={buttonRef}
      type="button"
      className={`btn charge-btn ${className}`}
      data-charge={charge}
      style={{ "--charge-time": `${CHARGE_MS}ms` } as CSSProperties}
      disabled={disabled}
      aria-disabled={charge !== "ready"}
      aria-describedby={hintId}
      onPointerEnter={(event) => hold(holderOf(event))}
      // Still over it after a press that failed: moving starts it again.
      onPointerMove={(event) => hold(holderOf(event))}
      onPointerLeave={() => release("pointer")}
      onFocus={(event) => {
        if (hasKeyboardFocus(event)) hold("focus");
      }}
      onBlur={() => {
        release("focus");
        release("touch");
      }}
      onKeyDown={(event) => {
        // A key held down since before it was full must not go through.
        if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
      }}
      onClick={() => {
        if (charge === "ready") onPress();
      }}
    >
      <span className="charge-label">{children}</span>
      <span className="charge-fill" aria-hidden="true">
        {children}
      </span>
    </button>
  );
  return (
    <>
      {button}
      <span id={hintId} hidden>
        Stay on this button for a second to unlock it.
      </span>
    </>
  );
}
