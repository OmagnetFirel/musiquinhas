export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

export const THEME_STORAGE_KEY = "musiquinhas.theme";

export function resolveTheme(pref: ThemePreference, systemDark: boolean): ResolvedTheme {
  if (pref === "system") return systemDark ? "dark" : "light";
  return pref;
}

export function nextPreference(pref: ThemePreference): ThemePreference {
  const order: ThemePreference[] = ["system", "light", "dark"];
  return order[(order.indexOf(pref) + 1) % order.length] ?? "system";
}

export function loadPreference(storage: Pick<Storage, "getItem"> = localStorage): ThemePreference {
  try {
    const v = storage.getItem(THEME_STORAGE_KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

export function savePreference(
  pref: ThemePreference,
  storage: Pick<Storage, "setItem"> = localStorage,
): void {
  try {
    storage.setItem(THEME_STORAGE_KEY, pref);
  } catch {
    // Storage may be unavailable; the preference just won't persist.
  }
}

/** Applies the theme to <html> and keeps following the system while pref is "system". */
export function applyTheme(pref: ThemePreference): () => void {
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  const set = () => {
    document.documentElement.dataset.theme = resolveTheme(pref, mq.matches);
  };
  set();
  if (pref !== "system") return () => {};
  mq.addEventListener("change", set);
  return () => mq.removeEventListener("change", set);
}
