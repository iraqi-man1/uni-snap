import type { ReactNode } from "react";
import { cn } from "@blueprint/shared/utils";

/** Empty list or empty page: a line drawing, a title, an optional sentence and an action. */
export function EmptyState({ title, body, action, art, className }: {
  title: ReactNode; body?: ReactNode; action?: ReactNode; art?: ReactNode; className?: string;
}) {
  return (
    <div className={cn("u-page flex flex-col items-center justify-center gap-2 px-6 py-14 text-center", className)}>
      {art ?? <DefaultArt />}
      <h3 className="mt-2 text-[15px] font-semibold">{title}</h3>
      {body && <p className="max-w-sm text-[13px] text-muted">{body}</p>}
      {action && <div className="mt-3">{action}</div>}
    </div>
  );
}

/** Line drawing of a tray with a sheet floating above it. Replace with your own art via `art`. */
export function DefaultArt({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 120 96" className={cn("h-24 w-28 text-accent", className)} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <g className="u-float">
        <rect x="40" y="8" width="40" height="46" rx="4" className="fill-surface" />
        <path d="M48 20h24M48 28h24M48 36h14" className="u-draw" style={{ strokeDasharray: 30, strokeDashoffset: 30 }} />
      </g>
      <path d="M18 50h84v34a6 6 0 0 1-6 6H24a6 6 0 0 1-6-6z" className="fill-surface" />
      <rect x="14" y="44" width="92" height="12" rx="3" className="fill-surface" />
      <path d="M50 66h20" />
      <path d="M8 92h104" opacity=".35" />
    </svg>
  );
}
