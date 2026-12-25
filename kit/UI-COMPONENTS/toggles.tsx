import type { ReactNode } from "react";
import { Check, Minus } from "lucide-react";
import { cn } from "@blueprint/shared/utils";

export function Checkbox({ checked, onChange, label, indeterminate, className, "aria-label": ariaLabel, disabled }: {
  checked: boolean; onChange: (v: boolean) => void; label?: ReactNode; indeterminate?: boolean; className?: string; "aria-label"?: string; disabled?: boolean;
}) {
  const on = checked || indeterminate;
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={indeterminate ? "mixed" : checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={(e) => { e.stopPropagation(); onChange(!checked); }}
      className={cn("group inline-flex items-center gap-2 text-[13.5px] outline-none disabled:opacity-50", className)}
    >
      <span className={cn(
        "grid size-[18px] shrink-0 place-items-center rounded-[5px] border transition-[background-color,border-color,box-shadow] duration-150 group-focus-visible:ring-2 group-focus-visible:ring-ring/50",
        on ? "border-accent bg-accent text-accent-fg" : "border-border-strong bg-surface group-hover:border-muted",
      )}>
        {indeterminate ? <Minus className="u-pop size-3" strokeWidth={3} /> : checked ? <Check className="u-pop size-3" strokeWidth={3} /> : null}
      </span>
      {label}
    </button>
  );
}

export function Radio<V extends string>({ value, options, onChange, className }: {
  value: V; options: { value: V; label: ReactNode; hint?: ReactNode }[]; onChange: (v: V) => void; className?: string;
}) {
  return (
    <div role="radiogroup" className={cn("flex flex-col gap-2", className)}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button key={o.value} type="button" role="radio" aria-checked={on} onClick={() => onChange(o.value)} className="group flex items-start gap-2.5 text-start text-[13.5px] outline-none">
            <span className={cn("mt-0.5 grid size-[18px] shrink-0 place-items-center rounded-full border transition-colors duration-150 group-focus-visible:ring-2 group-focus-visible:ring-ring/50", on ? "border-accent" : "border-border-strong group-hover:border-muted")}>
              <span className={cn("size-2.5 rounded-full bg-accent transition-transform duration-200 [transition-timing-function:var(--ease-spring)]", on ? "scale-100" : "scale-0")} />
            </span>
            <span>
              <span className="block">{o.label}</span>
              {o.hint && <span className="block text-[12px] text-muted">{o.hint}</span>}
            </span>
          </button>
        );
      })}
    </div>
  );
}

export function Switch({ checked, onChange, label, hint, className, "aria-label": ariaLabel }: {
  checked: boolean; onChange: (v: boolean) => void; label?: ReactNode; hint?: ReactNode; className?: string; "aria-label"?: string;
}) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={ariaLabel} onClick={() => onChange(!checked)} className={cn("group flex w-full items-center justify-between gap-4 text-start outline-none", className)}>
      {(label || hint) && (
        <span className="min-w-0">
          {label && <span className="block text-[13.5px]">{label}</span>}
          {hint && <span className="block text-[12px] text-muted">{hint}</span>}
        </span>
      )}
      <span className={cn("relative h-5 w-9 shrink-0 rounded-full transition-colors duration-200 group-focus-visible:ring-2 group-focus-visible:ring-ring/50 group-focus-visible:ring-offset-1", checked ? "bg-accent" : "bg-border-strong")}>
        <span className={cn("absolute top-0.5 size-4 rounded-full bg-white shadow-sm transition-[inset-inline-start] duration-300 [transition-timing-function:var(--ease-spring)]", checked ? "start-[18px]" : "start-0.5")} />
      </span>
    </button>
  );
}

/** 2 to 4 options in a pill group; the active segment is a raised surface. */
export function Segmented<V extends string>({ value, options, onChange, className, size = "md" }: {
  value: V; options: { value: V; label: ReactNode; icon?: ReactNode; title?: string }[]; onChange: (v: V) => void; className?: string; size?: "sm" | "md";
}) {
  return (
    <div role="radiogroup" className={cn("inline-flex rounded-lg border border-border bg-surface-2 p-0.5", className)}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            title={o.title}
            onClick={() => onChange(o.value)}
            className={cn(
              "u-press inline-flex flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-md font-medium outline-none transition-[background-color,color,box-shadow] duration-150 focus-visible:ring-2 focus-visible:ring-ring/50 [&_svg]:size-4",
              size === "sm" ? "h-7 px-2.5 text-[12.5px]" : "h-8 px-3 text-[13px]",
              on ? "bg-surface text-fg shadow-[0_1px_2px_rgb(16_24_40/.12),0_0_0_1px_var(--border)]" : "text-muted hover:text-fg",
            )}
          >
            {o.icon}
            {o.label}
          </button>
        );
      })}
    </div>
  );
}

/** Range input with a filled track. `centered` fills from zero (for values in −x…+x); double-click resets to 0. */
export function Slider({ value, onChange, min, max, step = 1, centered, className, "aria-label": ariaLabel }: {
  value: number; onChange: (v: number) => void; min: number; max: number; step?: number; centered?: boolean; className?: string; "aria-label"?: string;
}) {
  const pct = ((value - min) / (max - min)) * 100;
  const mid = centered ? ((0 - min) / (max - min)) * 100 : 0;
  const a = Math.min(pct, mid);
  const b = Math.max(pct, mid);
  return (
    <input
      type="range"
      dir="ltr"
      aria-label={ariaLabel}
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      onDoubleClick={() => centered && onChange(0)}
      className={cn("u-range", className)}
      style={{ ["--a" as string]: `${a}%`, ["--b" as string]: `${b}%` }}
    />
  );
}
