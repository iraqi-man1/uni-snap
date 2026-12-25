import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Check, ChevronDown, Search, X } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { normalize } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";
import { Popover } from "./popover";

export interface Option<V extends string = string> {
  value: V;
  label: string;
  icon?: ReactNode;
  hint?: string;
  /** Indent level for tree-shaped lists. */
  depth?: number;
}

/** Custom listbox: type-ahead, arrow keys, Home/End, Enter, Esc, optional search box. */
export function Select<V extends string = string>({
  value, onChange, options, placeholder, className, clearable, searchable, size = "md", disabled, "aria-label": ariaLabel, id,
}: {
  value: V | null;
  onChange: (v: V | null) => void;
  options: Option<V>[];
  placeholder?: string;
  className?: string;
  clearable?: boolean;
  searchable?: boolean;
  size?: "sm" | "md";
  disabled?: boolean;
  "aria-label"?: string;
  id?: string;
}) {
  const t = useT();
  const btn = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [active, setActive] = useState(0);
  const lid = useId();
  const current = options.find((o) => o.value === value);
  const shown = useMemo(() => (q ? options.filter((o) => normalize(o.label).includes(normalize(q))) : options), [options, q]);
  const typeBuf = useRef({ s: "", t: 0 });

  useEffect(() => {
    if (open) {
      setQ("");
      setActive(Math.max(0, options.findIndex((o) => o.value === value)));
    }
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active, open]);

  const pick = (o: Option<V>) => {
    onChange(o.value);
    setOpen(false);
    btn.current?.focus();
  };

  const onKey = (e: KeyboardEvent) => {
    if (!open && (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      setOpen(true);
      return;
    }
    if (!open) return;
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(shown.length - 1, a + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
    else if (e.key === "Home") { e.preventDefault(); setActive(0); }
    else if (e.key === "End") { e.preventDefault(); setActive(shown.length - 1); }
    else if (e.key === "Enter") { e.preventDefault(); if (shown[active]) pick(shown[active]); }
    else if (e.key === "Tab") setOpen(false);
    else if (!searchable && e.key.length === 1) {
      const now = Date.now();
      typeBuf.current = { s: (now - typeBuf.current.t < 600 ? typeBuf.current.s : "") + e.key, t: now };
      const i = shown.findIndex((o) => normalize(o.label).startsWith(normalize(typeBuf.current.s)));
      if (i >= 0) setActive(i);
    }
  };

  return (
    <>
      <button
        id={id}
        ref={btn}
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={lid}
        aria-label={ariaLabel}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={onKey}
        className={cn(
          "u-press group flex w-full items-center gap-2 rounded-md border border-border-strong/80 bg-surface px-3 text-start text-sm text-fg outline-none hover:border-border-strong focus-visible:border-accent focus-visible:ring-2 focus-visible:ring-ring/40 disabled:opacity-50",
          open && "border-accent ring-2 ring-ring/40",
          size === "sm" ? "h-8 text-[13px]" : "h-9",
          className,
        )}
      >
        {current?.icon && <span className="shrink-0 [&_svg]:size-4">{current.icon}</span>}
        <span className={cn("min-w-0 flex-1 truncate", !current && "text-muted/80")}>{current?.label ?? placeholder ?? t("common.choose")}</span>
        {clearable && current && (
          <span
            role="button"
            tabIndex={-1}
            aria-label={t("common.clear")}
            onClick={(e) => { e.stopPropagation(); onChange(null); }}
            className="rounded p-0.5 text-muted hover:bg-surface-2 hover:text-fg"
          >
            <X className="size-3.5" />
          </span>
        )}
        <ChevronDown className={cn("size-4 shrink-0 text-muted transition-transform duration-200", open && "rotate-180")} />
      </button>
      <Popover anchor={btn} open={open} onClose={() => setOpen(false)} matchWidth width={200} className="overflow-hidden p-1">
        {searchable && (
          <div className="relative mb-1">
            <Search className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted" />
            <input
              autoFocus
              value={q}
              onChange={(e) => { setQ(e.target.value); setActive(0); }}
              onKeyDown={onKey}
              placeholder={t("common.search")}
              className="h-8 w-full rounded-md bg-surface-2 ps-8 pe-2 text-[13px] outline-none placeholder:text-muted/70"
            />
          </div>
        )}
        <div ref={list} id={lid} role="listbox" className="max-h-64 overflow-y-auto" tabIndex={-1} onKeyDown={onKey}>
          {shown.length === 0 && <div className="px-3 py-2 text-[13px] text-muted">{t("common.noResults")}</div>}
          {shown.map((o, i) => (
            <div
              key={o.value}
              data-i={i}
              role="option"
              aria-selected={o.value === value}
              onPointerEnter={() => setActive(i)}
              onClick={() => pick(o)}
              className={cn(
                "flex cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-[13px] transition-colors duration-100",
                i === active && "bg-surface-2",
                o.value === value && "font-semibold text-accent-strong",
              )}
              style={o.depth ? { paddingInlineStart: 10 + o.depth * 16 } : undefined}
            >
              {o.icon && <span className="shrink-0 [&_svg]:size-4">{o.icon}</span>}
              <span className="min-w-0 flex-1 truncate">{o.label}</span>
              {o.hint && <span className="text-[11.5px] text-muted">{o.hint}</span>}
              {o.value === value && <Check className="u-pop size-4 text-accent" />}
            </div>
          ))}
        </div>
      </Popover>
    </>
  );
}
