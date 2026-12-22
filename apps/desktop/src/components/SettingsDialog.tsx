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
  type ResolvedPreferences,
} from "../preferences";
import { dropletOriginFromEvent, type DropletOrigin } from "../themeTransition";
import type { ResolvedTheme, ThemePreference } from "../theme";
import type { LocalProfile, StudyMode } from "../types/ipc";
import { formatShortcut, isMacPlatform, useContextMenu } from "./ContextMenu";
import {
  BACK_SHORTCUT,
  CLOSE_PANE_SHORTCUT,
  DIGEST_SHORTCUT,
  FORWARD_SHORTCUT,
  REOPEN_PANE_SHORTCUT,
  SIDEBAR_SHORTCUT,
  SPLIT_DOWN_SHORTCUT,
  SPLIT_RIGHT_SHORTCUT,
} from "../shortcuts";
import { usePresence } from "./Presence";

export type SettingsSectionId =
  | "appearance"
  | "accessibility"
  | "profile"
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
  [
    { id: "appearance", label: "Appearance", Icon: Palette },
    { id: "accessibility", label: "Accessibility", Icon: PersonStanding },
  ],
  [
    { id: "profile", label: "Profile", Icon: UserRound },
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
  | "shortcuts"
  | "about"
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
  shortcuts: {
    section: "shortcuts",
    label: "Keyboard shortcuts",
    keywords: "keys hotkeys zoom settings menu split view pane",
  },
  about: { section: "about", label: "Weft", keywords: "version about offline" },
  "font-credits": {
    section: "about",
    label: "Bundled fonts",
    keywords: "license ofl credits inter literata atkinson opendyslexic",
  },
};

const SECTION_LAYOUT: Record<SettingsSectionId, Array<{ title: string; rows: RowId[] }>> = {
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
  profile: [{ title: "Profile", rows: ["display-name", "actor-id"] }],
  review: [{ title: "Review", rows: ["study-mode"] }],
  network: [{ title: "Local network", rows: ["listen-endpoint", "lan-sync"] }],
  shortcuts: [{ title: "Keyboard shortcuts", rows: ["shortcuts"] }],
  about: [
    { title: "About", rows: ["about"] },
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

const MOTION_OPTIONS: Array<{ value: MotionPreference; label: string; description: string }> = [
  { value: "system", label: "System", description: "Follow the operating system setting" },
  { value: "reduce", label: "Reduced", description: "No movement; changes appear at once" },
  { value: "full", label: "Full", description: "All transitions, even if the system reduces motion" },
];

const CONTRAST_OPTIONS: Array<{ value: ContrastPreference; label: string; description: string }> = [
  { value: "system", label: "System", description: "Follow the operating system setting" },
  { value: "standard", label: "Standard", description: "Soft hairlines and secondary text" },
  { value: "more", label: "Increased", description: "Darker text, stronger borders and focus" },
];

const FONT_CREDITS = [
  { name: "Inter", authors: "The Inter Project Authors", family: "var(--family-inter)" },
  { name: "Literata", authors: "The Literata Project Authors", family: "var(--family-literata)" },
  {
    name: "Atkinson Hyperlegible Next",
    authors: "The Atkinson Hyperlegible Next Project Authors",
    family: "var(--family-atkinson)",
  },
  { name: "OpenDyslexic", authors: "Abbie Gonzalez", family: "var(--family-opendyslexic)" },
];

interface SelectOption<T> {
  value: T;
  label: string;
  description?: string;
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
        description: option.description,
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
  onChange,
}: {
  id: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="settings-switch"
      aria-checked={checked}
      aria-labelledby={`setting-${id}-label`}
      aria-describedby={`setting-${id}-desc`}
      onClick={() => onChange(!checked)}
    >
      <span className="settings-switch-thumb" aria-hidden="true" />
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

function Keys({ combo }: { combo: string }) {
  return <kbd className="settings-kbd">{combo}</kbd>;
}

export interface SettingsDialogProps {
  onClose: () => void;
  returnFocusTo?: HTMLElement | null;
  themePreference: ThemePreference;
  resolvedTheme: ResolvedTheme;
  onChangeTheme: (preference: ThemePreference, origin: DropletOrigin | null) => void;
  preferences: DisplayPreferences;
  resolvedPreferences: ResolvedPreferences;
  onChangePreferences: (patch: Partial<DisplayPreferences>) => void;
  studyMode: StudyMode;
  onChangeStudyMode: (mode: StudyMode) => Promise<void>;
  localProfile: LocalProfile | null;
  onUpdateDisplayName: (displayName: string) => Promise<void>;
  localListenAddr: string;
  onOpenLanSync: () => void;
}

export function SettingsDialog({
  onClose,
  returnFocusTo,
  themePreference,
  resolvedTheme,
  onChangeTheme,
  preferences,
  resolvedPreferences,
  onChangePreferences,
  studyMode,
  onChangeStudyMode,
  localProfile,
  onUpdateDisplayName,
  localListenAddr,
  onOpenLanSync,
}: SettingsDialogProps) {
  const [section, setSection] = useState<SettingsSectionId>("appearance");
  const [query, setQuery] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);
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

  useEffect(() => {
    setNameDraft(localProfile?.display_name ?? "");
  }, [localProfile?.display_name]);

  useEffect(() => {
    if (!present) return;
    const previousFocus =
      returnFocusTo ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    searchRef.current?.focus({ preventScroll: true });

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
    try {
      await navigator.clipboard.writeText(localListenAddr);
      setCopiedAddr(true);
      window.setTimeout(() => setCopiedAddr(false), 1600);
    } catch {
      setCopiedAddr(false);
    }
  }

  const mod = isMacPlatform() ? "⌘" : "Ctrl";
  const dyslexiaOn =
    preferences.interfaceFont === "opendyslexic" &&
    (preferences.documentFont === "opendyslexic" || preferences.documentFont === "interface");

  function renderRow(id: RowId): ReactNode {
    const meta = ROW_META[id];
    switch (id) {
      case "theme":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              themePreference === "system"
                ? `Following your system, currently ${resolvedTheme}`
                : undefined
            }
          >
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              <>
                Or hold <Keys combo={mod} /> and scroll. <Keys combo={formatShortcut("mod+=")} />{" "}
                and <Keys combo={formatShortcut("mod+-")} /> step it,{" "}
                <Keys combo={formatShortcut("mod+0")} /> resets.
              </>
            }
          >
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Sidebar, menus, buttons, dialogs and the review digest"
          >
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Section titles and text you write, rationale notes and change excerpts"
          >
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
          <SettingRow key={id} id={id} label={meta.label} description="Section text in the editor">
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
            description="OpenDyslexic for the interface and documents, with relaxed spacing"
          >
            <SettingsSwitch
              id={id}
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              preferences.motion === "system"
                ? `Your system ${resolvedPreferences.systemMotionReduced ? "reduces" : "allows"} motion`
                : "Transitions, menus and the theme change"
            }
          >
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description={
              preferences.contrast === "system"
                ? `Your system uses ${resolvedPreferences.systemContrastMore ? "increased" : "standard"} contrast`
                : "Text, borders and focus rings"
            }
          >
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
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Wider letter, word and line spacing in document text"
          >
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
            description="Keep the ⋯ button visible on every document and outline row instead of only on hover"
          >
            <SettingsSwitch
              id={id}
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
            description="Marks your edits in documents created on this device"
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
                ? "Shows the review digest and outline change markers"
                : "Hides the review digest and change markers. Editing and sync stay identical"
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
            description="Peers connect to this address to sync shared documents"
          >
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
          </SettingRow>
        );
      case "lan-sync":
        return (
          <SettingRow
            key={id}
            id={id}
            label={meta.label}
            description="Choose shared documents, find peers and fetch their catalogs"
          >
            <button type="button" className="btn" onClick={onOpenLanSync}>
              Open LAN Sync…
            </button>
          </SettingRow>
        );
      case "shortcuts":
        return (
          <dl key={id} className="settings-shortcuts">
            {[
              ["Open settings", <Keys key="k" combo={formatShortcut("mod+,")} />],
              ["Collapse or expand the sidebar", <Keys key="k" combo={formatShortcut(SIDEBAR_SHORTCUT)} />],
              ["Show or hide the review digest", <Keys key="k" combo={formatShortcut(DIGEST_SHORTCUT)} />],
              [
                "Back and forward",
                <span key="k">
                  <Keys combo={formatShortcut(BACK_SHORTCUT)} /> <Keys combo={formatShortcut(FORWARD_SHORTCUT)} />
                </span>,
              ],
              ["Split right", <Keys key="k" combo={formatShortcut(SPLIT_RIGHT_SHORTCUT)} />],
              ["Split down", <Keys key="k" combo={formatShortcut(SPLIT_DOWN_SHORTCUT)} />],
              [
                "Go to a pane",
                <span key="k">
                  <Keys combo={formatShortcut("mod+1")} /> to <Keys combo={formatShortcut("mod+4")} />
                </span>,
              ],
              ["Close pane", <Keys key="k" combo={formatShortcut(CLOSE_PANE_SHORTCUT)} />],
              ["Reopen the last closed pane", <Keys key="k" combo={formatShortcut(REOPEN_PANE_SHORTCUT)} />],
              ["Zoom in", <Keys key="k" combo={formatShortcut("mod+=")} />],
              ["Zoom out", <Keys key="k" combo={formatShortcut("mod+-")} />],
              ["Reset zoom", <Keys key="k" combo={formatShortcut("mod+0")} />],
              [
                "Zoom with the mouse",
                <span key="k">
                  <Keys combo={mod} /> + scroll
                </span>,
              ],
              ["Open the menu for the focused item", <Keys key="k" combo={formatShortcut("shift+F10")} />],
              [
                "Move through the outline",
                <span key="k" className="settings-kbd-group">
                  <Keys combo="↑" />
                  <Keys combo="↓" />
                  <Keys combo="←" />
                  <Keys combo="→" />
                </span>,
              ],
              ["Close a menu or dialog", <Keys key="k" combo="Esc" />],
            ].map(([action, keys]) => (
              <div key={String(action)} className="settings-shortcut">
                <dt>{action}</dt>
                <dd>{keys}</dd>
              </div>
            ))}
          </dl>
        );
      case "about":
        return (
          <SettingRow
            key={id}
            id={id}
            label="Weft"
            description="An offline-first outline editor for small groups on a local network. Documents stay on this device unless you share them over LAN."
          />
        );
      case "font-credits":
        return (
          <ul key={id} className="settings-credits">
            {FONT_CREDITS.map((font) => (
              <li key={font.name}>
                <span className="settings-credits-name" style={{ fontFamily: font.family }}>
                  {font.name}
                </span>
                <span className="settings-credits-meta">
                  {font.authors} · SIL Open Font License 1.1
                </span>
              </li>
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
    const groups = SECTIONS.map((s) => ({
      section: s,
      rows: SECTION_LAYOUT[s.id].flatMap((g) => g.rows).filter((id) => matchesQuery(id, trimmedQuery)),
    })).filter((g) => g.rows.length > 0);
    content =
      groups.length === 0 ? (
        <p className="settings-empty">No settings match &ldquo;{trimmedQuery}&rdquo;</p>
      ) : (
        groups.map(({ section: s, rows }) => (
          <section key={s.id} className="settings-group" aria-label={s.label}>
            <h3 className="settings-group-title">{s.label}</h3>
            {rows.map(renderRow)}
          </section>
        ))
      );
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
