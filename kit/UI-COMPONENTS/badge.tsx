import type { HTMLAttributes } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@blueprint/shared/utils";

const badge = cva("inline-flex items-center gap-1 whitespace-nowrap rounded-full border px-2 py-0.5 text-[11px] font-medium [&_svg]:size-3", {
  variants: {
    tone: {
      neutral: "border-border bg-surface-2 text-muted",
      accent: "border-accent/20 bg-accent-soft text-accent-strong",
      danger: "border-danger/20 bg-danger-soft text-danger",
      warning: "border-warning/20 bg-warning-soft text-warning",
      success: "border-success/20 bg-success-soft text-success",
    },
  },
  defaultVariants: { tone: "neutral" },
});

export function Badge({ className, tone, ...p }: HTMLAttributes<HTMLSpanElement> & VariantProps<typeof badge>) {
  return <span className={cn(badge({ tone }), className)} {...p} />;
}

/** Coloured status dot. `color` is any CSS colour, for example a status token. */
export function Dot({ color, className }: { color: string; className?: string }) {
  return <span className={cn("inline-block size-2.5 shrink-0 rounded-full", className)} style={{ background: color }} />;
}
