/**
 * NavShell: the app frame. It picks the bar (top, start, end or bottom dock) and the size
 * (full, mini or auto-hide) from the user's settings, and renders the page in <main>.
 * Also installs the global shortcuts and the two-finger swipe for back and forward.
 */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { ArrowLeft, ArrowRight, Minimize2 } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { isTauri, windowCtl } from "@blueprint/shared/native";
import { useOverlay } from "@blueprint/shared/services";
import { stepZoom, usePrefs, type NavPrefs } from "@blueprint/settings/prefs";
import { prefersReducedMotion } from "@blueprint/themes/theme";
import { AutoHide, Dock, SideBar, TitleBar, TopBar, type BarProps } from "./Nav";
import { useNavGroups, type NavGroup } from "./nav-model";

export interface NavShellProps extends Omit<BarProps, "groups"> {
  /** All destinations in the app, in their default order and groups. Hidden and reordered items are handled by the kit. */
  groups: NavGroup[];
  /** Full-width content of the active page. */
  children: ReactNode;
  /** App name and version for the title bar (desktop only). */
  title?: { name: string; version: string; tagline?: string };
  /** Hide all navigation (focus mode). */
  focus?: boolean;
  /** Called when the user presses Alt+← / Alt+→ or swipes. Undefined means that gesture does nothing. */
  onBack?: () => void;
  onForward?: () => void;
  /** F11 and the focus toggle. Undefined means F11 does nothing. */
  onFocus?: () => void;
  /** Pages with a horizontal scroll area keep their own swipe. Set this to false to disable the swipe nav. */
  swipe?: boolean;
}

export function NavShell({ groups: raw, active, onSelect, brand, toolbar, pinned, children, title, focus = false, onBack, onForward, onFocus, swipe = true }: NavShellProps) {
  const groups = useNavGroups(raw);
  const nav: NavPrefs = usePrefs((s) => s.nav);
  const lang = usePrefs((s) => s.lang);
  const pos = nav.position;
  const auto = nav.size === "auto";
  const showTitle = isTauri && (pos !== "top" || auto || focus) && !!title;
  const sideEdge = (side: "start" | "end"): "left" | "right" => ((side === "start") === (lang === "ar") ? "right" : "left");
  const t = useT();
  const mainRef = useRef<HTMLElement>(null);

  useShortcuts({ onBack, onForward, onFocus, onPalette: () => useOverlay.getState().set({ palette: !useOverlay.getState().palette }) });
  useEffect(() => { mainRef.current?.scrollTo({ top: 0 }); }, [active]);
  useEffect(() => { windowCtl.setFullscreen(focus); }, [focus]);

  const common = { groups, active, onSelect, brand, identity: title, toolbar, pinned };
  let bar: ReactNode = null;
  if (!focus) {
    if (pos === "top") bar = auto ? <AutoHide edge="top"><TopBar {...common} auto /></AutoHide> : <TopBar {...common} />;
    else if (pos === "bottom") bar = auto ? <AutoHide edge="bottom"><Dock {...common} auto /></AutoHide> : null;
    else bar = auto ? <AutoHide edge={sideEdge(pos)}><div className="h-screen"><SideBar {...common} side={pos} auto /></div></AutoHide> : <SideBar {...common} side={pos} />;
  }

  return (
    <div className="flex h-full flex-col">
      {showTitle && title && <TitleBar name={title.name} version={title.version} />}
      <div className={cn("relative flex min-h-0 flex-1", pos === "start" ? "flex-row" : pos === "end" ? "flex-row-reverse" : "flex-col")}>
        {bar}
        <main ref={mainRef} className="min-h-0 min-w-0 flex-1 overflow-y-auto" style={{ scrollbarGutter: "stable", viewTransitionName: "main" }}>
          {children}
        </main>
        {!focus && pos === "bottom" && !auto && (
          <div className="pointer-events-none fixed inset-x-0 bottom-3 z-30 flex justify-center">
            <Dock {...common} />
          </div>
        )}
      </div>
      {focus && (
        <button
          type="button"
          onClick={() => windowCtl.setFullscreen(false)}
          className={cn("u-pop u-press no-print fixed end-4 z-50 flex items-center gap-1.5 rounded-full bg-sidebar px-3 py-1.5 text-[12px] font-medium text-sidebar-strong shadow-xl", showTitle ? "top-11" : "top-3")}
        >
          <Minimize2 className="size-3.5" />
          {t("nav.exitFocus")}
        </button>
      )}
      {swipe && <SwipeNav onBack={onBack} onForward={onForward} />}
    </div>
  );
}

/* ───────────── Keyboard shortcuts (global) ───────────── */
export interface ShortcutOptions {
  onPalette?: () => void;
  onBack?: () => void;
  onForward?: () => void;
  onUndo?: () => void | Promise<void>;
  onRedo?: () => void | Promise<void>;
  onNew?: () => void;
  onFocus?: () => void;
  onHelp?: () => void;
}

/**
 * Global shortcuts (Ctrl K palette, Ctrl +/−/0 zoom, F11 focus, Alt+←/→ history, Ctrl Z/Y undo/redo,
 * Ctrl N new, ? help). Also blocks the browser context menu everywhere except text inputs.
 */
export function useShortcuts(o: ShortcutOptions = {}) {
  const oRef = useRef(o);
  oRef.current = o;
  useEffect(() => {
    const key = async (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const typing = el.isContentEditable || /^(INPUT|TEXTAREA)$/.test(el.tagName);
      const ov = useOverlay.getState();
      const mod = e.ctrlKey || e.metaKey;
      const k = oRef.current;
      if (mod && e.key.toLowerCase() === "k") { e.preventDefault(); (k.onPalette ?? (() => ov.set({ palette: !ov.palette })))(); return; }
      if (mod && (e.key === "=" || e.key === "+")) { e.preventDefault(); stepZoom(1); return; }
      if (mod && e.key === "-") { e.preventDefault(); stepZoom(-1); return; }
      if (mod && e.key === "0") { e.preventDefault(); stepZoom(0); return; }
      if (e.key === "F11") { e.preventDefault(); k.onFocus?.(); return; }
      if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); (document.dir === "rtl" ? k.onForward : k.onBack)?.(); return; }
      if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); (document.dir === "rtl" ? k.onBack : k.onForward)?.(); return; }
      if (mod && e.key.toLowerCase() === "n" && !e.shiftKey) { e.preventDefault(); k.onNew?.(); return; }
      if (typing) return;
      if (mod && !e.shiftKey && e.key.toLowerCase() === "z") { e.preventDefault(); await k.onUndo?.(); return; }
      if (mod && (e.key.toLowerCase() === "y" || (e.shiftKey && e.key.toLowerCase() === "z"))) { e.preventDefault(); await k.onRedo?.(); return; }
      if (e.key === "?" && !document.querySelector("dialog[open]")) { e.preventDefault(); (k.onHelp ?? (() => ov.set({ shortcuts: true })))(); }
    };
    window.addEventListener("keydown", key);
    const ctx = (e: MouseEvent) => {
      const el = e.target as HTMLElement;
      if (!/^(INPUT|TEXTAREA)$/.test(el.tagName)) e.preventDefault();
    };
    window.addEventListener("contextmenu", ctx);
    // Ctrl + wheel changes the text size, like Ctrl + / Ctrl −.
    const wheel = (e: WheelEvent) => { if (e.ctrlKey) { e.preventDefault(); stepZoom(e.deltaY < 0 ? 1 : -1); } };
    window.addEventListener("wheel", wheel, { passive: false });
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("contextmenu", ctx);
      window.removeEventListener("wheel", wheel);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}

/* ───────────── Two-finger swipe for back and forward ───────────── */
export function SwipeNav({ onBack, onForward }: { onBack?: () => void; onForward?: () => void }) {
  const [s, setS] = useState<{ dir: "back" | "fwd"; p: number } | null>(null);
  const acc = useRef(0);
  const tm = useRef(0);
  const rtl = usePrefs((st) => st.lang === "ar");
  useEffect(() => {
    const TH = 220;
    const wheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaX) < Math.abs(e.deltaY) * 1.5 || e.ctrlKey) return;
      // Ignore it when a horizontally scrollable element inside the page can use it.
      let n = e.target as HTMLElement | null;
      while (n && n !== document.body) {
        if (n.scrollWidth > n.clientWidth + 2 && /(auto|scroll)/.test(getComputedStyle(n).overflowX)) return;
        n = n.parentElement;
      }
      acc.current += e.deltaX;
      window.clearTimeout(tm.current);
      const backward = rtl ? acc.current > 0 : acc.current < 0;
      const p = Math.min(1, Math.abs(acc.current) / TH);
      setS({ dir: backward ? "back" : "fwd", p });
      tm.current = window.setTimeout(() => {
        if (Math.abs(acc.current) >= TH) (backward ? onBack : onForward)?.();
        acc.current = 0;
        setS(null);
      }, 140);
    };
    window.addEventListener("wheel", wheel, { passive: true });
    return () => window.removeEventListener("wheel", wheel);
  }, [rtl, onBack, onForward]);
  if (!s || s.p < 0.08) return null;
  const atStart = s.dir === "back";
  const Arrow = (s.dir === "back") !== rtl ? ArrowLeft : ArrowRight;
  return (
    <div
      className={cn("no-print pointer-events-none fixed top-1/2 z-[960] grid size-12 -translate-y-1/2 place-items-center rounded-full bg-surface shadow-xl", atStart ? "start-0" : "end-0")}
      style={{ marginInline: `${-48 + s.p * 72}px`, background: `conic-gradient(var(--accent) ${s.p}turn, var(--surface) 0)` }}
    >
      <span className={cn("grid size-10 place-items-center rounded-full", s.p >= 1 ? "bg-accent text-accent-fg" : "bg-surface text-fg")}>
        <Arrow className="size-5" />
      </span>
    </div>
  );
}

/** Moves the navigation bar with a View Transition: the old bar slides out to its edge, the new one in. */
export function moveNavigation(patch: Partial<NavPrefs>) {
  const apply = () => flushSync(() => usePrefs.getState().setNav(patch));
  const cur = usePrefs.getState().nav;
  const sizeOnly = patch.position === undefined || patch.position === cur.position;
  const d = document as Document & { startViewTransition?: (cb: () => void) => unknown };
  if (sizeOnly || !d.startViewTransition || prefersReducedMotion(usePrefs.getState().motion)) return apply();
  d.startViewTransition(apply);
}
