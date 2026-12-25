import { Minus, Plus } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@blueprint/shared/utils";

/** Label above a control, used in forms and settings. */
export function Row({ label, children, className }: { label: string; children: ReactNode; className?: string }) {
  return (
    <div className={cn("grid gap-1.5", className)}>
      <span className="text-[12px] font-semibold text-muted">{label}</span>
      {children}
    </div>
  );
}

/** − n + number control, with ArrowUp and ArrowDown, clamped to min and max. */
export function Stepper({ value, onChange, min, max, step = 1, suffix, ariaLabel }: {
  value: number; onChange: (v: number) => void; min: number; max: number; step?: number; suffix?: string; ariaLabel: string;
}) {
  const clamp = (v: number) => Math.min(max, Math.max(min, Math.round(v)));
  const btn = "u-press grid size-8 shrink-0 place-items-center rounded-md text-muted transition-colors hover:bg-surface-2 hover:text-fg disabled:opacity-35";
  return (
    <div className="inline-flex h-9 items-center gap-0.5 rounded-md border border-border-strong/80 bg-surface px-0.5" dir="ltr">
      <button type="button" aria-label="−" className={btn} disabled={value <= min} onClick={() => onChange(clamp(value - step))}><Minus className="size-3.5" /></button>
      <input
        aria-label={ariaLabel}
        inputMode="numeric"
        value={value}
        onChange={(e) => { const n = Number(e.target.value.replace(/[^\d]/g, "")); if (!Number.isNaN(n)) onChange(clamp(n || min)); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowUp") { e.preventDefault(); onChange(clamp(value + step)); }
          if (e.key === "ArrowDown") { e.preventDefault(); onChange(clamp(value - step)); }
        }}
        className="tabular w-10 bg-transparent text-center text-[13.5px] font-semibold outline-none"
      />
      {suffix && <span className="pe-1 text-[11.5px] text-muted">{suffix}</span>}
      <button type="button" aria-label="+" className={btn} disabled={value >= max} onClick={() => onChange(clamp(value + step))}><Plus className="size-3.5" /></button>
    </div>
  );
}
