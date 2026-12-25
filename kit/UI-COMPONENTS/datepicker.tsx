import { useMemo, useRef, useState } from "react";
import { CalendarDays, ChevronLeft, ChevronRight, X } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { dateFromIso, isoFromDate, todayISO } from "@blueprint/shared/utils";
import { fmtDate, useT } from "@blueprint/shared/i18n";
import { usePrefs } from "@blueprint/settings/prefs";
import { Popover } from "./popover";

/**
 * Calendar picker. The week starts on Saturday in Arabic (Iraq) and on Monday in English.
 * Values are ISO dates (YYYY-MM-DD). Click the month name to choose a year.
 */
export function DatePicker({ value, onChange, placeholder, clearable, className, size = "md", id, "aria-label": ariaLabel }: {
  value: string | null;
  onChange: (v: string | null) => void;
  placeholder?: string;
  clearable?: boolean;
  className?: string;
  size?: "sm" | "md";
  id?: string;
  "aria-label"?: string;
}) {
  const t = useT();
  const lang = usePrefs((s) => s.lang);
  const btn = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [view, setView] = useState(() => dateFromIso(value ?? todayISO()));
  const [mode, setMode] = useState<"days" | "years">("days");
  const firstDay = lang === "ar" ? 6 : 1;
  const locale = lang === "ar" ? "ar-u-nu-latn" : "en-GB";

  const weeks = useMemo(() => {
    const y = view.getFullYear(), m = view.getMonth();
    const first = new Date(y, m, 1);
    const offset = (first.getDay() - firstDay + 7) % 7;
    const start = new Date(y, m, 1 - offset);
    return Array.from({ length: 42 }, (_, i) => new Date(start.getFullYear(), start.getMonth(), start.getDate() + i));
  }, [view, firstDay]);

  const dayNames = useMemo(() => {
    const f = new Intl.DateTimeFormat(locale, { weekday: "short" });
    return Array.from({ length: 7 }, (_, i) => f.format(new Date(2024, 0, 7 + ((firstDay + i) % 7))));
  }, [locale, firstDay]);

  const monthLabel = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(view);
  const today = todayISO();
  const shift = (n: number) => setView((v) => new Date(v.getFullYear(), v.getMonth() + n, 1));
  const Prev = lang === "ar" ? ChevronRight : ChevronLeft;
  const Next = lang === "ar" ? ChevronLeft : ChevronRight;

  const choose = (d: Date) => {
    onChange(isoFromDate(d));
    setOpen(false);
    btn.current?.focus();
  };

  return (
    <>
      <button
        id={id}
        ref={btn}
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => {
          setView(dateFromIso(value ?? todayISO()));
          setMode("days");
          setOpen((o) => !o);
        }}
        className={cn(
          "u-press flex w-full items-center gap-2 rounded-md border border-border-strong/80 bg-surface px-3 text-start text-sm outline-none hover:border-border-strong focus-visible:border-accent focus-visible:ring-2 focus-visible:ring-ring/40",
          open && "border-accent ring-2 ring-ring/40",
          size === "sm" ? "h-8 text-[13px]" : "h-9",
          className,
        )}
      >
        <CalendarDays className="size-4 shrink-0 text-muted" />
        <span className={cn("tabular min-w-0 flex-1 truncate", !value && "text-muted/80")}>{value ? fmtDate(value, lang) : (placeholder ?? t("common.choose"))}</span>
        {clearable && value && (
          <span role="button" tabIndex={-1} aria-label={t("common.clear")} onClick={(e) => { e.stopPropagation(); onChange(null); }} className="rounded p-0.5 text-muted hover:bg-surface-2 hover:text-fg">
            <X className="size-3.5" />
          </span>
        )}
      </button>
      <Popover anchor={btn} open={open} onClose={() => setOpen(false)} width={284} className="p-3">
        <div className="mb-2 flex items-center justify-between gap-2">
          <button type="button" aria-label={t("common.back")} onClick={() => (mode === "days" ? shift(-1) : setView((v) => new Date(v.getFullYear() - 12, v.getMonth(), 1)))} className="u-press grid size-8 place-items-center rounded-md text-muted hover:bg-surface-2 hover:text-fg">
            <Prev className="size-4" />
          </button>
          <button type="button" onClick={() => setMode((m) => (m === "days" ? "years" : "days"))} className="u-press rounded-md px-2 py-1 text-[13.5px] font-semibold hover:bg-surface-2">
            {mode === "days" ? monthLabel : `${view.getFullYear() - 6} – ${view.getFullYear() + 5}`}
          </button>
          <button type="button" aria-label={t("common.forward")} onClick={() => (mode === "days" ? shift(1) : setView((v) => new Date(v.getFullYear() + 12, v.getMonth(), 1)))} className="u-press grid size-8 place-items-center rounded-md text-muted hover:bg-surface-2 hover:text-fg">
            <Next className="size-4" />
          </button>
        </div>
        {mode === "days" ? (
          <div role="grid" className="grid grid-cols-7 gap-0.5 text-center">
            {dayNames.map((d) => (
              <div key={d} className="pb-1 text-[11px] font-medium text-muted">{d}</div>
            ))}
            {weeks.map((d) => {
              const iso = isoFromDate(d);
              const inMonth = d.getMonth() === view.getMonth();
              const sel = iso === value;
              return (
                <button
                  key={iso}
                  type="button"
                  role="gridcell"
                  aria-selected={sel}
                  onClick={() => choose(d)}
                  className={cn(
                    "u-press tabular grid h-8 place-items-center rounded-md text-[12.5px] transition-colors",
                    !inMonth && "text-muted/50",
                    sel ? "bg-accent font-semibold text-accent-fg" : "hover:bg-surface-2",
                    !sel && iso === today && "font-semibold text-accent ring-1 ring-accent/40",
                  )}
                >
                  {d.getDate()}
                </button>
              );
            })}
          </div>
        ) : (
          <div className="grid grid-cols-3 gap-1">
            {Array.from({ length: 12 }, (_, i) => view.getFullYear() - 6 + i).map((y) => (
              <button
                key={y}
                type="button"
                onClick={() => { setView(new Date(y, view.getMonth(), 1)); setMode("days"); }}
                className={cn("u-press tabular h-9 rounded-md text-[13px] hover:bg-surface-2", y === view.getFullYear() && "bg-accent-soft font-semibold text-accent-strong")}
              >
                {y}
              </button>
            ))}
          </div>
        )}
        <div className="mt-2 flex justify-between border-t border-border pt-2">
          <button type="button" onClick={() => choose(new Date())} className="u-press rounded-md px-2 py-1 text-[12.5px] font-medium text-accent hover:bg-accent-soft">
            {t("common.today")}
          </button>
          {clearable && (
            <button type="button" onClick={() => { onChange(null); setOpen(false); }} className="u-press rounded-md px-2 py-1 text-[12.5px] text-muted hover:bg-surface-2">
              {t("common.clear")}
            </button>
          )}
        </div>
      </Popover>
    </>
  );
}
