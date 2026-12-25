/**
 * Settings store: appearance, language, navigation layout, and app-specific values.
 * Every value is saved to localStorage under `kit.storagePrefix + key` and applied to <html> at once.
 */
import { create } from "zustand";
import { kit, onKitConfigured } from "@blueprint/shared/config";
import {
  applyVisualPrefs, getAccentPresets, hasAccent, watchSystemTheme,
  type Backdrop, type Density, type Lang, type MotionPref, type NavTone, type Theme, type VisualPrefs,
} from "@blueprint/themes/theme";

export type NavPosition = "top" | "start" | "end" | "bottom";
export type NavSize = "full" | "mini" | "auto";

export interface NavPrefs {
  /** Where the navigation sits: top bar, start/end side bar, or a bottom dock. */
  position: NavPosition;
  /** full = labels, mini = icons only, auto = hidden until the pointer reaches its edge. */
  size: NavSize;
  /** Side bar width in px (used when size is "full"). */
  width: number;
  /** Page ids in the user's preferred order. Ids not listed keep the app's order. */
  order: string[];
  /** Page ids the user hid. */
  hidden: string[];
  /** The first-time "long-press to arrange" hint was dismissed. */
  hintSeen: boolean;
}

export const defaultNav = (): NavPrefs => ({ position: "top", size: "full", width: 240, order: [], hidden: [], hintSeen: false });

export interface Prefs extends VisualPrefs {
  nav: NavPrefs;
  autoUpdate: boolean;
  /** App-specific values, saved under their own key. Use getCustom / setCustom. */
  custom: Record<string, unknown>;
}

type SetKey = Exclude<keyof Prefs, "nav" | "custom">;

export interface PrefsState extends Prefs {
  set: <K extends SetKey>(k: K, v: Prefs[K]) => void;
  setNav: (patch: Partial<NavPrefs>) => void;
  getCustom: <T>(key: string, fallback: T) => T;
  setCustom: (key: string, value: unknown) => void;
}

const storageKey = (k: string) => kit.storagePrefix + k;

function load<T>(k: string, fallback: T): T {
  try {
    const v = localStorage.getItem(storageKey(k));
    return v == null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}

function save(k: string, v: unknown) {
  try {
    localStorage.setItem(storageKey(k), JSON.stringify(v));
  } catch {
    /* storage full or blocked: the setting still works for this session */
  }
}

const VISUAL_KEYS: (keyof VisualPrefs)[] = ["theme", "accent", "navTone", "backdrop", "density", "zoom", "motion", "lang"];

function loadNav(): NavPrefs {
  const d = defaultNav();
  const raw = load<Partial<NavPrefs> | null>("nav", null);
  if (!raw) return d;
  const merged: NavPrefs = { ...d, ...raw };
  if (!["top", "start", "end", "bottom"].includes(merged.position)) merged.position = d.position;
  if (!["full", "mini", "auto"].includes(merged.size)) merged.size = d.size;
  merged.width = Math.min(320, Math.max(180, Number(merged.width) || d.width));
  merged.order = Array.isArray(merged.order) ? merged.order : [];
  merged.hidden = Array.isArray(merged.hidden) ? merged.hidden : [];
  return merged;
}

function initialVisual(): VisualPrefs {
  const accent = load<string>("accent", getAccentPresets()[0].id);
  return {
    theme: load<Theme>("theme", "light"),
    accent: hasAccent(accent) ? accent : getAccentPresets()[0].id,
    navTone: load<NavTone>("navTone", "dark"),
    backdrop: load<Backdrop>("backdrop", "none"),
    density: load<Density>("density", "comfortable"),
    zoom: load<number>("zoom", 100),
    motion: load<MotionPref>("motion", "system"),
    lang: load<Lang>("lang", "ar"),
  };
}

export const ZOOM_STEPS = [80, 90, 100, 110, 120, 130, 140];

export const usePrefs = create<PrefsState>((setState, get) => ({
  ...initialVisual(),
  nav: loadNav(),
  autoUpdate: load<boolean>("autoUpdate", kit.autoUpdateCheck),
  custom: load<Record<string, unknown>>("custom", {}),

  set: (k, v) => {
    setState({ [k]: v } as Partial<PrefsState>);
    save(k, v);
    if (VISUAL_KEYS.includes(k as keyof VisualPrefs)) applyCurrent(k === "theme");
  },

  setNav: (patch) => {
    const nav = { ...get().nav, ...patch };
    setState({ nav });
    save("nav", nav);
  },

  getCustom: <T,>(key: string, fallback: T): T => (key in get().custom ? (get().custom[key] as T) : fallback),

  setCustom: (key, value) => {
    const custom = { ...get().custom, [key]: value };
    setState({ custom });
    save("custom", custom);
  },
}));

// The store is created when this module loads, which can be before the app calls configureKit() (for example when
// app.config imports a module that uses the store). Re-read the settings once the storage prefix is known.
onKitConfigured(() => {
  usePrefs.setState({
    ...initialVisual(),
    nav: loadNav(),
    autoUpdate: load<boolean>("autoUpdate", kit.autoUpdateCheck),
    custom: load<Record<string, unknown>>("custom", {}),
  });
});

/** Apply the current visual preferences to <html>. */
export function applyCurrent(fade = false) {
  const s = usePrefs.getState();
  applyVisualPrefs(
    { theme: s.theme, accent: s.accent, navTone: s.navTone, backdrop: s.backdrop, density: s.density, zoom: s.zoom, motion: s.motion, lang: s.lang },
    { fade },
  );
}

/** Keep "system" theme in sync with the OS. */
watchSystemTheme(() => {
  if (usePrefs.getState().theme === "system") applyCurrent(true);
});

/** Ctrl + / Ctrl − / Ctrl 0 and Ctrl + wheel. Dispatches "kit:zoom" so a zoom indicator can show. */
export function stepZoom(dir: 1 | -1 | 0) {
  const s = usePrefs.getState();
  const next =
    dir === 0
      ? 100
      : ZOOM_STEPS[Math.max(0, Math.min(ZOOM_STEPS.length - 1, (ZOOM_STEPS.indexOf(s.zoom) < 0 ? 2 : ZOOM_STEPS.indexOf(s.zoom)) + dir))];
  s.set("zoom", next);
  window.dispatchEvent(new CustomEvent("kit:zoom", { detail: next }));
}
