/**
 * Navigation model and the hooks behind every bar: badges, long-press to arrange, FLIP reordering,
 * the gliding active pill and the count badge. The bars themselves are in Nav.tsx.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { usePrefs, type NavPrefs } from "@blueprint/settings/prefs";
import { cn } from "@blueprint/shared/utils";

/** One destination in the navigation. `icon` is a node (for example <Home />), so any icon library works. */
export interface NavItem {
  id: string;
  label: string;
  icon: ReactNode;
  /** Count shown as a badge (overdue items, unread, and so on). 0 or undefined hides it. */
  badge?: number;
  /** Group id. Items of one group are shown together and can be reordered inside it. */
  group?: string;
  /** Pinned items can never be hidden (for example the dashboard and settings). */
  pinned?: boolean;
  /** Extra action when the item is opened from the palette or a shortcut. */
  onSelect?: () => void;
}

export interface NavGroup {
  id: string;
  title?: string;
  items: NavItem[];
}

/**
 * Apply the user's order and hidden list to the app's groups.
 * Ids missing from `order` keep their original place, after the ordered ones.
 */
export function arrangeGroups(groups: NavGroup[], nav: Pick<NavPrefs, "order" | "hidden">): NavGroup[] {
  const rank = (id: string, fallback: number) => {
    const i = nav.order.indexOf(id);
    return i < 0 ? 100000 + fallback : i;
  };
  return groups.map((g) => ({
    ...g,
    items: g.items
      .map((it, i) => ({ it, r: rank(it.id, i) }))
      .sort((a, b) => a.r - b.r)
      .map((x) => x.it)
      .filter((it) => it.pinned || !nav.hidden.includes(it.id)),
  }));
}

/** Hook: the groups as the user arranged them. */
export function useNavGroups(groups: NavGroup[]): NavGroup[] {
  const nav = usePrefs((s) => s.nav);
  return arrangeGroups(groups, nav);
}

/** Count badge with a pulse when the number changes. */
export function CountBadge({ n, mini, tone = "warning" }: { n: number; mini?: boolean; tone?: "warning" | "neutral" }) {
  const [pulse, setPulse] = useState(0);
  const prev = useRef(n);
  useEffect(() => {
    if (prev.current !== n) setPulse((p) => p + 1);
    prev.current = n;
  }, [n]);
  if (!n) return null;
  return (
    <span
      key={pulse}
      className={cn(
        "tabular inline-flex min-w-[18px] justify-center rounded-full px-1.5 text-[10.5px] font-bold leading-[18px]",
        tone === "warning" ? "bg-warning text-black" : "bg-white/15 text-sidebar-strong",
        pulse ? "u-badge-pulse" : "",
        mini ? "absolute -top-1.5 -end-1.5 h-4 min-w-4 px-1 leading-4" : "",
      )}
      dir="ltr"
    >
      {n > 99 ? "99+" : n}
    </span>
  );
}

/* ───────────── Long press (to start arranging) ───────────── */
export const LONG_PRESS_MS = 480;

export function useLongPress(onLong: () => void) {
  const [progress, setProgress] = useState(0);
  const state = useRef<{ t: number; raf: number; x: number; y: number; fired: boolean } | null>(null);
  const cancel = () => {
    if (state.current) cancelAnimationFrame(state.current.raf);
    state.current = null;
    setProgress(0);
  };
  const tick = () => {
    const s = state.current;
    if (!s) return;
    const p = Math.min(1, (performance.now() - s.t) / LONG_PRESS_MS);
    setProgress(p);
    if (p >= 1) {
      s.fired = true;
      navigator.vibrate?.(18);
      onLong();
      setProgress(0);
      return;
    }
    s.raf = requestAnimationFrame(tick);
  };
  return {
    progress,
    firedRef: state,
    handlers: {
      onPointerDown: (e: React.PointerEvent) => {
        if (e.button !== 0) return;
        state.current = { t: performance.now(), raf: 0, x: e.clientX, y: e.clientY, fired: false };
        state.current.raf = requestAnimationFrame(tick);
      },
      onPointerMove: (e: React.PointerEvent) => {
        const s = state.current;
        if (s && Math.hypot(e.clientX - s.x, e.clientY - s.y) > 8) cancel();
      },
      onPointerUp: () => {
        if (state.current && !state.current.fired) cancel();
      },
      onPointerLeave: cancel,
    },
  };
}

/** FLIP: children with [data-flip] glide from their previous positions, only when the order really changed. */
export function useFlip(container: RefObject<HTMLElement | null>, orderKey: string) {
  const prev = useRef<{ key: string; rects: Map<string, DOMRect> } | null>(null);
  useEffect(() => {
    const el = container.current;
    if (!el) return;
    const items = Array.from(el.querySelectorAll<HTMLElement>("[data-flip]"));
    const rects = new Map(items.map((i) => [i.dataset.flip!, i.getBoundingClientRect()]));
    const p = prev.current;
    if (p && p.key !== orderKey) {
      for (const i of items) {
        const old = p.rects.get(i.dataset.flip!);
        const now = rects.get(i.dataset.flip!);
        if (!old || !now) continue;
        const dx = old.left - now.left, dy = old.top - now.top;
        if (!dx && !dy) continue;
        i.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 260, easing: "cubic-bezier(0.22,1,0.36,1)" });
      }
    }
    prev.current = { key: orderKey, rects };
  });
}

/** Sum offsetLeft/offsetTop up to the container: CSS pixels, immune to zoom. */
export function offsetWithin(el: HTMLElement, container: HTMLElement) {
  let x = 0, y = 0;
  let n: HTMLElement | null = el;
  while (n && n !== container) {
    x += n.offsetLeft;
    y += n.offsetTop;
    n = n.offsetParent as HTMLElement | null;
    if (n && !container.contains(n)) break;
  }
  return { x, y, w: el.offsetWidth, h: el.offsetHeight };
}

/** Position and size of the active item's [data-nav] element, for the gliding pill. */
export function usePill(container: RefObject<HTMLElement | null>, activeKey: string, deps: unknown[]) {
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const measure = useCallback(() => {
    const c = container.current;
    const el = c?.querySelector<HTMLElement>(`[data-nav="${activeKey}"]`);
    setBox(c && el ? offsetWithin(el, c) : null);
  }, [container, activeKey]);
  useLayoutEffect(measure, [measure, ...deps]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const c = container.current;
    if (!c) return;
    const ro = new ResizeObserver(measure);
    ro.observe(c);
    c.querySelectorAll("[data-nav]").forEach((n) => ro.observe(n));
    document.fonts.ready.then(measure);
    return () => ro.disconnect();
  }, [container, measure, ...deps]); // eslint-disable-line react-hooks/exhaustive-deps
  return box;
}

/** The pill glides only after fonts are ready, so the first paint does not animate from zero. */
export function useGlide() {
  const [glide, setGlide] = useState(false);
  useEffect(() => {
    let tm = 0;
    document.fonts.ready.then(() => { tm = window.setTimeout(() => setGlide(true), 120); });
    return () => window.clearTimeout(tm);
  }, []);
  return glide;
}
