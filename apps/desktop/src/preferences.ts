import { useCallback, useEffect, useLayoutEffect, useState } from "react";

/**
 * Display and accessibility preferences. They are per-installation UI choices,
 * so they live in localStorage next to the theme and never touch documents or
 * the Weft workspace on disk. index.html applies the stored values before first
 * paint; this module owns them afterwards.
 */

export type InterfaceFont = "system" | "inter" | "atkinson" | "opendyslexic";
export type DocumentFont = "interface" | "literata" | "mono" | "atkinson" | "opendyslexic";
export type MotionPreference = "system" | "reduce" | "full";
export type ContrastPreference = "system" | "standard" | "more";
export type RowActionsVisibility = "hover" | "always";

export interface DisplayPreferences {
  /** Menus, sidebar, toolbars, dialogs: everything you operate. */
  interfaceFont: InterfaceFont;
  /** Section titles and bodies, rationale notes, change excerpts: what you read and write. */
  documentFont: DocumentFont;
  documentTextSize: number;
  zoom: number;
  motion: MotionPreference;
  contrast: ContrastPreference;
  relaxedSpacing: boolean;
  rowActions: RowActionsVisibility;
  /** Ask once a day whether there is a newer Weft (`FR-057`). */
  dailyUpdateCheck: boolean;
}

export const PREFERENCES_STORAGE_KEY = "weft.displayPreferences";

export const DEFAULT_PREFERENCES: DisplayPreferences = {
  interfaceFont: "system",
  documentFont: "interface",
  documentTextSize: 15,
  zoom: 1,
  motion: "system",
  contrast: "system",
  relaxedSpacing: false,
  rowActions: "hover",
  dailyUpdateCheck: true,
};

export interface FontOption<T extends string> {
  value: T;
  label: string;
  description: string;
  /** CSS custom property holding the family stack, used for live previews. */
  family: string;
}

export const INTERFACE_FONT_OPTIONS: FontOption<InterfaceFont>[] = [
  {
    value: "system",
    label: "System",
    description: "Segoe UI on Windows, San Francisco on macOS",
    family: "var(--family-system)",
  },
  {
    value: "inter",
    label: "Inter",
    description: "Compact and even, drawn for screens",
    family: "var(--family-inter)",
  },
  {
    value: "atkinson",
    label: "Atkinson Hyperlegible",
    description: "Distinct letterforms for low vision",
    family: "var(--family-atkinson)",
  },
  {
    value: "opendyslexic",
    label: "OpenDyslexic",
    description: "Weighted letters for dyslexic readers",
    family: "var(--family-opendyslexic)",
  },
];

export const DOCUMENT_FONT_OPTIONS: FontOption<DocumentFont>[] = [
  {
    value: "interface",
    label: "Match interface",
    description: "Use the interface font for documents too",
    family: "var(--font-sans)",
  },
  {
    value: "literata",
    label: "Literata",
    description: "Serif designed for long reading on screens",
    family: "var(--family-literata)",
  },
  {
    value: "mono",
    label: "Monospace",
    description: "Fixed width, for structured notes",
    family: "var(--family-mono)",
  },
  {
    value: "atkinson",
    label: "Atkinson Hyperlegible",
    description: "Distinct letterforms for low vision",
    family: "var(--family-atkinson)",
  },
  {
    value: "opendyslexic",
    label: "OpenDyslexic",
    description: "Weighted letters for dyslexic readers",
    family: "var(--family-opendyslexic)",
  },
];

export const DOCUMENT_TEXT_SIZES = [14, 15, 16, 18, 20] as const;

/** Browser-style zoom steps; Ctrl + scroll and Ctrl + = / - move between them. */
export const ZOOM_LEVELS = [0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2] as const;

export function formatZoom(level: number): string {
  return `${Math.round(level * 100)}%`;
}

function nearestZoomIndex(level: number): number {
  let best = 0;
  for (let i = 1; i < ZOOM_LEVELS.length; i += 1) {
    if (Math.abs(ZOOM_LEVELS[i] - level) < Math.abs(ZOOM_LEVELS[best] - level)) best = i;
  }
  return best;
}

export function stepZoom(level: number, direction: 1 | -1): number {
  const index = nearestZoomIndex(level) + direction;
  return ZOOM_LEVELS[Math.min(ZOOM_LEVELS.length - 1, Math.max(0, index))];
}

function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return allowed.includes(value as T) ? (value as T) : fallback;
}

export function loadPreferences(): DisplayPreferences {
  let raw: Record<string, unknown> = {};
  try {
    const stored = window.localStorage.getItem(PREFERENCES_STORAGE_KEY);
    if (stored) raw = JSON.parse(stored) as Record<string, unknown>;
  } catch {
    // Unreadable or unavailable storage falls back to the defaults.
  }
  const d = DEFAULT_PREFERENCES;
  const size = Number(raw.documentTextSize);
  const zoom = Number(raw.zoom);
  return {
    interfaceFont: pick(raw.interfaceFont, ["system", "inter", "atkinson", "opendyslexic"], d.interfaceFont),
    documentFont: pick(
      raw.documentFont,
      ["interface", "literata", "mono", "atkinson", "opendyslexic"],
      d.documentFont
    ),
    documentTextSize: (DOCUMENT_TEXT_SIZES as readonly number[]).includes(size)
      ? size
      : d.documentTextSize,
    zoom: Number.isFinite(zoom) && zoom > 0 ? ZOOM_LEVELS[nearestZoomIndex(zoom)] : d.zoom,
    motion: pick(raw.motion, ["system", "reduce", "full"], d.motion),
    contrast: pick(raw.contrast, ["system", "standard", "more"], d.contrast),
    relaxedSpacing: raw.relaxedSpacing === true,
    rowActions: pick(raw.rowActions, ["hover", "always"], d.rowActions),
    dailyUpdateCheck: raw.dailyUpdateCheck !== false,
  };
}

const REDUCED_MOTION_QUERY = "(prefers-reduced-motion: reduce)";
const MORE_CONTRAST_QUERY = "(prefers-contrast: more)";

function mediaMatches(query: string): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(query).matches
  );
}

/** Calls `onChange` whenever the media query flips; returns the unsubscribe. */
export function subscribeToMediaQuery(query: string, onChange: () => void): () => void {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return () => {};
  }
  const media = window.matchMedia(query);
  if (typeof media.addEventListener === "function") {
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }
  media.addListener(onChange);
  return () => media.removeListener(onChange);
}

function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() => mediaMatches(query));
  useEffect(() => {
    setMatches(mediaMatches(query));
    return subscribeToMediaQuery(query, () => setMatches(mediaMatches(query)));
  }, [query]);
  return matches;
}

export interface ResolvedPreferences {
  motionReduced: boolean;
  contrastMore: boolean;
}

/** Writes the resolved preferences onto <html>, where the stylesheet reads them. */
export function applyPreferencesToDocument(
  prefs: DisplayPreferences,
  resolved: ResolvedPreferences
) {
  const root = document.documentElement;
  root.dataset.interfaceFont = prefs.interfaceFont;
  root.dataset.documentFont = prefs.documentFont;
  root.dataset.motion = resolved.motionReduced ? "reduce" : "full";
  root.dataset.contrast = resolved.contrastMore ? "more" : "standard";
  root.dataset.readingSpacing = prefs.relaxedSpacing ? "relaxed" : "default";
  root.dataset.rowActions = prefs.rowActions;
  root.style.setProperty("--document-font-size", `${prefs.documentTextSize}px`);
}

export function useDisplayPreferences() {
  const [preferences, setPreferences] = useState<DisplayPreferences>(loadPreferences);
  const systemMotionReduced = useMediaQuery(REDUCED_MOTION_QUERY);
  const systemContrastMore = useMediaQuery(MORE_CONTRAST_QUERY);

  const motionReduced =
    preferences.motion === "reduce" ||
    (preferences.motion === "system" && systemMotionReduced);
  const contrastMore =
    preferences.contrast === "more" ||
    (preferences.contrast === "system" && systemContrastMore);

  useLayoutEffect(() => {
    applyPreferencesToDocument(preferences, { motionReduced, contrastMore });
  }, [preferences, motionReduced, contrastMore]);

  useEffect(() => {
    try {
      window.localStorage.setItem(PREFERENCES_STORAGE_KEY, JSON.stringify(preferences));
    } catch {
      // Storage can be unavailable in restricted webviews; the session keeps working.
    }
  }, [preferences]);

  const updatePreferences = useCallback((patch: Partial<DisplayPreferences>) => {
    setPreferences((prev) => ({ ...prev, ...patch }));
  }, []);

  return {
    preferences,
    updatePreferences,
    resolved: { motionReduced, contrastMore } satisfies ResolvedPreferences,
  };
}
