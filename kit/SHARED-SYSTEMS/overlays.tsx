/**
 * Global overlays, mounted once at the root of the app: toasts, confirm dialog, context menu,
 * custom tooltips, job bar, zoom indicator and the celebration card.
 */
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { cn } from "./utils";
import { useT } from "./i18n";
import { useConfirm, useJobs, useMenu, useOverlay, useToasts } from "./services";
import { Button } from "@blueprint/ui/button";
import { Dialog } from "@blueprint/ui/dialog";
import { Input } from "@blueprint/ui/input";
import { zoomFactor } from "@blueprint/ui/popover";

/* ───────────── Toasts ───────────── */
export function Toaster() {
  const { toasts, dismiss } = useToasts();
  const t = useT();
  const rtl = document.documentElement.dir === "rtl";
  return (
    <div className="no-print pointer-events-none fixed bottom-4 end-4 z-[950] flex w-[min(92vw,380px)] flex-col gap-2" aria-live="polite">
      {toasts.map((x) => {
        const Icon = x.tone === "success" ? CheckCircle2 : x.tone === "error" ? AlertCircle : Info;
        return (
          <div
            key={x.id}
            role={x.tone === "error" ? "alert" : "status"}
            className={cn("pointer-events-auto flex items-start gap-3 rounded-lg border border-border bg-surface px-3.5 py-3 shadow-xl", x.leaving ? "u-toast-out" : "u-toast-in")}
            style={{ ["--toast-out" as string]: rtl ? "-40px" : "40px" }}
          >
            <Icon className={cn("mt-0.5 size-[18px] shrink-0", x.tone === "success" && "text-success", x.tone === "error" && "text-danger", x.tone === "info" && "text-accent")} />
            <p className="min-w-0 flex-1 break-words text-[13px] leading-relaxed" dir="auto">{x.text}</p>
            {x.action && (
              <button type="button" onClick={() => { x.action!.run(); dismiss(x.id); }} className="u-press shrink-0 rounded-md px-2 py-0.5 text-[13px] font-semibold text-accent hover:bg-accent-soft">
                {x.action.label}
              </button>
            )}
            <button type="button" aria-label={t("common.close")} onClick={() => dismiss(x.id)} className="shrink-0 rounded p-0.5 text-muted hover:bg-surface-2 hover:text-fg">
              <X className="size-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}

/* ───────────── Confirm ───────────── */
export function ConfirmHost() {
  const { req, close } = useConfirm();
  const t = useT();
  const [typed, setTyped] = useState("");
  useEffect(() => setTyped(""), [req]);
  const blocked = !!req?.typeToConfirm && typed.trim() !== req.typeToConfirm;
  return (
    <Dialog
      open={!!req}
      onClose={() => close(false)}
      title={req?.title ?? ""}
      footer={
        <>
          <Button onClick={() => close(false)}>{t("common.cancel")}</Button>
          <Button variant={req?.danger ? "danger" : "primary"} disabled={blocked} onClick={() => close(true)} data-autofocus={!req?.typeToConfirm || undefined}>
            {req?.confirmLabel}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3 text-[13.5px] leading-relaxed text-muted">
        {req?.body}
        {req?.typeToConfirm && (
          <Input autoFocus value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={req.typeToConfirm} onKeyDown={(e) => e.key === "Enter" && !blocked && close(true)} />
        )}
      </div>
    </Dialog>
  );
}

/* ───────────── Context menu ───────────── */
export function ContextMenuHost() {
  const { x, y, items, close } = useMenu();
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: 0, top: 0, origin: "top left" });
  const [active, setActive] = useState(-1);

  useLayoutEffect(() => {
    if (!items || !ref.current) return;
    const z = zoomFactor();
    const w = ref.current.offsetWidth, h = ref.current.offsetHeight;
    const vw = window.innerWidth / z, vh = window.innerHeight / z;
    const rtl = document.documentElement.dir === "rtl";
    let left = x / z - (rtl ? w : 0);
    let top = y / z;
    let ox = rtl ? "right" : "left", oy = "top";
    if (left + w > vw - 6) { left = x / z - w; ox = "right"; }
    if (left < 6) { left = x / z; ox = "left"; }
    if (top + h > vh - 6) { top = Math.max(6, y / z - h); oy = "bottom"; }
    setPos({ left, top, origin: `${oy} ${ox}` });
    setActive(-1);
  }, [items, x, y]);

  useEffect(() => {
    if (!items) return;
    const off = (e: Event) => { if (!ref.current?.contains(e.target as Node)) close(); };
    const key = (e: KeyboardEvent) => {
      const real = items.filter((i): i is Exclude<typeof i, "sep"> => i !== "sep");
      if (e.key === "Escape") { e.stopPropagation(); close(); }
      else if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => (a + 1) % real.length); }
      else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => (a - 1 + real.length) % real.length); }
      else if (e.key === "Enter" && active >= 0) {
        e.preventDefault();
        const it = real[active];
        if (it && !it.disabled) { close(); it.run(); }
      }
    };
    document.addEventListener("pointerdown", off, true);
    document.addEventListener("keydown", key, true);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    document.addEventListener("scroll", close, true);
    return () => {
      document.removeEventListener("pointerdown", off, true);
      document.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      document.removeEventListener("scroll", close, true);
    };
  }, [items, close, active]);

  if (!items) return null;
  let idx = -1;
  return createPortal(
    <div
      ref={ref}
      role="menu"
      className="u-menu fixed z-[980] min-w-52 rounded-lg border border-border bg-surface p-1 text-fg shadow-xl"
      style={{ left: pos.left, top: pos.top, transformOrigin: pos.origin }}
      onContextMenu={(e) => e.preventDefault()}
    >
      {items.map((it, i) => {
        if (it === "sep") return <div key={i} className="my-1 h-px bg-border" />;
        idx++;
        const my = idx;
        return (
          <button
            key={i}
            type="button"
            role="menuitem"
            disabled={it.disabled}
            onPointerEnter={() => setActive(my)}
            onClick={() => { close(); it.run(); }}
            className={cn(
              "flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-start text-[13px] outline-none disabled:opacity-40 [&_svg]:size-4",
              active === my && (it.danger ? "bg-danger-soft" : "bg-surface-2"),
              it.danger ? "text-danger" : "text-fg",
            )}
          >
            <span className={cn("shrink-0", !it.danger && "text-muted")}>{it.icon}</span>
            <span className="flex-1">{it.label}</span>
            {it.shortcut && <span className="ms-6 text-[11px] text-muted" dir="ltr">{it.shortcut}</span>}
          </button>
        );
      })}
    </div>,
    document.body,
  );
}

/* ───────────── Tooltips: every [title] becomes a custom bubble ───────────── */
export function TooltipLayer() {
  const [tip, setTip] = useState<{ text: string; x: number; y: number; below: boolean } | null>(null);
  const timer = useRef<number>(0);
  const cur = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const hide = () => { window.clearTimeout(timer.current); cur.current = null; setTip(null); };
    const over = (e: PointerEvent) => {
      if (e.pointerType === "touch") return;
      const el = (e.target as HTMLElement | null)?.closest?.("[title],[data-tip]") as HTMLElement | null;
      if (!el) { if (cur.current) hide(); return; }
      // Move the native title away, so the browser's own tooltip never appears.
      if (el.hasAttribute("title")) {
        const v = el.getAttribute("title") ?? "";
        el.removeAttribute("title");
        if (v) el.dataset.tip = v;
      }
      if (!el.dataset.tip || cur.current === el) return;
      hide();
      cur.current = el;
      const target = el;
      timer.current = window.setTimeout(() => {
        if (cur.current !== target || !target.isConnected) return;
        const z = zoomFactor();
        const r = target.getBoundingClientRect();
        const below = r.top / z < 48;
        setTip({ text: target.dataset.tip!, x: (r.left + r.width / 2) / z, y: below ? r.bottom / z + 8 : r.top / z - 8, below });
      }, 420);
    };
    document.addEventListener("pointerover", over);
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("scroll", hide, true);
    window.addEventListener("blur", hide);
    document.addEventListener("keydown", hide);
    return () => {
      document.removeEventListener("pointerover", over);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("scroll", hide, true);
      window.removeEventListener("blur", hide);
      document.removeEventListener("keydown", hide);
    };
  }, []);

  const ref = useRef<HTMLDivElement>(null);
  const [shift, setShift] = useState(0);
  useLayoutEffect(() => {
    if (!tip || !ref.current) return;
    const w = ref.current.offsetWidth;
    const vw = window.innerWidth / zoomFactor();
    const left = tip.x - w / 2;
    setShift(left < 6 ? 6 - left : left + w > vw - 6 ? vw - 6 - (left + w) : 0);
  }, [tip]);

  if (!tip) return null;
  return createPortal(
    <div ref={ref} role="tooltip" dir="auto" className="tip-bubble" style={{ left: tip.x + shift, top: tip.y, translate: `-50% ${tip.below ? "0" : "-100%"}` }}>
      {tip.text}
    </div>,
    document.body,
  );
}

/* ───────────── Job bar: long tasks with progress, ETA and cancel ───────────── */
export function JobBar() {
  const jobs = useJobs((s) => s.jobs);
  const cancel = useJobs((s) => s.cancel);
  const t = useT();
  const [, force] = useState(0);
  useEffect(() => {
    if (!jobs.length) return;
    const i = window.setInterval(() => force((n) => n + 1), 1000);
    return () => window.clearInterval(i);
  }, [jobs.length]);
  if (!jobs.length) return null;
  return (
    <div className="no-print fixed bottom-4 start-4 z-[940] flex flex-col gap-2">
      {jobs.map((j) => {
        const pct = j.total ? Math.round((j.done / j.total) * 100) : 0;
        const el = (Date.now() - j.startedAt) / 1000;
        const left = j.done > 0 ? Math.max(0, Math.round((el / j.done) * (j.total - j.done))) : null;
        return (
          <div key={j.id} className="u-toast-in relative flex w-72 items-center gap-3 overflow-hidden rounded-full border border-border bg-surface py-2 ps-4 pe-2 shadow-xl">
            <div className="absolute inset-y-0 start-0 bg-accent-soft transition-[width] duration-300" style={{ width: `${pct}%` }} />
            <div className="u-shimmer absolute inset-x-5 bottom-0 h-[2px] overflow-hidden rounded-full bg-accent/50" />
            <div className="relative min-w-0 flex-1">
              <div className="truncate text-[12.5px] font-medium">{j.label}</div>
              <div className="tabular text-[11px] text-muted" dir="auto">
                <span dir="ltr">{pct}%</span>
                {left !== null && ` · ${t("job.left", { t: left > 60 ? `${Math.ceil(left / 60)} min` : `${left} s` })}`}
              </div>
            </div>
            <button type="button" onClick={() => cancel(j.id)} className="u-press relative rounded-full px-3 py-1 text-[12px] font-medium text-danger hover:bg-danger-soft">
              {t("job.cancel")}
            </button>
          </div>
        );
      })}
    </div>
  );
}

/* ───────────── Zoom indicator (shows after Ctrl + / Ctrl − ) ───────────── */
export function ZoomIndicator() {
  const [z, setZ] = useState<number | null>(null);
  useEffect(() => {
    let tm = 0;
    const on = (e: Event) => {
      setZ((e as CustomEvent<number>).detail);
      window.clearTimeout(tm);
      tm = window.setTimeout(() => setZ(null), 1000);
    };
    window.addEventListener("kit:zoom", on);
    return () => window.removeEventListener("kit:zoom", on);
  }, []);
  if (z === null) return null;
  return (
    <div key={z} className="u-pop-in no-print pointer-events-none fixed left-1/2 top-16 z-[960] -translate-x-1/2 rounded-full bg-[#0c0f14]/90 px-4 py-1.5 text-[13px] font-semibold text-white shadow-xl" dir="ltr">
      {z} %
    </div>
  );
}

/* ───────────── Celebration card (after a big job) ───────────── */
export function Celebrate() {
  const c = useOverlay((s) => s.celebrate);
  const set = useOverlay((s) => s.set);
  useEffect(() => {
    if (!c) return;
    const tm = window.setTimeout(() => set({ celebrate: null }), 3200);
    return () => window.clearTimeout(tm);
  }, [c, set]);
  if (!c) return null;
  return createPortal(
    <div className="fixed inset-0 z-[970] grid place-items-center bg-black/30 backdrop-blur-[2px]" onClick={() => set({ celebrate: null })} style={{ animation: "u-fade 200ms var(--ease-out) both" }}>
      <div className="u-pop flex w-[min(90vw,360px)] flex-col items-center gap-3 rounded-xl border border-border bg-surface px-8 py-8 text-center shadow-2xl">
        <div className="relative grid size-20 place-items-center">
          <span className="u-burst absolute inset-0 rounded-full bg-success/25" />
          <span className="u-ring absolute inset-0 rounded-full border-2 border-success" />
          <svg viewBox="0 0 40 40" className="relative size-12 text-success" fill="none" stroke="currentColor" strokeWidth="3.5" strokeLinecap="round" strokeLinejoin="round">
            <path d="M10 21l7 7 13-15" className="u-draw" />
          </svg>
        </div>
        <h3 className="font-display text-[18px] font-bold">{c.title}</h3>
        <p className="text-[13.5px] text-muted">{c.body}</p>
        {c.stats && (
          <div className="mt-1 grid w-full grid-cols-2 gap-2">
            {c.stats.map((s) => (
              <div key={s.label} className="rounded-lg bg-surface-2 px-3 py-2">
                <div className="tabular text-[22px] font-bold">{s.value}</div>
                <div className="text-[11.5px] text-muted">{s.label}</div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}

/** Mount everything above once, at the root of the app. */
export function OverlayHost() {
  return (
    <>
      <Toaster />
      <ConfirmHost />
      <ContextMenuHost />
      <TooltipLayer />
      <JobBar />
      <ZoomIndicator />
      <Celebrate />
    </>
  );
}
