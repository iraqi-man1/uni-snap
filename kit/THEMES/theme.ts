/**
 * Theme engine: accent presets, light/dark resolution, and writing the visual preferences
 * onto <html> as data-* attributes (the CSS in DESIGN-SYSTEM/tokens.css reads them).
 * No imports from the app or the store: this module is pure DOM + data, so it is easy to test.
 */

export type Theme = "light" | "dark" | "system";
export type NavTone = "dark" | "light" | "accent";
export type Backdrop = "none" | "paper" | "dots" | "gradient";
export type Density = "comfortable" | "medium" | "compact";
export type MotionPref = "system" | "reduce";
export type Lang = "ar" | "en";

export interface AccentTone {
  accent: string;
  hover: string;
  strong: string;
  soft: string;
  onDark: string;
  /** Text colour on top of the accent (buttons). */
  fg: string;
}

export interface AccentPreset {
  id: string;
  label: string;
  /** Colour shown in the swatch picker. */
  swatch: string;
  light: AccentTone;
  dark: AccentTone;
}

/** The four accents used across the Uni family. Apps can replace the list with setAccentPresets(). */
export const DEFAULT_ACCENTS: AccentPreset[] = [
  {
    id: "green", label: "أخضر", swatch: "#2e7d57",
    light: { accent: "#2e7d57", hover: "#276b4a", strong: "#1f5a3d", soft: "#e3f1e9", onDark: "#7fd0a4", fg: "#fff" },
    dark: { accent: "#6cc596", hover: "#84d3a9", strong: "#a3e0bf", soft: "#173226", onDark: "#7fd0a4", fg: "#0b1d13" },
  },
  {
    id: "blue", label: "أزرق", swatch: "#2b5fb3",
    light: { accent: "#2b5fb3", hover: "#244f96", strong: "#1c4180", soft: "#e5ecf8", onDark: "#8db4f2", fg: "#fff" },
    dark: { accent: "#7ba7ee", hover: "#95b9f2", strong: "#b4cdf6", soft: "#19283f", onDark: "#8db4f2", fg: "#0b1526" },
  },
  {
    id: "orange", label: "برتقالي", swatch: "#c25e10",
    light: { accent: "#c25e10", hover: "#a84f0b", strong: "#8a4108", soft: "#fbeadb", onDark: "#f5a866", fg: "#fff" },
    dark: { accent: "#f0a35e", hover: "#f4b67d", strong: "#f8cba1", soft: "#3a2614", onDark: "#f5a866", fg: "#231205" },
  },
  {
    id: "graphite", label: "غرافيت", swatch: "#4a5363",
    light: { accent: "#4a5363", hover: "#3c4451", strong: "#2c323c", soft: "#e7e9ed", onDark: "#c3cad6", fg: "#fff" },
    dark: { accent: "#b7bfcc", hover: "#c9cfda", strong: "#dde1e8", soft: "#262b34", onDark: "#c3cad6", fg: "#12151a" },
  },
];

let accents: AccentPreset[] = DEFAULT_ACCENTS;
export const getAccentPresets = () => accents;
export const hasAccent = (id: string) => accents.some((a) => a.id === id);

/** Replace the accent list (call once at start-up, from app.config.ts). Injects the CSS immediately. */
export function setAccentPresets(list: AccentPreset[]) {
  if (!list.length) throw new Error("setAccentPresets: at least one accent is required");
  accents = list;
  ensureAccentStyles();
}

/** CSS rules for every accent. Light values apply by default; dark values under data-theme="dark". */
export function accentCss(list: AccentPreset[] = accents): string {
  return list
    .map((a) => {
      const l = a.light, d = a.dark;
      return [
        `:root[data-accent="${a.id}"] { --accent: ${l.accent}; --accent-hover: ${l.hover}; --accent-strong: ${l.strong}; --accent-soft: ${l.soft}; --accent-on-dark: ${l.onDark}; --accent-fg: ${l.fg}; --ring: ${l.accent}; }`,
        `:root[data-theme="dark"][data-accent="${a.id}"] { --accent: ${d.accent}; --accent-hover: ${d.hover}; --accent-strong: ${d.strong}; --accent-soft: ${d.soft}; --accent-on-dark: ${d.onDark}; --accent-fg: ${d.fg}; --ring: ${d.accent}; }`,
      ].join("\n");
    })
    .join("\n");
}

/** Writes (or refreshes) <style id="kit-accents"> in <head>. Safe to call many times. */
export function ensureAccentStyles() {
  if (typeof document === "undefined") return;
  let el = document.getElementById("kit-accents") as HTMLStyleElement | null;
  if (!el) {
    el = document.createElement("style");
    el.id = "kit-accents";
    document.head.appendChild(el);
  }
  el.textContent = accentCss();
}

export function systemPrefersDark(): boolean {
  return typeof matchMedia !== "undefined" && matchMedia("(prefers-color-scheme: dark)").matches;
}

export function resolveTheme(theme: Theme): "light" | "dark" {
  return theme === "system" ? (systemPrefersDark() ? "dark" : "light") : theme;
}

export function prefersReducedMotion(motion: MotionPref): boolean {
  return motion === "reduce" || (typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches);
}

export interface VisualPrefs {
  theme: Theme;
  accent: string;
  navTone: NavTone;
  backdrop: Backdrop;
  density: Density;
  zoom: number;
  motion: MotionPref;
  lang: Lang;
}

/**
 * Write the visual preferences onto <html>. With `fade`, a theme change becomes one View Transition
 * crossfade of the whole window instead of a colour transition on every element (that was the lag
 * UniArchive had; see DOCUMENTATION/EXTRACTION-NOTES.md).
 */
export function applyVisualPrefs(p: VisualPrefs, opts: { fade?: boolean } = {}) {
  const d = document.documentElement;
  const next = resolveTheme(p.theme);
  const write = () => {
    d.dataset.theme = next;
    d.dataset.accent = hasAccent(p.accent) ? p.accent : accents[0].id;
    d.dataset.navtone = p.navTone;
    d.dataset.backdrop = p.backdrop;
    d.dataset.density = p.density;
    d.dataset.motion = p.motion;
    d.lang = p.lang;
    d.dir = p.lang === "ar" ? "rtl" : "ltr";
    (d.style as CSSStyleDeclaration & { zoom: string }).zoom = String(p.zoom / 100);
  };
  const doc = document as Document & { startViewTransition?: (cb: () => void) => { finished: Promise<void> } };
  if (opts.fade && d.dataset.theme !== next && doc.startViewTransition && !prefersReducedMotion(p.motion)) {
    d.classList.add("vt-theme");
    const vt = doc.startViewTransition(write);
    vt.finished.finally(() => d.classList.remove("vt-theme"));
    return;
  }
  write();
}

/** Calls `cb` when the OS theme changes. Returns an unsubscribe function. */
export function watchSystemTheme(cb: () => void): () => void {
  if (typeof matchMedia === "undefined") return () => {};
  const mq = matchMedia("(prefers-color-scheme: dark)");
  mq.addEventListener("change", cb);
  return () => mq.removeEventListener("change", cb);
}
