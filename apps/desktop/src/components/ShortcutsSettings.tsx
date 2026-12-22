import { Fragment, useId, useState, type RefObject } from "react";
import { ChevronDown, Keyboard, Search } from "lucide-react";
import { formatShortcut } from "./ContextMenu";
import { Keycaps } from "./Keycaps";
import {
  RECOMMENDED_SHORTCUTS,
  SHORTCUT_GROUPS,
  describePress,
  searchShortcuts,
  shortcutsFor,
  type ShortcutGroup,
  type ShortcutItem,
} from "../shortcutList";

/** Shortcuts as rows: what each does, and its keys. */
export function ShortcutRows({ items }: { items: ShortcutItem[] }) {
  return (
    <dl className="shortcut-rows">
      {items.map(({ id, label, keys, join = "or" }) => (
        <div key={id} className="shortcut-row">
          <dt>{label}</dt>
          <dd>
            {keys.map((combo, index) => (
              <Fragment key={combo}>
                {index > 0 && join && <span className="shortcut-join">{join}</span>}
                <Keycaps keys={combo} />
              </Fragment>
            ))}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Groups({ groups }: { groups: ShortcutGroup[] }) {
  return groups.map((group) => (
    <section key={group.title} className="settings-group" aria-label={group.title}>
      <h3 className="settings-group-title">{group.title}</h3>
      <ShortcutRows items={group.items} />
    </section>
  ));
}

/**
 * Settings, Keyboard shortcuts: a few to start with, then all of them, found by
 * name or, with the keyboard button, by pressing the keys.
 */
export function ShortcutsSettings({ searchRef }: { searchRef: RefObject<HTMLInputElement | null> }) {
  const [query, setQuery] = useState("");
  const [listening, setListening] = useState(false);
  const [pressed, setPressed] = useState<{ keys: string; groups: ShortcutGroup[] } | null>(null);
  const [showAll, setShowAll] = useState(true);
  const allId = useId();

  const found = listening ? (pressed?.groups ?? null) : query.trim() ? searchShortcuts(query) : null;
  const count = found?.reduce((sum, group) => sum + group.items.length, 0) ?? 0;

  function listen(on: boolean) {
    setListening(on);
    setPressed(null);
    setQuery("");
    searchRef.current?.focus({ preventScroll: true });
  }

  return (
    <>
      <div className="shortcut-search">
        <div className="settings-search">
          <Search size={16} aria-hidden="true" />
          <input
            ref={searchRef}
            type="search"
            aria-label={listening ? "Press the keys to look for" : "Search shortcuts"}
            placeholder={listening ? "Press the keys to look for" : "Search shortcuts"}
            autoComplete="off"
            spellCheck={false}
            readOnly={listening}
            value={listening ? (pressed ? formatShortcut(pressed.keys) : "") : query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              const plain = !event.ctrlKey && !event.altKey && !event.metaKey;
              if (event.key === "Escape" && plain && (listening || query)) {
                // Undoes one thing at a time before it closes Settings.
                event.preventDefault();
                event.stopPropagation();
                if (listening) listen(false);
                else setQuery("");
                return;
              }
              // Tab still leaves the field.
              if (!listening || (event.key === "Tab" && plain)) return;
              // Looked up, not run.
              event.preventDefault();
              event.stopPropagation();
              const keys = describePress(event.nativeEvent);
              if (keys) setPressed({ keys, groups: shortcutsFor(event.nativeEvent) });
            }}
            onBlur={() => listening && setListening(false)}
          />
        </div>
        <button
          type="button"
          className="icon-btn icon-btn--square"
          aria-label="Search by pressing keys"
          aria-pressed={listening}
          data-tooltip="Search by pressing keys"
          // Keeps the focus in the field, which would stop listening without it.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => listen(!listening)}
        >
          <Keyboard size={18} aria-hidden="true" />
        </button>
        <span className="sr-only" role="status">
          {found ? `${count} ${count === 1 ? "shortcut" : "shortcuts"} found` : ""}
        </span>
      </div>

      {found ? (
        count > 0 ? (
          <Groups groups={found} />
        ) : (
          <p className="settings-empty">
            {listening && pressed ? (
              <>
                Nothing uses <Keycaps keys={pressed.keys} />
              </>
            ) : (
              <>No shortcuts match &ldquo;{query.trim()}&rdquo;</>
            )}
          </p>
        )
      ) : (
        <>
          <section className="settings-group" aria-label="Recommended">
            <h3 className="settings-group-title">Recommended</h3>
            <ShortcutRows items={RECOMMENDED_SHORTCUTS} />
          </section>
          <button
            type="button"
            className="shortcut-all"
            aria-expanded={showAll}
            aria-controls={allId}
            onClick={() => setShowAll((shown) => !shown)}
          >
            <ChevronDown size={16} aria-hidden="true" />
            All shortcuts
          </button>
          <div id={allId} hidden={!showAll}>
            <Groups groups={SHORTCUT_GROUPS} />
          </div>
        </>
      )}
    </>
  );
}
