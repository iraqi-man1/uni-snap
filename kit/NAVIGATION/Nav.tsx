/**
 * The navigation bars: top bar, side bar (start or end), bottom dock with magnification, and the
 * auto-hide wrapper. One NavShell chooses among them from the user's preference.
 *
 * Behaviour (taken from UniArchive):
 * - The active item has a gliding pill. Hovering shows a tooltip. Overflow folds labels to icons.
 * - Long press (480 ms) or right-click → Arrange: drag items to reorder, × to hide, Done to finish.
 * - Side bar: drag its inner edge to resize (below 150 px it becomes mini); double-click toggles mini.
 * - Dock: items grow under the pointer with a cosine falloff; labels appear under each item.
 * - Auto: the bar is hidden and slides in when the pointer reaches its edge.
 */
import { cloneElement, isValidElement, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { ArrowDownCircle, EyeOff, Minus, Moon, Pin, Search, Square, Sun, X, type LucideIcon } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { isTauri, windowCtl } from "@blueprint/shared/native";
import { useOverlay, openMenu } from "@blueprint/shared/services";
import { usePrefs } from "@blueprint/settings/prefs";
import { useUpdates } from "@blueprint/updater/updater";
import { resolveTheme } from "@blueprint/themes/theme";
import { zoomFactor } from "@blueprint/ui/popover";
import {
  CountBadge, useFlip, useGlide, useLongPress, usePill, type NavGroup, type NavItem,
} from "./nav-model";

export { CountBadge };

/* ───────────── Theme toggle (shared by every bar) ───────────── */
export function toggleTheme() {
  usePrefs.getState().set("theme", resolveTheme(usePrefs.getState().theme) === "dark" ? "light" : "dark");
}

export function ThemeIcon({ className }: { className?: string }) {
  const theme = usePrefs((s) => s.theme);
  const dark = resolveTheme(theme) === "dark";
  const I: LucideIcon = dark ? Sun : Moon;
  return <I key={dark ? "sun" : "moon"} className={cn("u-pop", className)} />;
}

/* ───────────── One navigation item (all three variants) ───────────── */
type Variant = "top" | "side" | "dock";

interface NavItemProps extends Omit<NavItem, "onSelect"> {
  variant: Variant;
  group?: string;
  mini?: boolean;
  active: boolean;
  compact?: boolean;
  tight?: boolean;
  onSelect: (id: string) => void;
  /** When false, the item cannot be hidden in arrange mode (pinned items). */
  hideable?: boolean;
}

/** Icon in a nav item. A lucide element gets the classes itself (same markup as UniArchive); anything else is wrapped. */
export function NavIcon({ icon, className }: { icon: ReactNode; className: string }) {
  if (isValidElement<{ className?: string }>(icon)) {
    return cloneElement(icon, { className: cn(className, icon.props.className) });
  }
  return <span className={cn("shrink-0 [&_svg]:size-4", className)}>{icon}</span>;
}

export function NavButton(p: NavItemProps) {
  const { id, label, icon, badge, variant, group, mini, active, compact, tight, onSelect, hideable = !p.pinned } = p;
  const arrange = useOverlay((s) => s.arrange);
  const setOverlay = useOverlay((s) => s.set);
  const t = useT();
  const lp = useLongPress(() => setOverlay({ arrange: true }));
  const setNav = usePrefs((s) => s.setNav);

  const hide = () => {
    const nav = usePrefs.getState().nav;
    if (!nav.hidden.includes(id)) setNav({ hidden: [...nav.hidden, id] });
  };

  // Drag inside a group (arrange mode only).
  const dragProps = group && arrange
    ? {
        draggable: true,
        onDragStart: (e: React.DragEvent) => {
          e.dataTransfer.effectAllowed = "move";
          e.dataTransfer.setData("text/x-nav", id);
          (window as unknown as { __navDrag?: string }).__navDrag = `${group}:${id}`;
        },
        onDragOver: (e: React.DragEvent) => { if (e.dataTransfer.types.includes("text/x-nav")) e.preventDefault(); },
        onDragEnter: (e: React.DragEvent) => {
          e.preventDefault();
          const src = (window as unknown as { __navDrag?: string }).__navDrag;
          if (!src) return;
          const [g, from] = src.split(":");
          if (g !== group || from === id) return;
          const nav = usePrefs.getState().nav;
          const order = [...nav.order];
          const a = order.indexOf(from), b = order.indexOf(id);
          if (a < 0 || b < 0) return;
          [order[a], order[b]] = [order[b], order[a]];
          setNav({ order });
        },
        onDrop: (e: React.DragEvent) => e.preventDefault(),
      }
    : {};

  const common = {
    "data-nav": id,
    "data-active": active || undefined,
    "aria-current": active ? ("page" as const) : undefined,
    "aria-label": label,
    title: mini || variant === "dock" || (compact && !active) ? label : undefined,
    onClick: (e: React.MouseEvent) => {
      if (lp.firedRef.current?.fired) { e.preventDefault(); lp.firedRef.current = null; return; }
      if (!arrange) onSelect(id);
    },
    onContextMenu: (e: React.MouseEvent) =>
      openMenu(e, [
        { label: t("common.open"), run: () => onSelect(id) },
        ...(group && hideable ? [{ label: t("nav.hide"), icon: <EyeOff />, run: hide }] : []),
        { label: t("nav.arrange"), run: () => setOverlay({ arrange: true }) },
      ]),
    ...(group ? lp.handlers : {}),
  };

  const ring = lp.progress > 0.12 && (
    <span className="press-ring pointer-events-none absolute -inset-1 rounded-[inherit]" style={{ ["--p" as string]: lp.progress }} />
  );
  const hideBtn = arrange && hideable && (
    <span
      role="button"
      aria-label={t("nav.hide")}
      title={t("nav.hide")}
      onClick={(e) => { e.stopPropagation(); hide(); }}
      className="u-pop absolute -top-1.5 -start-1.5 z-10 grid size-4 place-items-center rounded-full bg-danger text-white shadow"
    >
      <X className="size-2.5" strokeWidth={3} />
    </span>
  );
  const dragStart = dragProps.onDragStart;

  if (variant === "top") {
    return (
      <div data-flip={id} className="relative shrink-0" {...dragProps} onDragStart={(e) => { (window as unknown as { __navDrag?: string }).__navDrag = `${group}:${id}`; dragStart?.(e); }}>
        <button
          type="button"
          {...common}
          className={cn(
            "group relative z-[1] flex items-center rounded-md py-1.5 whitespace-nowrap",
            tight ? "gap-1 px-[7px] text-[12px]" : "gap-1.5 px-2.5 text-[12.5px]",
            "outline-none transition-colors duration-150 focus-visible:ring-2 focus-visible:ring-accent-on-dark/60",
            active ? "font-semibold text-sidebar-strong" : "text-sidebar-fg hover:text-sidebar-strong",
            arrange && "u-jiggle",
          )}
        >
          {ring}
          <NavIcon icon={icon} className={cn("size-4 shrink-0 transition-colors duration-150", active ? "text-accent-on-dark" : "text-sidebar-muted group-hover:text-sidebar-fg")} />
          {(!compact || active) && <span className={compact ? "u-nav-label" : undefined}>{label}</span>}
          {!!badge && <CountBadge n={badge} />}
          {hideBtn}
        </button>
      </div>
    );
  }

  if (variant === "side") {
    return (
      <div data-flip={id} className="relative" {...dragProps} onDragStart={(e) => { (window as unknown as { __navDrag?: string }).__navDrag = `${group}:${id}`; dragStart?.(e); }}>
        <button
          type="button"
          {...common}
          className={cn(
            "group relative z-[1] flex w-full items-center gap-3 rounded-md py-2 text-[13.5px] outline-none transition-colors duration-150 focus-visible:ring-2 focus-visible:ring-accent-on-dark/60",
            mini ? "justify-center px-0" : "ps-3 pe-2",
            active ? "font-semibold text-sidebar-strong" : "text-sidebar-fg hover:text-sidebar-strong",
            arrange && "u-jiggle",
          )}
        >
          {ring}
          <span className="relative shrink-0">
            <NavIcon icon={icon} className={cn(mini ? "size-[18px]" : "size-4", "transition-colors duration-150", active ? "text-accent-on-dark" : "text-sidebar-muted group-hover:text-sidebar-fg")} />
            {mini && !!badge && <CountBadge n={badge} mini />}
          </span>
          {!mini && (
            <>
              <span className="u-nav-label min-w-0 flex-1 truncate text-start">{label}</span>
              {!!badge && <CountBadge n={badge} />}
              <span className={cn(
                "size-[11px] shrink-0 rounded-full border-[1.5px] transition-[transform,background-color,border-color] duration-300 [transition-timing-function:var(--ease-spring)]",
                active ? "scale-110 border-accent-on-dark bg-accent-on-dark" : "border-sidebar-muted/60 bg-transparent",
              )} />
            </>
          )}
          {hideBtn}
        </button>
      </div>
    );
  }

  // dock
  return (
    <div data-flip={id} data-dock-tile className="relative flex flex-col items-center" {...dragProps} onDragStart={(e) => { (window as unknown as { __navDrag?: string }).__navDrag = `${group}:${id}`; dragStart?.(e); }}>
      <button
        type="button"
        {...common}
        data-dock-face
        className={cn(
          "group relative grid size-11 place-items-center rounded-2xl outline-none transition-colors duration-150 focus-visible:ring-2 focus-visible:ring-accent-on-dark/60 will-change-transform",
          active ? "bg-accent text-accent-fg" : "bg-[color-mix(in_srgb,var(--sidebar)_86%,white)] text-sidebar-fg hover:bg-[color-mix(in_srgb,var(--sidebar)_76%,white)] hover:text-sidebar-strong",
          arrange && "u-jiggle",
        )}
      >
        {ring}
        <NavIcon icon={icon} className="size-5" />
        {!!badge && <CountBadge n={badge} mini />}
        {hideBtn}
      </button>
      {!mini && <span className="mt-1 max-w-[72px] truncate text-[10.5px] text-sidebar-muted">{label}</span>}
      <span className={cn("mt-1 size-1 rounded-full bg-accent-on-dark transition-opacity duration-200", active ? "opacity-100" : "opacity-0")} />
    </div>
  );
}

/* ───────────── Arrange mode helpers ───────────── */
/** Leaves arrange mode on Esc or on a click outside the bar. Returns whether arrange is on. */
function useArrangeExit(ref: RefObject<HTMLElement | null>) {
  const arrange = useOverlay((s) => s.arrange);
  const set = useOverlay((s) => s.set);
  useEffect(() => {
    if (!arrange) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && set({ arrange: false });
    const down = (e: PointerEvent) => { if (!ref.current?.contains(e.target as Node)) set({ arrange: false }); };
    window.addEventListener("keydown", key);
    document.addEventListener("pointerdown", down, true);
    return () => { window.removeEventListener("keydown", key); document.removeEventListener("pointerdown", down, true); };
  }, [arrange, set, ref]);
  return arrange;
}

function ArrangeHint() {
  const t = useT();
  const seen = usePrefs((s) => s.nav.hintSeen);
  const setNav = usePrefs((s) => s.setNav);
  if (seen) return null;
  return (
    <div className="u-rise no-print fixed bottom-5 left-1/2 z-[930] flex -translate-x-1/2 items-center gap-3 rounded-full border border-border bg-surface py-1.5 ps-4 pe-1.5 text-[12.5px] shadow-xl">
      {t("nav.arrangeHint")}
      <button type="button" onClick={() => setNav({ hintSeen: true })} className="u-press rounded-full bg-accent px-3 py-1 text-[12px] font-semibold text-accent-fg hover:bg-accent-hover">
        {t("nav.gotIt")}
      </button>
    </div>
  );
}

/** Button that appears in arrange mode and leaves it. */
function DoneButton({ className }: { className?: string }) {
  const t = useT();
  const set = useOverlay((s) => s.set);
  return (
    <button type="button" onClick={() => set({ arrange: false })} className={cn("u-pop u-press rounded-md bg-accent px-3 py-1.5 text-[12.5px] font-semibold text-accent-fg hover:bg-accent-hover", className)}>
      {t("nav.done")}
    </button>
  );
}

/** Tool button (search, theme, update) used in the bars. */
export function ToolButton({ title, onClick, children, className }: { title: string; onClick: () => void; children: ReactNode; className?: string }) {
  return (
    <button type="button" title={title} aria-label={title} onClick={onClick} className={cn("u-press grid size-9 shrink-0 place-items-center rounded-md text-sidebar-fg transition-colors hover:bg-sidebar-2 hover:text-sidebar-strong [&_svg]:size-4", className)}>
      {children}
    </button>
  );
}

/* ───────────── Shared props ───────────── */
export interface BarProps {
  groups: NavGroup[];
  active: string;
  onSelect: (id: string) => void;
  /** Optional logo area. Leave it out: the logo belongs to the splash screen, not to the bars. */
  brand?: ReactNode;
  /** App name, version and tagline. Every bar draws its default brand from this (same markup as UniArchive). */
  identity?: { name: string; version: string; tagline?: string };
  /** Right-hand tools in the bar. The kit adds theme toggle and an update button; pass search here. */
  toolbar?: ReactNode;
  /** Optional item shown after the groups (for example a pinned document). */
  pinned?: NavItem | null;
}

/* ───────────── Top bar ───────────── */
/** Default brand: app name in bold, version under it. Same markup as UniArchive's top bar. */
export function AppBrand({ name, version }: { name: string; version: string }) {
  return (
    <>
      <span data-tauri-drag-region className="font-display text-[18px] font-bold tracking-tight text-sidebar-strong">{name}</span>
      <span data-tauri-drag-region className="tabular mt-0.5 text-[9.5px] text-sidebar-muted" dir="ltr" style={{ textAlign: "start" }}>v{version}</span>
    </>
  );
}

export function TopBar({ groups, active, onSelect, brand, identity, toolbar, pinned, auto }: BarProps & { auto?: boolean }) {
  const t = useT();
  const ref = useRef<HTMLElement>(null);
  const navRef = useRef<HTMLElement>(null);
  const arrange = useArrangeExit(ref);
  const lang = usePrefs((s) => s.lang);
  const order = JSON.stringify(groups.map((g) => g.items.map((i) => i.id)));
  // Level 0 = normal. The bar tightens step by step when items do not fit: 1 tighter spacing,
  // 2 the "system" group becomes icons, 3 the first group too, 4 every idle item becomes an icon.
  const [level, setLevel] = useState(0);
  const widths = useRef<number[]>([]);
  useLayoutEffect(() => {
    const n = navRef.current;
    if (!n) return;
    const check = () => {
      if (n.scrollWidth > n.clientWidth + 1 && level < 4) {
        widths.current[level] = n.scrollWidth;
        setLevel(level + 1);
      } else if (level > 0 && n.clientWidth >= (widths.current[level - 1] ?? Infinity) + 8) setLevel(level - 1);
    };
    check();
    const ro = new ResizeObserver(check);
    ro.observe(n);
    return () => ro.disconnect();
  }, [level, order, lang, !!pinned]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { setLevel(0); widths.current = []; }, [order, lang]);
  const tight = level >= 1;
  const compact = level >= 4;
  const box = usePill(navRef, active, [order, lang, !!pinned, arrange, level]);
  const glide = useGlide();
  useFlip(navRef, order);

  return (
    <header
      ref={ref}
      data-tauri-drag-region
      className="chrome no-print relative z-30 flex h-14 w-full shrink-0 select-none items-center gap-3 bg-sidebar pe-2 text-sidebar-fg"
      style={{ viewTransitionName: auto ? undefined : "nav-top", paddingRight: windowControlsWidth() ? windowControlsWidth() + 12 : 0 }}
    >
      <div className="absolute right-0 top-0 z-40" dir="rtl"><WindowButtons height={56} /></div>
      {(brand || identity) && <div data-tauri-drag-region className="flex shrink-0 flex-col leading-none">{brand ?? <AppBrand name={identity!.name} version={identity!.version} />}</div>}
      <nav ref={navRef} data-tauri-drag-region className="bar-scroll no-scrollbar relative flex h-full min-w-0 flex-1 items-center overflow-x-auto">
        {box && (
          <span aria-hidden className="pointer-events-none absolute rounded-md bg-sidebar-2" style={{ left: box.x, width: box.w, top: box.y - 2, height: box.h + 4, transition: glide ? "left 320ms var(--ease-out), width 320ms var(--ease-out)" : "none" }}>
            <span className="absolute inset-x-2 bottom-0 h-[3px] rounded-full bg-accent-on-dark" />
          </span>
        )}
        {groups.map((g, gi) => (
          <div key={g.id} data-tauri-drag-region className="flex items-center">
            {gi > 0 && <span className={cn("h-5 w-px shrink-0 bg-white/10", tight ? "mx-1" : "mx-1.5")} />}
            {g.items.map((it) => (
              <NavButton key={it.id} {...it} variant="top" group={g.id} active={active === it.id} onSelect={onSelect} tight={tight}
                compact={!arrange && (compact || (level >= 2 && gi >= groups.length - 1) || (level >= 3 && gi === 0))} />
            ))}
          </div>
        ))}
        {pinned && (
          <div data-tauri-drag-region className="flex items-center">
            <span className="mx-1.5 h-5 w-px shrink-0 bg-white/10" />
            <NavButton {...pinned} icon={pinned.icon ?? <Pin />} variant="top" active={active === pinned.id} onSelect={onSelect} tight={tight} compact={compact} hideable={false} />
          </div>
        )}
        <span data-tauri-drag-region className="h-full min-w-4 flex-1" />
      </nav>
      {arrange && <DoneButton />}
      <UpdateButton />
      <ToolButton title={`${t("common.search")} (Ctrl K)`} onClick={() => useOverlay.getState().set({ palette: true })}><Search /></ToolButton>
      {toolbar}
      <ToolButton title={resolveTheme(usePrefs.getState().theme) === "dark" ? t("nav.themeLight") : t("nav.themeDark")} onClick={toggleTheme}>
        <ThemeIcon />
      </ToolButton>
      <ArrangeHint />
    </header>
  );
}

/** Update button: shown only when the updater (GITHUB-UPDATER) has found a newer version. */
export function UpdateButton({ onOpen }: { onOpen?: () => void }) {
  const t = useT();
  const avail = useUpdates((s) => s.available);
  if (!avail) return null;
  return (
    <ToolButton title={`${t("nav.updateAvailable")} (${avail})`} onClick={() => onOpen?.()} className="text-accent-on-dark">
      <ArrowDownCircle className="u-pop" />
    </ToolButton>
  );
}

/* ───────────── Side bar (start or end) ───────────── */
export function SideBar({ side, groups, active, onSelect, brand, identity, toolbar, pinned, auto }: BarProps & { side: "start" | "end"; auto?: boolean }) {
  const t = useT();
  const ref = useRef<HTMLElement>(null);
  const navRef = useRef<HTMLDivElement>(null);
  const arrange = useArrangeExit(ref);
  const nav = usePrefs((s) => s.nav);
  const setNav = usePrefs((s) => s.setNav);
  const lang = usePrefs((s) => s.lang);
  const mini = nav.size === "mini";
  const width = mini ? 68 : nav.width;
  const order = JSON.stringify(groups.map((g) => g.items.map((i) => i.id)));
  const box = usePill(navRef, active, [order, lang, mini, !!pinned, arrange, width]);
  const glide = useGlide();
  useFlip(navRef, order);

  // Drag the inner edge to resize. Below 150 px the bar switches to mini.
  const onResize = (e: React.PointerEvent) => {
    e.preventDefault();
    const el = ref.current!;
    const rect = el.getBoundingClientRect();
    const z = usePrefs.getState().zoom / 100;
    const atLeft = rect.left < window.innerWidth / 2;
    const move = (ev: PointerEvent) => {
      const w = (atLeft ? ev.clientX - rect.left : rect.right - ev.clientX) / z;
      const cur = usePrefs.getState().nav;
      if (w < 150) { if (cur.size !== "mini") setNav({ size: "mini" }); }
      else setNav({ size: cur.size === "mini" ? "full" : cur.size, width: Math.round(Math.max(200, Math.min(340, w))) });
    };
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); document.body.style.cursor = ""; };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    document.body.style.cursor = "col-resize";
  };

  return (
    <aside
      ref={ref}
      className="chrome no-print relative z-30 flex h-full shrink-0 select-none flex-col bg-sidebar text-sidebar-fg transition-[width] duration-300 ease-out"
      style={{ width, viewTransitionName: auto ? undefined : side === "start" ? (lang === "ar" ? "nav-right" : "nav-left") : lang === "ar" ? "nav-left" : "nav-right" }}
    >
      <div className={cn("shrink-0", mini ? "px-2 pt-5 pb-4 text-center" : "px-5 pt-6 pb-5")}>
        {brand ?? (identity && (mini ? (
          <div className="font-display text-[19px] font-bold text-sidebar-strong">{identity.name.charAt(0)}</div>
        ) : (
          <>
            <div className="font-display text-[19px] font-bold leading-tight text-sidebar-strong">{identity.name}</div>
            {identity.tagline && <div className="u-nav-label mt-0.5 text-[11.5px] text-sidebar-muted">{identity.tagline}</div>}
          </>
        )))}
      </div>
      <div className="shrink-0 px-3">
        <button
          type="button"
          title={mini ? t("common.search") : undefined}
          onClick={() => useOverlay.getState().set({ palette: true })}
          className={cn("u-press flex w-full items-center gap-2 rounded-md border border-white/[0.07] bg-sidebar-2/60 py-2 text-[12.5px] text-sidebar-muted transition-colors hover:text-sidebar-fg", mini ? "justify-center" : "px-2.5")}
        >
          <Search className="size-3.5 shrink-0" />
          {!mini && (
            <>
              <span className="u-nav-label flex-1 text-start">{t("nav.search")}</span>
              <kbd className="!border-white/10 !bg-transparent !text-sidebar-muted">Ctrl K</kbd>
            </>
          )}
        </button>
        {toolbar}
      </div>
      <div ref={navRef} className="bar-scroll relative min-h-0 flex-1 overflow-y-auto px-3 pb-4">
        {box && (
          <span aria-hidden className="pointer-events-none absolute rounded-md bg-sidebar-2" style={{ top: box.y, height: box.h, insetInline: 12, transition: glide ? "top 320ms var(--ease-out), height 320ms var(--ease-out)" : "none" }}>
            <span className="absolute inset-y-2 start-0 w-[3px] rounded-full bg-accent-on-dark" />
          </span>
        )}
        {groups.map((g) => (
          <div key={g.id} className="mt-5">
            {mini
              ? <div className="mx-2 mb-2 h-px bg-white/10" />
              : g.title && <div className="u-nav-label px-3 pb-2 text-[11px] font-semibold tracking-wide text-sidebar-muted">{g.title}</div>}
            <div className="flex flex-col gap-0.5">
              {g.items.map((it) => (
                <NavButton key={it.id} {...it} variant="side" mini={mini} group={g.id} active={active === it.id} onSelect={onSelect} />
              ))}
            </div>
          </div>
        ))}
        {pinned && (
          <div className="mt-5">
            <NavButton {...pinned} icon={pinned.icon ?? <Pin />} variant="side" mini={mini} active={active === pinned.id} onSelect={onSelect} hideable={false} />
          </div>
        )}
      </div>
      <div className={cn("flex shrink-0 items-center gap-1 border-t border-white/[0.07] py-3", mini ? "flex-col px-2" : "px-4")}>
        {arrange && <DoneButton />}
        <UpdateButton />
        <ToolButton title={resolveTheme(usePrefs.getState().theme) === "dark" ? t("nav.themeLight") : t("nav.themeDark")} onClick={toggleTheme}>
          <ThemeIcon />
        </ToolButton>
        {!mini && identity && <span className="tabular ms-auto text-[11px] text-sidebar-muted" dir="ltr">v{identity.version}</span>}
      </div>
      {!auto && (
        <div
          onPointerDown={onResize}
          onDoubleClick={() => setNav({ size: mini ? "full" : "mini" })}
          className={cn("absolute inset-y-0 z-10 w-2 cursor-col-resize transition-colors hover:bg-accent-on-dark/20", side === "start" ? "-end-1" : "-start-1")}
        />
      )}
      <ArrangeHint />
    </aside>
  );
}

/* ───────────── Dock (bottom) with magnification ───────────── */
export const TILE = 44;
export const RADIUS = 140;
export const MAX_SCALE = 1.36;

export function Dock({ groups, active, onSelect, brand, identity, toolbar, pinned, auto }: BarProps & { auto?: boolean }) {
  const t = useT();
  const ref = useRef<HTMLDivElement>(null);
  const rowRef = useRef<HTMLDivElement>(null);
  const arrange = useArrangeExit(ref);
  const mini = usePrefs((s) => s.nav.size === "mini");
  const order = JSON.stringify(groups.map((g) => g.items.map((i) => i.id)));
  useFlip(rowRef, order);

  // Magnification: measure centres at rest, then ease each tile's scale toward a cosine bump under the pointer.
  useEffect(() => {
    const row = rowRef.current;
    if (!row) return;
    let tiles: HTMLElement[] = [];
    let centers: number[] = [];
    let cur: number[] = [];
    let pointer: number | null = null;
    let raf = 0;
    const reduce = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;
    const measure = () => {
      tiles = Array.from(row.querySelectorAll<HTMLElement>("[data-dock-tile]"));
      tiles.forEach((el) => { el.style.transform = ""; (el.querySelector("[data-dock-face]") as HTMLElement).style.transform = ""; });
      const z = usePrefs.getState().zoom / 100;
      centers = tiles.map((el) => { const r = el.getBoundingClientRect(); return (r.left + r.width / 2) / z; });
      cur = tiles.map(() => 1);
    };
    const frame = () => {
      let moving = false;
      const target = centers.map((c) => {
        if (pointer === null || reduce()) return 1;
        const d = Math.abs(pointer - c);
        return d < RADIUS ? 1 + (MAX_SCALE - 1) * ((Math.cos((d / RADIUS) * Math.PI) + 1) / 2) : 1;
      });
      cur = cur.map((v, i) => {
        const n = v + (target[i] - v) * 0.24;
        if (Math.abs(n - target[i]) > 0.001) moving = true;
        return Math.abs(n - target[i]) < 0.001 ? target[i] : n;
      });
      const grow = cur.map((s) => (s - 1) * TILE);
      const idx = centers.map((_, i) => i).sort((a, b) => centers[a] - centers[b]);
      idx.forEach((i, k) => {
        let shift = 0;
        for (let m = 0; m < idx.length; m++) {
          if (m === k) continue;
          const g = grow[idx[m]] / 2;
          shift += m < k ? g : -g;
        }
        shift *= 1.3;
        tiles[i].style.transform = `translateX(${shift.toFixed(2)}px)`;
        (tiles[i].querySelector("[data-dock-face]") as HTMLElement).style.transform = `scale(${cur[i].toFixed(4)})`;
      });
      raf = moving ? requestAnimationFrame(frame) : 0;
    };
    const kick = () => { if (!raf) raf = requestAnimationFrame(frame); };
    const z = () => usePrefs.getState().zoom / 100;
    const onMove = (e: PointerEvent) => { pointer = e.clientX / z(); kick(); };
    const onLeave = () => { pointer = null; kick(); };
    measure();
    row.addEventListener("pointermove", onMove);
    row.addEventListener("pointerleave", onLeave);
    const ro = new ResizeObserver(() => { if (pointer === null && !raf) measure(); });
    ro.observe(row);
    window.addEventListener("resize", measure);
    return () => {
      cancelAnimationFrame(raf);
      row.removeEventListener("pointermove", onMove);
      row.removeEventListener("pointerleave", onLeave);
      ro.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [order, mini, !!pinned, arrange]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div
      ref={ref}
      className="chrome no-print pointer-events-auto flex select-none items-end gap-2 rounded-[22px] border border-white/10 bg-sidebar px-3 pt-2 text-sidebar-fg shadow-2xl"
      style={{ viewTransitionName: auto ? undefined : "nav-bottom" }}
    >
      {(brand || identity) && (
        <div className="flex shrink-0 flex-col justify-center self-center pe-2 ps-1">
          {brand ?? (
            <>
              <span className="font-display text-[15px] font-bold leading-tight text-sidebar-strong">{identity!.name}</span>
              <span className="tabular text-[9.5px] text-sidebar-muted" dir="ltr">v{identity!.version}</span>
            </>
          )}
        </div>
      )}
      <div ref={rowRef} className="flex items-end gap-2 px-5 py-2">
        {groups.map((g, gi) => (
          <div key={g.id} className="flex items-end gap-2">
            {gi > 0 && <span className="mb-6 h-8 w-px self-end bg-white/10" />}
            {g.items.map((it) => (
              <NavButton key={it.id} {...it} variant="dock" mini={mini} group={g.id} active={active === it.id} onSelect={onSelect} />
            ))}
          </div>
        ))}
        {pinned && (
          <>
            <span className="mb-6 h-8 w-px self-end bg-white/10" />
            <NavButton {...pinned} icon={pinned.icon ?? <Pin />} variant="dock" mini={mini} active={active === pinned.id} onSelect={onSelect} hideable={false} />
          </>
        )}
      </div>
      <div className="flex shrink-0 flex-col items-center gap-1 self-center pb-2">
        {arrange ? <DoneButton /> : <div className="flex gap-1"><UpdateButton /><ToolButton title={`${t("common.search")} (Ctrl K)`} onClick={() => useOverlay.getState().set({ palette: true })}><Search /></ToolButton>{toolbar}<ToolButton title={resolveTheme(usePrefs.getState().theme) === "dark" ? t("nav.themeLight") : t("nav.themeDark")} onClick={toggleTheme}><ThemeIcon /></ToolButton></div>}
      </div>
      <ArrangeHint />
    </div>
  );
}

/* ───────────── Window chrome for the desktop app ───────────── */
/** Frameless title bar: window buttons on the start edge, drag region everywhere else. */
export function TitleBar({ name, version }: { name: string; version: string }) {
  return (
    <div data-tauri-drag-region className="chrome no-print relative flex h-8 shrink-0 select-none items-center gap-2 bg-sidebar ps-3 text-sidebar-fg" style={{ paddingRight: windowControlsWidth() + 8 }}>
      <div className="absolute right-0 top-0 z-40" dir="rtl"><WindowButtons height={32} /></div>
      <span data-tauri-drag-region className="font-display text-[12.5px] font-bold text-sidebar-strong">{name}</span>
      <span data-tauri-drag-region className="tabular text-[11px] text-sidebar-muted" dir="ltr">v{version}</span>
      <span data-tauri-drag-region className="h-full flex-1" />
    </div>
  );
}

/** Two overlapping squares: Windows' "restore down" glyph. */
function RestoreIcon() {
  return (
    <svg viewBox="0 0 16 16" className="size-[13px]" fill="none" stroke="currentColor" strokeWidth="1.5">
      <rect x="2" y="5" width="9" height="9" rx="1" />
      <path d="M5 5V3a1 1 0 0 1 1-1h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-2" />
    </svg>
  );
}

/** Close, maximise and minimise. Hidden outside the desktop app (shown in dev so the layout can be checked). */
export function WindowButtons({ height = 56 }: { height?: number }) {
  const t = useT();
  const [max, setMax] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    let un: (() => void) | undefined;
    const sync = () => windowCtl.isMaximized().then(setMax);
    sync();
    windowCtl.onResized(sync).then((u) => (un = u));
    return () => un?.();
  }, []);
  if (!isTauri && !import.meta.env.DEV) return null;
  const base = "u-press grid w-[46px] place-items-center text-sidebar-fg transition-colors duration-150 hover:bg-white/10 hover:text-sidebar-strong";
  return (
    <div className="flex shrink-0 items-stretch self-stretch" style={{ height }}>
      <button type="button" title={t("win.close")} aria-label={t("win.close")} className={cn(base, "hover:bg-[#c42b1c] hover:text-white")} onClick={() => windowCtl.close()}>
        <X className="size-4" strokeWidth={1.5} />
      </button>
      <button type="button" title={max ? t("win.restore") : t("win.maximize")} aria-label={max ? t("win.restore") : t("win.maximize")} className={base} onClick={() => windowCtl.toggleMaximize()}>
        {max ? <RestoreIcon /> : <Square className="size-[13px]" strokeWidth={1.5} />}
      </button>
      <button type="button" title={t("win.minimize")} aria-label={t("win.minimize")} className={base} onClick={() => windowCtl.minimize()}>
        <Minus className="size-4" strokeWidth={1.5} />
      </button>
      <span className="my-auto ms-1 h-5 w-px bg-white/10" />
    </div>
  );
}

/** Width of the three window buttons, so the bar can leave room for them. 0 outside the desktop app. */
export function windowControlsWidth() {
  const dev = !!(import.meta as unknown as { env?: { DEV?: boolean } }).env?.DEV;
  return isTauri || dev ? 143 : 0; // 3 × 46px buttons + the 5px separator
}

/* ───────────── Auto-hide wrapper: off-screen until the pointer reaches the edge ───────────── */
export function AutoHide({ edge, children }: { edge: "top" | "bottom" | "left" | "right"; children: ReactNode }) {
  const [shown, setShown] = useState(false);
  const timer = useRef(0);
  useEffect(() => {
    const move = (e: PointerEvent) => {
      const z = zoomFactor();
      const x = e.clientX, y = e.clientY, w = window.innerWidth, h = window.innerHeight;
      const near = edge === "top" ? y < (isTauri ? 32 * z : 0) + 6 : edge === "bottom" ? y > h - 6 : edge === "left" ? x < 6 : x > w - 6;
      if (near) { window.clearTimeout(timer.current); setShown(true); }
    };
    window.addEventListener("pointermove", move);
    return () => window.removeEventListener("pointermove", move);
  }, [edge]);
  const hideSoon = () => { timer.current = window.setTimeout(() => { if (!useOverlay.getState().arrange) setShown(false); }, 400); };
  const off = { top: "translateY(-105%)", bottom: "translateY(120%)", left: "translateX(-105%)", right: "translateX(105%)" }[edge];
  const pos = { top: "top-0 inset-x-0", bottom: "bottom-3 inset-x-0 flex justify-center pointer-events-none", left: "left-0 inset-y-0", right: "right-0 inset-y-0" }[edge];
  const line = { top: "top-0 inset-x-0 h-[3px]", bottom: "bottom-0 inset-x-0 h-[3px]", left: "left-0 inset-y-0 w-[3px]", right: "right-0 inset-y-0 w-[3px]" }[edge];
  return (
    <>
      <div className={cn("no-print pointer-events-none fixed z-40 bg-accent transition-opacity duration-200", line, shown ? "opacity-0" : "opacity-70")} style={edge === "top" && isTauri ? { top: 32 } : undefined} />
      <div
        onPointerEnter={() => window.clearTimeout(timer.current)}
        onPointerLeave={hideSoon}
        className={cn("nav-auto fixed z-40", pos)}
        style={{ transform: shown ? "none" : off, opacity: shown ? 1 : 0, ...(edge === "top" && isTauri ? { top: 32 } : {}) }}
      >
        {children}
      </div>
    </>
  );
}
