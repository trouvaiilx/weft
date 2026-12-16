export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

export const THEME_STORAGE_KEY = "weft.themePreference";
// Builds before the system default wrote the resolved theme here on every
// launch, so a value under this key is not a choice the user made.
const LEGACY_THEME_STORAGE_KEY = "weft.theme";
const DARK_QUERY = "(prefers-color-scheme: dark)";

function isThemePreference(value: unknown): value is ThemePreference {
  return value === "system" || value === "light" || value === "dark";
}

/** Stored preference, overridable by `?theme=` in the browser preview. Defaults to the OS. */
export function resolveThemePreference(): ThemePreference {
  if (typeof window === "undefined") return "system";
  const query = new URLSearchParams(window.location.search).get("theme");
  if (isThemePreference(query)) return query;
  try {
    window.localStorage.removeItem(LEGACY_THEME_STORAGE_KEY);
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (isThemePreference(stored)) return stored;
  } catch {
    // Storage can be unavailable in restricted webviews; fall back to the OS.
  }
  return "system";
}

export function systemPrefersDark(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(DARK_QUERY).matches
  );
}

export function resolveTheme(preference: ThemePreference): ResolvedTheme {
  if (preference === "system") return systemPrefersDark() ? "dark" : "light";
  return preference;
}

/** Calls `onChange` whenever the OS switches between light and dark. */
export function subscribeToSystemTheme(onChange: () => void): () => void {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return () => {};
  }
  const media = window.matchMedia(DARK_QUERY);
  if (typeof media.addEventListener === "function") {
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }
  // Older WebKit builds only expose the deprecated listener API.
  media.addListener(onChange);
  return () => media.removeListener(onChange);
}
