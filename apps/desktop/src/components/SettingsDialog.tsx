import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import {
  Check,
  ChevronDown,
  Copy,
  ExternalLink,
  Info,
  Keyboard,
  ListChecks,
  Monitor,
  Moon,
  Network,
  Palette,
  PersonStanding,
  Search,
  Sun,
  UserRound,
  X,
  type LucideIcon,
} from "lucide-react";
import {
  DOCUMENT_FONT_OPTIONS,
  DOCUMENT_TEXT_SIZES,
  INTERFACE_FONT_OPTIONS,
  ZOOM_LEVELS,
  formatZoom,
  type ContrastPreference,
  type DisplayPreferences,
  type MotionPreference,
} from "../preferences";
import { dropletOriginFromEvent, type DropletOrigin } from "../themeTransition";
import type { ThemePreference } from "../theme";
import { weftClient } from "../api/weftClient";
import { openLink } from "../links";
import type { Updates } from "../updates";
import type { LocalProfile, StudyMode } from "../types/ipc";
import { searchShortcuts } from "../shortcutList";
import { useContextMenu } from "./ContextMenu";
import { usePresence } from "./Presence";
import { ShortcutRows, ShortcutsSettings } from "./ShortcutsSettings";
import { WeftMark } from "./WeftMark";

export type SettingsSectionId =
  | "profile"
  | "appearance"
  | "accessibility"
  | "review"
  | "network"
  | "shortcuts"
  | "about";

interface SectionDef {
  id: SettingsSectionId;
  label: string;
  Icon: LucideIcon;
}

// Grouped like the sections people look for together; a hairline separates groups.
const SECTION_GROUPS: SectionDef[][] = [
  [{ id: "profile", label: "Profile", Icon: UserRound }],
  [
    { id: "appearance", label: "Appearance", Icon: Palette },
    { id: "accessibility", label: "Accessibility", Icon: PersonStanding },
  ],
  [
    { id: "review", label: "Review", Icon: ListChecks },
    { id: "network", label: "Local network", Icon: Network },
  ],
  [
    { id: "shortcuts", label: "Keyboard shortcuts", Icon: Keyboard },
    { id: "about", label: "About", Icon: Info },
  ],
];
const SECTIONS = SECTION_GROUPS.flat();

type RowId =
  | "theme"
  | "zoom"
  | "interface-font"
  | "document-font"
  | "document-size"
  | "font-preview"
  | "dyslexia"
  | "motion"
  | "contrast"
  | "relaxed-spacing"
  | "row-actions"
  | "display-name"
  | "actor-id"
  | "study-mode"
  | "listen-endpoint"
  | "lan-sync"
  | "about"
  | "version"
  | "daily-update-check"
  | "license"
  | "font-credits";

interface RowMeta {
  section: SettingsSectionId;
  label: string;
  keywords: string;
  searchable?: boolean;
}

const ROW_META: Record<RowId, RowMeta> = {
  theme: { section: "appearance", label: "Theme", keywords: "dark light system mode colour color" },
  zoom: { section: "appearance", label: "Zoom", keywords: "scale magnify bigger smaller ctrl scroll size" },
  "interface-font": {
    section: "appearance",
    label: "Interface font",
    keywords: "typeface menus sidebar buttons inter atkinson opendyslexic dyslexia",
  },
  "document-font": {
    section: "appearance",
    label: "Document font",
    keywords: "typeface text reading writing serif literata mono monospace opendyslexic dyslexia",
  },
  "document-size": {
    section: "appearance",
    label: "Document text size",
    keywords: "font size larger smaller reading",
  },
  "font-preview": { section: "appearance", label: "Preview", keywords: "", searchable: false },
  dyslexia: {
    section: "accessibility",
    label: "Dyslexia-friendly reading",
    keywords: "opendyslexic font spacing reading aid",
  },
  motion: { section: "accessibility", label: "Motion", keywords: "animation reduce vestibular transitions" },
  contrast: { section: "accessibility", label: "Contrast", keywords: "high increased borders low vision" },
  "relaxed-spacing": {
    section: "accessibility",
    label: "Relaxed reading spacing",
    keywords: "letter word line spacing dyslexia readability",
  },
  "row-actions": {
    section: "accessibility",
    label: "Always show row actions",
    keywords: "three dots more options buttons hover menu",
  },
  "display-name": { section: "profile", label: "Display name", keywords: "name profile identity collaborators" },
  "actor-id": { section: "profile", label: "Actor ID", keywords: "identity hash device" },
  "study-mode": {
    section: "review",
    label: "Study mode",
    keywords: "review silentmerge digest provenance markers",
  },
  "listen-endpoint": {
    section: "network",
    label: "LAN listen endpoint",
    keywords: "address ip port copy sync peers",
  },
  "lan-sync": { section: "network", label: "LAN Sync", keywords: "share peers catalog mdns" },
  about: { section: "about", label: "Weft", keywords: "about local-first offline lan live sharing" },
  version: { section: "about", label: "Desktop version", keywords: "release update number new" },
  "daily-update-check": {
    section: "about",
    label: "Look for updates daily",
    keywords: "update automatic new version release github internet",
  },
  license: { section: "about", label: "License", keywords: "copyright polyform noncommercial terms" },
  "font-credits": {
    section: "about",
    label: "Bundled fonts",
    keywords: "license ofl credits inter literata atkinson opendyslexic",
  },
};

/** Keyboard shortcuts are a page of their own (ShortcutsSettings.tsx), not rows. */
const SECTION_LAYOUT: Record<
  Exclude<SettingsSectionId, "shortcuts">,
  Array<{ title: string; rows: RowId[] }>
> = {
  profile: [{ title: "Profile", rows: ["display-name", "actor-id"] }],
  appearance: [
    { title: "General", rows: ["theme", "zoom"] },
    {
      title: "Fonts",
      rows: ["interface-font", "document-font", "document-size", "font-preview"],
    },
  ],
  accessibility: [
    {
      title: "Accessibility",
      rows: ["dyslexia", "motion", "contrast", "relaxed-spacing", "row-actions"],
    },
  ],
  review: [{ title: "Review", rows: ["study-mode"] }],
  network: [{ title: "Local network", rows: ["listen-endpoint", "lan-sync"] }],
  about: [
    { title: "About", rows: ["about", "version", "daily-update-check", "license"] },
    { title: "Bundled fonts", rows: ["font-credits"] },
  ],
};

function matchesQuery(id: RowId, query: string): boolean {
  const meta = ROW_META[id];
  if (meta.searchable === false) return false;
  const section = SECTIONS.find((s) => s.id === meta.section)?.label ?? "";
  const haystack = `${meta.label} ${meta.keywords} ${section}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((term) => haystack.includes(term));
}

const THEME_OPTIONS: Array<{ value: ThemePreference; label: string; Icon: LucideIcon }> = [
  { value: "system", label: "System theme", Icon: Monitor },
  { value: "light", label: "Light theme", Icon: Sun },
  { value: "dark", label: "Dark theme", Icon: Moon },
];

const MOTION_OPTIONS: Array<SelectOption<MotionPreference>> = [
  { value: "system", label: "System" },
  { value: "reduce", label: "Reduced" },
  { value: "full", label: "Full" },
];

const CONTRAST_OPTIONS: Array<SelectOption<ContrastPreference>> = [
  { value: "system", label: "System" },
  { value: "standard", label: "Standard" },
  { value: "more", label: "Increased" },
];

const LICENSE_URL = "https://polyformproject.org/licenses/noncommercial/1.0.0";

interface FontCredit {
  name: string;
  authors: string;
  family: string;
  /** Its folder under `public/fonts`, which holds the license beside the files. */
  folder: string;
}

const FONT_CREDITS: FontCredit[] = [
  {
    name: "Inter",
    authors: "The Inter Project Authors",
    family: "var(--family-inter)",
    folder: "inter",
  },
  {
    name: "Literata",
    authors: "The Literata Project Authors",
    family: "var(--family-literata)",
    folder: "literata",
  },
  {
    name: "Atkinson Hyperlegible Next",
    authors: "The Atkinson Hyperlegible Next Project Authors",
    family: "var(--family-atkinson)",
    folder: "atkinson-hyperlegible-next",
  },
  {
    name: "OpenDyslexic",
    authors: "Abbie Gonzalez",
    family: "var(--family-opendyslexic)",
    folder: "opendyslexic",
  },
];

interface SelectOption<T> {
  value: T;
  label: string;
  fontFamily?: string;
}

function SettingsSelect<T extends string | number>({
  id,
  label,
  value,
  options,
  onChange,
}: {
  id: string;
  label: string;
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
}) {
  const { openMenu, openOwner } = useContextMenu();
  const owner = `settings:${id}`;
  const current = options.find((option) => option.value === value) ?? options[0];

  function open(event: ReactMouseEvent<HTMLButtonElement>) {
    const trigger = event.currentTarget;
    openMenu({
      label,
      anchor: trigger,
      align: "end",
      owner,
      returnFocus: trigger,
      items: options.map((option) => ({
        id: String(option.value),
        label: option.label,
        fontFamily: option.fontFamily,
        radio: true,
        checked: option.value === value,
        onSelect: () => onChange(option.value),
      })),
    });
  }

  return (
    <button
      type="button"
      className="settings-select"
      aria-haspopup="menu"
      aria-expanded={openOwner === owner}
      aria-label={`${label}: ${current.label}`}
      onClick={open}
    >
      <span
        className="settings-select-value cut-text"
        style={current.fontFamily ? { fontFamily: current.fontFamily } : undefined}
      >
        {current.label}
      </span>
      <ChevronDown size={14} aria-hidden="true" />
    </button>
  );
}

function SettingsSwitch({
  id,
  checked,
  described = false,
  onChange,
}: {
  id: string;
  checked: boolean;
  /** The row has a description to read out with it. */
  described?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="settings-switch"
      aria-checked={checked}
      aria-labelledby={`setting-${id}-label`}
      aria-describedby={described ? `setting-${id}-desc` : undefined}
      onClick={() => onChange(!checked)}
    >
      <span className="settings-switch-thumb" aria-hidden="true" />
    </button>
  );
}

/** One button: it looks for an update, or offers the one there is. */
function UpdateCheck({ updates, onUpdate }: { updates: Updates; onUpdate: () => void }) {
  if (updates.version) {
    return (
      <button type="button" className="btn btn-sm" aria-haspopup="dialog" onClick={onUpdate}>
        Update to {updates.version}
      </button>
    );
  }
  const checking = updates.status === "checking";
  return (
    <button type="button" className="btn btn-sm" disabled={checking} onClick={updates.check}>
      {checking ? "Looking…" : "Look for updates"}
    </button>
  );
}

function SettingRow({
  id,
  label,
  description,
  labelFor,
  stacked = false,
  children,
}: {
  id: string;
  label: string;
  description?: ReactNode;
  labelFor?: string;
  stacked?: boolean;
  children?: ReactNode;
}) {
  return (
    <div className={`settings-row${stacked ? " settings-row--stacked" : ""}`} data-setting={id}>
      <div className="settings-row-text">
        {labelFor ? (
          <label id={`setting-${id}-label`} htmlFor={labelFor} className="settings-row-label">
            {label}
          </label>
        ) : (
          <span id={`setting-${id}-label`} className="settings-row-label">
            {label}
          </span>
        )}
        {description && (
          <p id={`setting-${id}-desc`} className="settings-row-desc">
            {description}
          </p>
        )}
      </div>
      {children !== undefined && <div className="settings-row-control">{children}</div>}
    </div>
  );
}

/** A bundled font, with the license it came with a press away. */
function FontCreditItem({ font }: { font: FontCredit }) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState<string | null>(null);
  const textId = `font-license-${font.folder}`;

  async function toggle() {
    setOpen(!open);
    if (open || text !== null) return;
    try {
      const response = await fetch(`/fonts/${font.folder}/OFL.txt`);
      if (!response.ok) throw new Error(response.statusText);
      setText(await response.text());
    } catch {
      setText("Could not read this license. It is also at https://openfontlicense.org.");
    }
  }

  return (
    <li>
      <div className="settings-credits-row">
        <span className="settings-credits-name" style={{ fontFamily: font.family }}>
          {font.name}
        </span>
        <span className="settings-credits-meta">
          {font.authors} ·{" "}
          <button
            type="button"
            className="settings-link"
            aria-label={`SIL Open Font License 1.1 for ${font.name}`}
            aria-expanded={open}
            aria-controls={open && text !== null ? textId : undefined}
            onClick={() => void toggle()}
          >
            SIL Open Font License 1.1
          </button>
        </span>
      </div>
      {open && text !== null && (
        <pre
          id={textId}
          className="settings-license"
          role="region"
          aria-label={`License of ${font.name}`}
          tabIndex={0}
        >
          {text}
        </pre>
      )}
    </li>
  );
}

/** Which page to show. A new object goes to its page again, whatever is shown now. */
export interface SettingsPage {
  section: SettingsSectionId;
}

export interface SettingsDialogProps {
  page: SettingsPage;
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
  themePreference: ThemePreference;
  onChangeTheme: (preference: ThemePreference, origin: DropletOrigin | null) => void;
  preferences: DisplayPreferences;
  onChangePreferences: (patch: Partial<DisplayPreferences>) => void;
  studyMode: StudyMode;
  onChangeStudyMode: (mode: StudyMode) => Promise<void>;
  localProfile: LocalProfile | null;
  onUpdateDisplayName: (displayName: string) => Promise<void>;
  /** Null until something has been shared. */
  localListenAddr: string | null;
  onOpenLanSync: () => void;
  updates: Updates;
  onUpdate: () => void;
}

export function SettingsDialog({
  page,
  onClose,
  returnFocusTo,
  themePreference,
  onChangeTheme,
  preferences,
  onChangePreferences,
  studyMode,
  onChangeStudyMode,
  localProfile,
  onUpdateDisplayName,
  localListenAddr,
  onOpenLanSync,
  updates,
  onUpdate,
}: SettingsDialogProps) {
  const [section, setSection] = useState<SettingsSectionId>(page.section);
  const [query, setQuery] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);
  const shortcutSearchRef = useRef<HTMLInputElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  // A click outside an open dropdown only closes the dropdown, not Settings.
  const { openOwner } = useContextMenu();
  const openOwnerRef = useRef(openOwner);
  openOwnerRef.current = openOwner;
  const menuOpenAtPointerDownRef = useRef(false);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const present = usePresence();

  const [nameDraft, setNameDraft] = useState(localProfile?.display_name ?? "");
  const [nameStatus, setNameStatus] = useState<string | null>(null);
  const [nameError, setNameError] = useState<string | null>(null);
  const [savingName, setSavingName] = useState(false);
  const [switchingMode, setSwitchingMode] = useState(false);
  const [copiedAddr, setCopiedAddr] = useState(false);
  const [appVersion, setAppVersion] = useState("");

  useEffect(() => {
    setNameDraft(localProfile?.display_name ?? "");
  }, [localProfile?.display_name]);

  useEffect(() => {
    let current = true;
    void weftClient
      .getAppVersion()
      .then((version) => version ?? "Browser preview")
      .catch(() => "Unknown")
      .then((version) => {
        if (current) setAppVersion(version);
      });
    return () => {
      current = false;
    };
  }, []);

  useEffect(() => {
    if (!present) return;
    const previousFocus =
      returnFocusTo ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.stopPropagation();
      // Escape in a filled search box clears it first, like every search field.
      if (document.activeElement === searchRef.current && searchRef.current?.value) {
        setQuery("");
        return;
      }
      onCloseRef.current();
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      if (previousFocus?.isConnected) previousFocus.focus({ preventScroll: true });
    };
  }, [returnFocusTo, present]);

  const [shownPage, setShownPage] = useState(page);
  if (shownPage !== page) {
    setShownPage(page);
    setSection(page.section);
    setQuery("");
  }
  // After the effect above, which notes where the focus was.
  useEffect(() => {
    if (!present) return;
    const field = page.section === "shortcuts" ? shortcutSearchRef : searchRef;
    field.current?.focus({ preventScroll: true });
  }, [page, present]);

  useEffect(() => {
    contentRef.current?.scrollTo?.({ top: 0 });
  }, [section, query]);

  async function handleSaveName(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = nameDraft.trim();
    if (!trimmed) {
      setNameError("Display name cannot be blank.");
      setNameStatus(null);
      return;
    }
    setSavingName(true);
    setNameError(null);
    setNameStatus(null);
    try {
      await onUpdateDisplayName(trimmed);
      setNameStatus("Saved");
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : "Failed to update display name.";
      setNameError(msg);
    } finally {
      setSavingName(false);
    }
  }

  async function handleStudyModeSelect(mode: StudyMode) {
    if (mode === studyMode || switchingMode) return;
    setSwitchingMode(true);
    try {
      await onChangeStudyMode(mode);
    } finally {
      setSwitchingMode(false);
    }
  }

  async function handleCopyAddr() {
    if (!localListenAddr) return;
    try {
      await navigator.clipboard.writeText(localListenAddr);
      setCopiedAddr(true);
      window.setTimeout(() => setCopiedAddr(false), 1600);
    } catch {
      setCopiedAddr(false);
    }
  }

  const dyslexiaOn =
    preferences.interfaceFont === "opendyslexic" &&
    (preferences.documentFont === "opendyslexic" || preferences.documentFont === "interface");

  function renderRow(id: RowId): ReactNode {
    const meta = ROW_META[id];
    switch (id) {
      case "theme":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <div className="settings-theme-switch" role="group" aria-label="Theme">
              {THEME_OPTIONS.map(({ value, label, Icon }) => (
                <button
                  key={value}
                  type="button"
                  className="settings-theme-btn"
                  aria-label={label}
                  data-tooltip={label}
                  aria-pressed={themePreference === value}
                  onClick={(event) => onChangeTheme(value, dropletOriginFromEvent(event))}
                >
                  <Icon size={16} aria-hidden="true" />
                </button>
              ))}
            </div>
          </SettingRow>
        );
      case "zoom":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Zoom"
              value={preferences.zoom}
              options={ZOOM_LEVELS.map((level) => ({
                value: level,
                label: level === 1 ? "100% (default)" : formatZoom(level),
              }))}
              onChange={(zoom) => onChangePreferences({ zoom })}
            />
          </SettingRow>
        );
      case "interface-font":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Interface font"
              value={preferences.interfaceFont}
              options={INTERFACE_FONT_OPTIONS.map((o) => ({ ...o, fontFamily: o.family }))}
              onChange={(interfaceFont) => onChangePreferences({ interfaceFont })}
            />
          </SettingRow>
        );
      case "document-font":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Document font"
              value={preferences.documentFont}
              options={DOCUMENT_FONT_OPTIONS.map((o) => ({ ...o, fontFamily: o.family }))}
              onChange={(documentFont) => onChangePreferences({ documentFont })}
            />
          </SettingRow>
        );
      case "document-size":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Document text size"
              value={preferences.documentTextSize}
              options={DOCUMENT_TEXT_SIZES.map((size) => ({
                value: size,
                label: size === 15 ? "15 px (default)" : `${size} px`,
              }))}
              onChange={(documentTextSize) => onChangePreferences({ documentTextSize })}
            />
          </SettingRow>
        );
      case "font-preview":
        return (
          <div key={id} className="settings-font-preview" aria-hidden="true">
            <span className="settings-font-preview-ui">Outline · 3 sections changed</span>
            <span className="settings-font-preview-title">Offline-first architecture</span>
            <span className="settings-font-preview-body">
              Each document persists on its own, so syncing one never blocks writing in another.
            </span>
          </div>
        );
      case "dyslexia":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="OpenDyslexic everywhere, with relaxed spacing"
          >
            <SettingsSwitch
              id={id}
              described
              checked={dyslexiaOn}
              onChange={(on) =>
                onChangePreferences(
                  on
                    ? { interfaceFont: "opendyslexic", documentFont: "interface", relaxedSpacing: true }
                    : { interfaceFont: "system", documentFont: "interface", relaxedSpacing: false }
                )
              }
            />
          </SettingRow>
        );
      case "motion":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Motion"
              value={preferences.motion}
              options={MOTION_OPTIONS}
              onChange={(motion) => onChangePreferences({ motion })}
            />
          </SettingRow>
        );
      case "contrast":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSelect
              id={id}
              label="Contrast"
              value={preferences.contrast}
              options={CONTRAST_OPTIONS}
              onChange={(contrast) => onChangePreferences({ contrast })}
            />
          </SettingRow>
        );
      case "relaxed-spacing":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <SettingsSwitch
              id={id}
              checked={preferences.relaxedSpacing}
              onChange={(relaxedSpacing) => onChangePreferences({ relaxedSpacing })}
            />
          </SettingRow>
        );
      case "row-actions":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Keep the ⋯ button in sight, not only on hover"
          >
            <SettingsSwitch
              id={id}
              described
              checked={preferences.rowActions === "always"}
              onChange={(always) => onChangePreferences({ rowActions: always ? "always" : "hover" })}
            />
          </SettingRow>
        );
      case "display-name":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            labelFor="settings-display-name"
            description="Collaborators see it next to your changes"
            stacked
          >
            <form className="settings-inline-form" onSubmit={handleSaveName}>
              <input
                id="settings-display-name"
                type="text"
                className="field-input"
                value={nameDraft}
                autoComplete="off"
                onChange={(e) => {
                  setNameDraft(e.target.value);
                  setNameStatus(null);
                  setNameError(null);
                }}
                disabled={savingName}
              />
              <button type="submit" className="btn" disabled={savingName}>
                {savingName ? "Saving…" : "Save name"}
              </button>
              {nameError && (
                <span className="inline-feedback-err" role="alert">
                  {nameError}
                </span>
              )}
              {nameStatus && (
                <span className="inline-feedback-ok" role="status">
                  <Check size={14} aria-hidden="true" />
                  {nameStatus}
                </span>
              )}
            </form>
          </SettingRow>
        );
      case "actor-id":
        return localProfile ? (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Marks the edits made on this device"
          >
            <code className="settings-code mono-tabular">
              {localProfile.actor_id_hex.slice(0, 12)}
            </code>
          </SettingRow>
        ) : null;
      case "study-mode":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              studyMode === "Review"
                ? "Shows the review digest and the change markers in the outline"
                : "Hides the review digest and change markers. Editing and sync stay the same"
            }
          >
            <div className="segmented-control" role="radiogroup" aria-label="Study mode">
              {(["Review", "SilentMerge"] as StudyMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  role="radio"
                  aria-checked={studyMode === mode}
                  className="segmented-btn"
                  disabled={switchingMode}
                  onClick={() => void handleStudyModeSelect(mode)}
                >
                  {mode}
                </button>
              ))}
            </div>
          </SettingRow>
        );
      case "listen-endpoint":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              localListenAddr
                ? "Peers connect to this address"
                : "Opens when you first share a document"
            }
          >
            {localListenAddr && (
              <div className="settings-endpoint">
                <code className="settings-code mono-tabular">{localListenAddr}</code>
                <button
                  type="button"
                  className="btn btn-sm"
                  aria-label="Copy listen address"
                  onClick={() => void handleCopyAddr()}
                >
                  {copiedAddr ? (
                    <>
                      <Check size={14} aria-hidden="true" />
                      <span>Copied</span>
                    </>
                  ) : (
                    <>
                      <Copy size={14} aria-hidden="true" />
                      <span>Copy</span>
                    </>
                  )}
                </button>
              </div>
            )}
          </SettingRow>
        );
      case "lan-sync":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <button type="button" className="btn" onClick={onOpenLanSync}>
              Open LAN Sync…
            </button>
          </SettingRow>
        );
      case "about":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="A local-first app for writing and reviewing structured documents together. Your documents are saved on this computer and work offline. Sharing is up to you, one document at a time: LAN Sync on your local network, or live editing, which also works over the internet."
          >
            <WeftMark size={48} />
          </SettingRow>
        );
      case "version":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              updates.way !== "none" && (
                <span role="status">
                  {updates.status === "current" ? "This is the newest version." : updates.error}
                </span>
              )
            }
          >
            <span className="settings-value tabular-nums">{appVersion}</span>
            {updates.way !== "none" && <UpdateCheck updates={updates} onUpdate={onUpdate} />}
          </SettingRow>
        );
      case "daily-update-check":
        // A Weft that was not installed cannot be updated.
        if (updates.way === "none") return null;
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Asks GitHub. Nothing is downloaded until you say so."
          >
            <SettingsSwitch
              id={id}
              described
              checked={preferences.dailyUpdateCheck}
              onChange={(dailyUpdateCheck) => onChangePreferences({ dailyUpdateCheck })}
            />
          </SettingRow>
        );
      case "license":
        return (
          <SettingRow key={id} id={id} label={meta.label}>
            <button
              type="button"
              className="settings-link settings-value"
              onClick={() => void openLink(LICENSE_URL)}
            >
              PolyForm Noncommercial 1.0.0
              <ExternalLink size={14} aria-hidden="true" />
              <span className="sr-only">, opens in your browser</span>
            </button>
          </SettingRow>
        );
      case "font-credits":
        return (
          <ul key={id} className="settings-credits">
            {FONT_CREDITS.map((font) => (
              <FontCreditItem key={font.name} font={font} />
            ))}
          </ul>
        );
      default:
        return null;
    }
  }

  const trimmedQuery = query.trim();
  let content: ReactNode;
  if (trimmedQuery) {
    const groups = SECTIONS.map(({ id, label }) => {
      if (id === "shortcuts") {
        const items = searchShortcuts(trimmedQuery).flatMap((group) => group.items);
        return { id, label, rows: items.length > 0 ? <ShortcutRows items={items} /> : null };
      }
      const rows = SECTION_LAYOUT[id]
        .flatMap((group) => group.rows)
        .filter((row) => matchesQuery(row, trimmedQuery));
      return { id, label, rows: rows.length > 0 ? rows.map(renderRow) : null };
    }).filter((group) => group.rows !== null);
    content =
      groups.length === 0 ? (
        <p className="settings-empty">No settings match &ldquo;{trimmedQuery}&rdquo;</p>
      ) : (
        groups.map(({ id, label, rows }) => (
          <section key={id} className="settings-group" aria-label={label}>
            <h3 className="settings-group-title">{label}</h3>
            {rows}
          </section>
        ))
      );
  } else if (section === "shortcuts") {
    content = <ShortcutsSettings searchRef={shortcutSearchRef} />;
  } else {
    content = SECTION_LAYOUT[section].map((group) => (
      <section key={group.title} className="settings-group" aria-label={group.title}>
        <h3 className="settings-group-title">{group.title}</h3>
        {group.rows.map(renderRow)}
      </section>
    ));
  }

  return (
    <div
      className="modal-backdrop settings-backdrop"
      onPointerDownCapture={() => {
        menuOpenAtPointerDownRef.current = openOwnerRef.current !== null;
      }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !menuOpenAtPointerDownRef.current) onClose();
      }}
    >
      <div
        className="settings-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-dialog-title"
      >
        <header className="settings-header">
          <h2 id="settings-dialog-title" className="settings-title">
            Settings
          </h2>
          <button
            type="button"
            className="icon-btn icon-btn--square"
            aria-label="Close settings"
            data-tooltip="Close"
            onClick={onClose}
          >
            <X size={18} aria-hidden="true" />
          </button>
        </header>

        <div className="settings-body">
          <nav className="settings-nav" aria-label="Settings sections">
            <div className="settings-search">
              <Search size={16} aria-hidden="true" />
              <input
                ref={searchRef}
                type="search"
                aria-label="Search settings"
                placeholder="Search"
                autoComplete="off"
                spellCheck={false}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            {SECTION_GROUPS.map((group, index) => (
              <ul key={index} className="settings-nav-group">
                {group.map(({ id, label, Icon }) => (
                  <li key={id}>
                    <button
                      type="button"
                      className="settings-nav-item"
                      aria-current={!trimmedQuery && section === id ? "page" : undefined}
                      onClick={() => {
                        setQuery("");
                        setSection(id);
                      }}
                    >
                      <Icon size={16} aria-hidden="true" />
                      <span>{label}</span>
                    </button>
                  </li>
                ))}
              </ul>
            ))}
          </nav>

          <div ref={contentRef} className="settings-content" aria-live="off">
            {content}
          </div>
        </div>
      </div>
    </div>
  );
}
