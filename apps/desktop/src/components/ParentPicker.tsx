import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";
import type { NodeId } from "../types/ipc";
import { Presence } from "./Presence";

/**
 * The node editor's "Parent" field: a select-only combobox (WAI-ARIA APG) in
 * place of a native `<select>`, so the list can show the outline's shape and
 * look like the app's menus.
 *
 * Focus stays on the trigger; the listbox's active option is announced through
 * `aria-activedescendant`. Closed: `↓` `↑` `Enter` `Space` open it on the
 * current parent, `Home` / `End` on the first / last, and typing a title's
 * first letters opens it there. Open: `↑` `↓` `Home` `End` `PageUp` `PageDown`
 * and type-ahead move; `Enter`, `Space`, `Alt+↑` or `Tab` choose; `Esc` closes
 * without changing anything. Choosing the current parent is a no-op.
 */

export interface ParentOption {
  /** `null` for the top level. */
  id: NodeId | null;
  title: string;
  /** Full outline path, for the accessible name and the tooltip. */
  path: string;
  depth: number;
}

const VIEWPORT_MARGIN = 8;
const ANCHOR_GAP = 4;
const MAX_LIST_HEIGHT = 320;
const PAGE_STEP = 10;
const TYPEAHEAD_RESET_MS = 500;

interface ParentPickerProps {
  id: string;
  labelId: string;
  value: NodeId | null;
  options: ParentOption[];
  onChange: (parentId: NodeId | null) => void;
}

export function ParentPicker({ id, labelId, value, options, onChange }: ParentPickerProps) {
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listboxId = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const typeahead = useRef({ text: "", timer: 0 });

  const selectedIndex = Math.max(
    0,
    options.findIndex((option) => option.id === value)
  );
  const selected = options[selectedIndex];
  const last = options.length - 1;
  const optionId = (index: number) => `${listboxId}-option-${index}`;

  const openAt = useCallback((index: number) => {
    setActive(index);
    setOpen(true);
  }, []);

  const close = useCallback(() => setOpen(false), []);

  const choose = useCallback(
    (index: number) => {
      const option = options[index];
      setOpen(false);
      triggerRef.current?.focus({ preventScroll: true });
      if (option && option.id !== value) onChange(option.id);
    },
    [options, value, onChange]
  );

  // The options can change under an open list (a sync, a rename): keep the
  // active index in range rather than pointing past the end.
  const activeIndex = Math.min(active, last);

  useEffect(() => () => window.clearTimeout(typeahead.current.timer), []);

  /** Next option whose title starts with the typed text, wrapping round. */
  function matchTypeahead(char: string): number | null {
    const state = typeahead.current;
    window.clearTimeout(state.timer);
    state.timer = window.setTimeout(() => {
      state.text = "";
    }, TYPEAHEAD_RESET_MS);
    const repeated = state.text.length > 0 && [...state.text].every((c) => c === char);
    state.text += char;
    const needle = repeated ? char : state.text;
    const from = open ? activeIndex : selectedIndex;
    // A new search starts after the current option; a longer one may stay on it.
    const offset = needle.length === 1 ? 1 : 0;
    for (let step = 0; step < options.length; step += 1) {
      const index = (from + offset + step) % options.length;
      if (options[index].title.toLocaleLowerCase().startsWith(needle.toLocaleLowerCase())) {
        return index;
      }
    }
    return null;
  }

  function handleKeyDown(event: ReactKeyboardEvent<HTMLButtonElement>) {
    const { key, altKey, ctrlKey, metaKey } = event;
    const printable = key.length === 1 && !ctrlKey && !metaKey && !altKey;

    if (!open) {
      if (key === "ArrowDown" || key === "ArrowUp" || key === "Enter" || key === " ") {
        event.preventDefault();
        openAt(selectedIndex);
      } else if (key === "Home") {
        event.preventDefault();
        openAt(0);
      } else if (key === "End") {
        event.preventDefault();
        openAt(last);
      } else if (printable) {
        event.preventDefault();
        openAt(matchTypeahead(key) ?? selectedIndex);
      }
      return;
    }

    switch (key) {
      case "ArrowDown":
        event.preventDefault();
        setActive(Math.min(activeIndex + 1, last));
        return;
      case "ArrowUp":
        event.preventDefault();
        if (altKey) choose(activeIndex);
        else setActive(Math.max(activeIndex - 1, 0));
        return;
      case "Home":
        event.preventDefault();
        setActive(0);
        return;
      case "End":
        event.preventDefault();
        setActive(last);
        return;
      case "PageDown":
        event.preventDefault();
        setActive(Math.min(activeIndex + PAGE_STEP, last));
        return;
      case "PageUp":
        event.preventDefault();
        setActive(Math.max(activeIndex - PAGE_STEP, 0));
        return;
      case "Enter":
        event.preventDefault();
        choose(activeIndex);
        return;
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        close();
        return;
      case "Tab":
        // Choose and let focus move on, as a native select does.
        choose(activeIndex);
        return;
      case " ":
        event.preventDefault();
        if (typeahead.current.text) {
          const match = matchTypeahead(" ");
          if (match !== null) setActive(match);
        } else {
          choose(activeIndex);
        }
        return;
      default:
        if (printable) {
          event.preventDefault();
          const match = matchTypeahead(key);
          if (match !== null) setActive(match);
        }
    }
  }

  return (
    <>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        role="combobox"
        className="parent-picker"
        aria-labelledby={labelId}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listboxId : undefined}
        aria-activedescendant={open ? optionId(activeIndex) : undefined}
        data-truncate-host=""
        onClick={() => (open ? close() : openAt(selectedIndex))}
        onKeyDown={handleKeyDown}
      >
        <span
          className="parent-picker-value"
          data-truncate=""
          data-truncate-text={selected?.path}
          data-truncate-placement="bottom"
        >
          {selected?.title}
        </span>
        <ChevronDown size={14} aria-hidden="true" className="parent-picker-chevron" />
      </button>
      {createPortal(
        <Presence value={open}>
          {() => (
            <ParentListbox
              id={listboxId}
              labelId={labelId}
              anchorRef={triggerRef}
              options={options}
              activeIndex={activeIndex}
              selectedIndex={selectedIndex}
              optionId={optionId}
              onHover={setActive}
              onChoose={choose}
              onDismiss={close}
            />
          )}
        </Presence>,
        document.body
      )}
    </>
  );
}

function ParentListbox({
  id,
  labelId,
  anchorRef,
  options,
  activeIndex,
  selectedIndex,
  optionId,
  onHover,
  onChoose,
  onDismiss,
}: {
  id: string;
  labelId: string;
  anchorRef: RefObject<HTMLButtonElement | null>;
  options: ParentOption[];
  activeIndex: number;
  selectedIndex: number;
  optionId: (index: number) => string;
  onHover: (index: number) => void;
  onChoose: (index: number) => void;
  onDismiss: () => void;
}) {
  const listRef = useRef<HTMLDivElement>(null);
  const [placement, setPlacement] = useState<{
    left: number;
    top: number;
    minWidth: number;
    maxHeight: number;
    origin: string;
  } | null>(null);

  // Below the trigger, or above it when there is clearly more room there.
  useLayoutEffect(() => {
    const anchor = anchorRef.current;
    const list = listRef.current;
    if (!anchor || !list) return;
    const rect = anchor.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const below = vh - rect.bottom - ANCHOR_GAP - VIEWPORT_MARGIN;
    const above = rect.top - ANCHOR_GAP - VIEWPORT_MARGIN;
    const wanted = Math.min(list.scrollHeight, MAX_LIST_HEIGHT);
    const flip = below < wanted && above > below;
    const maxHeight = Math.max(0, Math.min(MAX_LIST_HEIGHT, flip ? above : below));
    const height = Math.min(wanted, maxHeight);
    const width = Math.max(list.offsetWidth, rect.width);
    const left = Math.min(
      Math.max(VIEWPORT_MARGIN, rect.left),
      Math.max(VIEWPORT_MARGIN, vw - width - VIEWPORT_MARGIN)
    );
    setPlacement({
      left,
      top: flip ? rect.top - ANCHOR_GAP - height : rect.bottom + ANCHOR_GAP,
      minWidth: rect.width,
      maxHeight,
      origin: flip ? "bottom left" : "top left",
    });
  }, [anchorRef]);

  // Keep the active option in view as the keyboard moves it.
  useLayoutEffect(() => {
    if (!placement) return;
    listRef.current
      ?.querySelector<HTMLElement>(`[data-index="${activeIndex}"]`)
      ?.scrollIntoView?.({ block: "nearest" });
  }, [activeIndex, placement]);

  // Like the app's menus: a press elsewhere, a scroll behind it, a resize or
  // leaving the window closes the list without changing anything.
  useEffect(() => {
    function outside(target: EventTarget | null) {
      const node = target as Node | null;
      return !listRef.current?.contains(node) && !anchorRef.current?.contains(node);
    }
    function handlePointerDown(event: PointerEvent) {
      if (outside(event.target)) onDismiss();
    }
    function handleScroll(event: Event) {
      if (!listRef.current?.contains(event.target as Node)) onDismiss();
    }
    window.addEventListener("pointerdown", handlePointerDown, true);
    window.addEventListener("scroll", handleScroll, true);
    window.addEventListener("resize", onDismiss);
    window.addEventListener("blur", onDismiss);
    return () => {
      window.removeEventListener("pointerdown", handlePointerDown, true);
      window.removeEventListener("scroll", handleScroll, true);
      window.removeEventListener("resize", onDismiss);
      window.removeEventListener("blur", onDismiss);
    };
  }, [anchorRef, onDismiss]);

  const style: CSSProperties = placement
    ? {
        left: placement.left,
        top: placement.top,
        minWidth: placement.minWidth,
        maxHeight: placement.maxHeight,
        transformOrigin: placement.origin,
      }
    : { left: 0, top: 0, visibility: "hidden" };

  return (
    <div
      ref={listRef}
      id={id}
      role="listbox"
      aria-labelledby={labelId}
      className="parent-listbox"
      data-positioned={placement ? "true" : undefined}
      style={style}
    >
      {options.map((option, index) => (
        <div
          key={option.id ?? "__root__"}
          id={optionId(index)}
          role="option"
          aria-selected={index === selectedIndex}
          aria-label={option.depth > 0 ? option.path : undefined}
          className="parent-option"
          data-index={index}
          data-active={index === activeIndex ? "true" : undefined}
          style={{ "--depth": option.depth } as CSSProperties}
          // Keep focus on the combobox, as the pattern requires.
          onPointerDown={(event) => event.preventDefault()}
          onPointerMove={() => {
            if (index !== activeIndex) onHover(index);
          }}
          onClick={() => onChoose(index)}
        >
          <span className="parent-option-check" aria-hidden="true">
            {index === selectedIndex && <Check size={14} />}
          </span>
          <span className="parent-option-text cut-text">{option.title}</span>
        </div>
      ))}
    </div>
  );
}
