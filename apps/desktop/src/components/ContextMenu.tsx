import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Check, type LucideIcon } from "lucide-react";
import { Presence } from "./Presence";
import { bodyEditorFor } from "../bodyEditorRegistry";
import {
  buildBodyEditMenu,
  buildSelectionCopyMenu,
  buildTextEditMenu,
  isTextEditable,
} from "./textEditMenu";

export interface MenuItemEntry {
  kind?: "item";
  id: string;
  label: string;
  icon?: LucideIcon;
  shortcut?: string;
  danger?: boolean;
  disabled?: boolean;
  /** Renders as menuitemcheckbox (or menuitemradio with `radio`) with a check mark when defined. */
  checked?: boolean;
  /** One choice among the menu's options, such as a setting's value. */
  radio?: boolean;
  /** Secondary line under the label. */
  description?: string;
  /** Renders the label in this font, for font pickers. */
  fontFamily?: string;
  onSelect: () => void | Promise<void>;
}

export interface MenuSeparatorEntry {
  kind: "separator";
  id: string;
}

export interface MenuLabelEntry {
  kind: "label";
  id: string;
  label: string;
}

export type MenuEntry = MenuItemEntry | MenuSeparatorEntry | MenuLabelEntry;

export interface OpenMenuOptions {
  /** Accessible name of the menu. */
  label: string;
  items: MenuEntry[];
  /** Pointer position for right-click menus. */
  at?: { x: number; y: number };
  /** Element to align to for button and keyboard-invoked menus. */
  anchor?: HTMLElement | null;
  align?: "start" | "end";
  /**
   * Where focus goes when the menu closes without an action moving it. The body editor takes it
   * by its own `focus`, since the browser's would put the caret at the start of the text.
   */
  returnFocus?: HTMLElement | (() => void) | null;
  /** Stable key of the trigger, so it can show aria-expanded and a held row. */
  owner?: string;
}

interface ContextMenuApi {
  openMenu: (options: OpenMenuOptions) => void;
  closeMenu: () => void;
  openOwner: string | null;
}

const noop = () => {};
const ContextMenuContext = createContext<ContextMenuApi>({
  openMenu: noop,
  closeMenu: noop,
  openOwner: null,
});

export function useContextMenu(): ContextMenuApi {
  return useContext(ContextMenuContext);
}

const IS_MAC =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform ?? "");

export function isMacPlatform(): boolean {
  return IS_MAC;
}

/** The keys of a shortcut as the platform labels them: "mod+shift+z" -> Ctrl, Shift, Z or ⇧, ⌘, Z. */
export function shortcutKeys(keys: string): string[] {
  const parts = keys.split("+");
  const key = parts.pop() ?? "";
  const label = key.length === 1 ? key.toUpperCase() : key;
  if (IS_MAC) {
    const keyGlyphs: Record<string, string> = { Backspace: "⌫", Enter: "↩" };
    const glyphs: Record<string, string> = { mod: "⌘", shift: "⇧", alt: "⌥", ctrl: "⌃" };
    const order = ["ctrl", "alt", "shift", "mod"];
    return [
      ...order.filter((m) => parts.includes(m)).map((m) => glyphs[m]),
      keyGlyphs[key] ?? label,
    ];
  }
  const names: Record<string, string> = { mod: "Ctrl", shift: "Shift", alt: "Alt", ctrl: "Ctrl" };
  return [...parts.map((m) => names[m] ?? m), label];
}

/** "mod+shift+z" -> "Ctrl+Shift+Z" on Windows and Linux, "⇧⌘Z" on macOS. */
export function formatShortcut(keys: string): string {
  return shortcutKeys(keys).join(IS_MAC ? "" : "+");
}

/** "mod+shift+z" -> "Control+Shift+Z" (or "Meta+Shift+Z" on macOS) for aria-keyshortcuts. */
export function ariaShortcut(keys: string): string {
  const parts = keys.split("+");
  const key = parts.pop() ?? "";
  const names: Record<string, string> = {
    mod: IS_MAC ? "Meta" : "Control",
    ctrl: "Control",
    shift: "Shift",
    alt: "Alt",
  };
  const keyNames: Record<string, string> = {
    "←": "ArrowLeft",
    "→": "ArrowRight",
    "↑": "ArrowUp",
    "↓": "ArrowDown",
  };
  const name = keyNames[key] ?? (key.length === 1 ? key.toUpperCase() : key);
  return [...parts.map((m) => names[m] ?? m), name].join("+");
}

/**
 * Builds menu options for a right-click, or for Shift+F10 / the Menu key, which
 * fire `contextmenu` with no pointer position. Use it from onContextMenu.
 */
export function menuPositionFromEvent(
  event: ReactMouseEvent<HTMLElement> | MouseEvent,
  anchor: HTMLElement
): Pick<OpenMenuOptions, "at" | "anchor"> {
  // Keyboard-invoked menus arrive as a PointerEvent with an empty pointerType
  // (Chromium) or as a MouseEvent with no button and no position (older engines).
  const native = "nativeEvent" in event ? event.nativeEvent : event;
  const pointerType = (native as unknown as { pointerType?: string }).pointerType;
  const fromKeyboard =
    pointerType === "" || (event.button !== 2 && event.clientX === 0 && event.clientY === 0);
  return fromKeyboard ? { anchor } : { at: { x: event.clientX, y: event.clientY } };
}

const VIEWPORT_MARGIN = 8;
const ANCHOR_GAP = 4;

function isActionable(entry: MenuEntry): entry is MenuItemEntry {
  return entry.kind !== "separator" && entry.kind !== "label" && !entry.disabled;
}

interface MenuState extends OpenMenuOptions {
  seq: number;
}

function MenuSurface({
  menu,
  onClose,
}: {
  menu: MenuState;
  onClose: (opts: { restoreFocus: boolean }) => void;
}) {
  const surfaceRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<Map<number, HTMLButtonElement>>(new Map());
  const [position, setPosition] = useState<{
    left: number;
    top: number;
    origin: string;
  } | null>(null);

  const actionableIndexes = useMemo(
    () =>
      menu.items.flatMap((entry, index) => (isActionable(entry) ? [index] : [])),
    [menu.items]
  );

  useLayoutEffect(() => {
    const el = surfaceRef.current;
    if (!el) return;
    const width = el.offsetWidth;
    const height = el.offsetHeight;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    let left: number;
    let top: number;
    let originX = "left";
    let originY = "top";

    if (menu.anchor) {
      const rect = menu.anchor.getBoundingClientRect();
      left = menu.align === "end" ? rect.right - width : rect.left;
      top = rect.bottom + ANCHOR_GAP;
      if (menu.align === "end") originX = "right";
      if (top + height > vh - VIEWPORT_MARGIN && rect.top - height - ANCHOR_GAP >= VIEWPORT_MARGIN) {
        top = rect.top - height - ANCHOR_GAP;
        originY = "bottom";
      }
    } else {
      left = menu.at?.x ?? 0;
      top = menu.at?.y ?? 0;
      if (left + width > vw - VIEWPORT_MARGIN) {
        left = left - width;
        originX = "right";
      }
      if (top + height > vh - VIEWPORT_MARGIN) {
        top = top - height;
        originY = "bottom";
      }
    }

    left = Math.min(Math.max(VIEWPORT_MARGIN, left), Math.max(VIEWPORT_MARGIN, vw - width - VIEWPORT_MARGIN));
    top = Math.min(Math.max(VIEWPORT_MARGIN, top), Math.max(VIEWPORT_MARGIN, vh - height - VIEWPORT_MARGIN));
    setPosition({ left, top, origin: `${originY} ${originX}` });
  }, [menu]);

  useEffect(() => {
    if (!position) return;
    const first = actionableIndexes[0];
    if (first !== undefined) {
      itemRefs.current.get(first)?.focus({ preventScroll: true });
    } else {
      surfaceRef.current?.focus({ preventScroll: true });
    }
  }, [position, actionableIndexes]);

  useEffect(() => {
    function handlePointerDown(event: PointerEvent) {
      if (surfaceRef.current?.contains(event.target as Node)) return;
      onClose({ restoreFocus: false });
    }
    function handleDismiss() {
      onClose({ restoreFocus: false });
    }
    function handleScroll(event: Event) {
      if (surfaceRef.current?.contains(event.target as Node)) return;
      onClose({ restoreFocus: false });
    }
    window.addEventListener("pointerdown", handlePointerDown, true);
    window.addEventListener("blur", handleDismiss);
    window.addEventListener("resize", handleDismiss);
    window.addEventListener("scroll", handleScroll, true);
    return () => {
      window.removeEventListener("pointerdown", handlePointerDown, true);
      window.removeEventListener("blur", handleDismiss);
      window.removeEventListener("resize", handleDismiss);
      window.removeEventListener("scroll", handleScroll, true);
    };
  }, [onClose]);

  function focusAt(index: number | undefined) {
    if (index === undefined) return;
    itemRefs.current.get(index)?.focus({ preventScroll: true });
  }

  function currentIndex(): number {
    const active = document.activeElement;
    for (const [index, el] of itemRefs.current.entries()) {
      if (el === active) return index;
    }
    return -1;
  }

  function step(direction: 1 | -1) {
    if (actionableIndexes.length === 0) return;
    const pos = actionableIndexes.indexOf(currentIndex());
    const next =
      pos === -1
        ? direction === 1
          ? 0
          : actionableIndexes.length - 1
        : (pos + direction + actionableIndexes.length) % actionableIndexes.length;
    focusAt(actionableIndexes[next]);
  }

  function activate(entry: MenuItemEntry) {
    if (entry.disabled) return;
    onClose({ restoreFocus: true });
    // Run after focus is restored so an action that moves focus (rename,
    // add section) wins over the restore.
    window.setTimeout(() => {
      void Promise.resolve(entry.onSelect()).catch(() => {});
    }, 0);
  }

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        step(1);
        return;
      case "ArrowUp":
        event.preventDefault();
        step(-1);
        return;
      case "Home":
        event.preventDefault();
        focusAt(actionableIndexes[0]);
        return;
      case "End":
        event.preventDefault();
        focusAt(actionableIndexes[actionableIndexes.length - 1]);
        return;
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        onClose({ restoreFocus: true });
        return;
      case "Tab":
        event.preventDefault();
        onClose({ restoreFocus: true });
        return;
      default:
        break;
    }
    if (event.key.length === 1 && /\S/.test(event.key) && !event.ctrlKey && !event.metaKey) {
      const letter = event.key.toLocaleLowerCase();
      const pos = actionableIndexes.indexOf(currentIndex());
      for (let offset = 1; offset <= actionableIndexes.length; offset += 1) {
        const index = actionableIndexes[(pos + offset) % actionableIndexes.length];
        const entry = menu.items[index] as MenuItemEntry;
        if (entry.label.toLocaleLowerCase().startsWith(letter)) {
          event.preventDefault();
          focusAt(index);
          return;
        }
      }
    }
  }

  return (
    <div
      ref={surfaceRef}
      className="context-menu"
      role="menu"
      aria-label={menu.label}
      tabIndex={-1}
      data-positioned={position ? "true" : undefined}
      style={
        position
          ? { left: position.left, top: position.top, transformOrigin: position.origin }
          : { left: 0, top: 0, visibility: "hidden" }
      }
      onKeyDown={handleKeyDown}
      onContextMenu={(event) => event.preventDefault()}
    >
      {menu.items.map((entry, index) => {
        if (entry.kind === "separator") {
          return <div key={entry.id} role="separator" className="context-menu-separator" />;
        }
        if (entry.kind === "label") {
          return (
            <div key={entry.id} className="context-menu-label" role="presentation">
              {entry.label}
            </div>
          );
        }
        const Icon = entry.icon;
        const hasCheck = entry.checked !== undefined;
        return (
          <button
            key={entry.id}
            ref={(el) => {
              if (el) itemRefs.current.set(index, el);
              else itemRefs.current.delete(index);
            }}
            type="button"
            role={hasCheck ? (entry.radio ? "menuitemradio" : "menuitemcheckbox") : "menuitem"}
            aria-checked={hasCheck ? entry.checked : undefined}
            aria-disabled={entry.disabled ? "true" : undefined}
            aria-keyshortcuts={entry.shortcut ? ariaShortcut(entry.shortcut) : undefined}
            tabIndex={-1}
            className={`context-menu-item${entry.danger ? " context-menu-item--danger" : ""}${entry.description ? " context-menu-item--described" : ""}`}
            onMouseEnter={(event) => {
              if (!entry.disabled) event.currentTarget.focus({ preventScroll: true });
            }}
            onClick={() => activate(entry)}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                activate(entry);
              }
            }}
          >
            <span className="context-menu-icon" aria-hidden="true">
              {hasCheck ? (
                entry.checked ? <Check size={16} aria-hidden="true" /> : null
              ) : Icon ? (
                <Icon size={16} aria-hidden="true" />
              ) : null}
            </span>
            {entry.description ? (
              <span className="context-menu-text">
                <span
                  className="context-menu-label-text cut-text"
                  style={entry.fontFamily ? { fontFamily: entry.fontFamily } : undefined}
                >
                  {entry.label}
                </span>
                <span className="context-menu-description">{entry.description}</span>
              </span>
            ) : (
              <span
                className="context-menu-text cut-text"
                style={entry.fontFamily ? { fontFamily: entry.fontFamily } : undefined}
              >
                {entry.label}
              </span>
            )}
            {entry.shortcut && (
              <kbd className="context-menu-shortcut" aria-hidden="true">
                {formatShortcut(entry.shortcut)}
              </kbd>
            )}
          </button>
        );
      })}
    </div>
  );
}

/**
 * Owns the single app menu. Every right-click in the window lands here: a
 * component that handled it (rows, cards, pane headers) has already called
 * openMenu and prevented the default; text fields get an edit menu; selected
 * text gets Copy; anywhere else the browser menu is suppressed, because
 * Back, Reload and Print mean nothing inside a desktop app.
 */
export function ContextMenuProvider({ children }: { children: ReactNode }) {
  const [menu, setMenu] = useState<MenuState | null>(null);
  const seqRef = useRef(0);
  const menuRef = useRef<MenuState | null>(null);
  menuRef.current = menu;

  const openMenu = useCallback((options: OpenMenuOptions) => {
    seqRef.current += 1;
    const returnFocus =
      options.returnFocus !== undefined
        ? options.returnFocus
        : document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
    setMenu({ ...options, returnFocus, seq: seqRef.current });
  }, []);

  const close = useCallback((opts: { restoreFocus: boolean }) => {
    const current = menuRef.current;
    if (!current) return;
    setMenu(null);
    const { returnFocus } = current;
    if (!opts.restoreFocus || !returnFocus) return;
    if (typeof returnFocus === "function") returnFocus();
    else if (returnFocus.isConnected) returnFocus.focus({ preventScroll: true });
  }, []);

  const closeMenu = useCallback(() => close({ restoreFocus: false }), [close]);

  useEffect(() => {
    function handleContextMenu(event: MouseEvent) {
      if (event.defaultPrevented) return;
      // Developers can still reach the inspector while running `tauri dev`.
      if (import.meta.env.DEV && event.shiftKey) return;
      event.preventDefault();

      const target = event.target instanceof Element ? event.target : null;
      // Shift+F10 / the Menu key report no pointer: anchor to the field instead.
      const fromKeyboard = event.button !== 2 && event.clientX === 0 && event.clientY === 0;
      const bodyEditor = bodyEditorFor(target);
      if (bodyEditor) {
        const dom = bodyEditor.view.dom;
        openMenu({
          label: "Edit",
          ...(fromKeyboard
            ? { anchor: dom, align: "start" as const }
            : { at: { x: event.clientX, y: event.clientY } }),
          items: buildBodyEditMenu(bodyEditor),
          returnFocus: () => bodyEditor.view.focus(),
        });
        return;
      }

      const field = target?.closest("input, textarea");
      if (field && isTextEditable(field)) {
        openMenu({
          label: "Edit",
          ...(fromKeyboard
            ? { anchor: field, align: "start" as const }
            : { at: { x: event.clientX, y: event.clientY } }),
          items: buildTextEditMenu(field),
          returnFocus: field,
        });
        return;
      }

      const selectionText = window.getSelection()?.toString() ?? "";
      if (selectionText.trim() !== "") {
        openMenu({
          label: "Selection",
          at: { x: event.clientX, y: event.clientY },
          items: buildSelectionCopyMenu(selectionText),
        });
      }
    }
    document.addEventListener("contextmenu", handleContextMenu);
    return () => document.removeEventListener("contextmenu", handleContextMenu);
  }, [openMenu]);

  const api = useMemo<ContextMenuApi>(
    () => ({ openMenu, closeMenu, openOwner: menu?.owner ?? null }),
    [openMenu, closeMenu, menu?.owner]
  );

  return (
    <ContextMenuContext.Provider value={api}>
      {children}
      {createPortal(
        <Presence value={menu}>
          {(open) => <MenuSurface key={open.seq} menu={open} onClose={close} />}
        </Presence>,
        document.body
      )}
    </ContextMenuContext.Provider>
  );
}
