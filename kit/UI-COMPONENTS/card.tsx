import type { HTMLAttributes, ReactNode } from "react";
import { cn } from "@blueprint/shared/utils";

export function Card({ className, ...p }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("rounded-lg border border-border bg-surface", className)} {...p} />;
}

export function CardHeader({ title, description, actions, className, icon }: {
  title: ReactNode; description?: ReactNode; actions?: ReactNode; className?: string; icon?: ReactNode;
}) {
  return (
    <div className={cn("flex items-start justify-between gap-4 border-b border-border px-5 py-4", className)}>
      <div className="flex min-w-0 items-start gap-3">
        {icon && <span className="mt-0.5 text-muted [&_svg]:size-4">{icon}</span>}
        <div className="min-w-0">
          <h3 className="text-[14.5px] font-semibold leading-snug">{title}</h3>
          {description && <p className="mt-0.5 text-[13px] text-muted">{description}</p>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}

export function CardBody({ className, ...p }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("p-5", className)} {...p} />;
}

/** Title row of a page: heading, subtitle and actions, with a hairline underneath. */
export function PageHeader({ title, subtitle, actions }: { title: ReactNode; subtitle?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-end justify-between gap-4 border-b border-border pb-5">
      <div className="min-w-0">
        <h1 className="font-display text-[22px] font-bold leading-snug">{title}</h1>
        {subtitle && <p className="mt-1 max-w-[48rem] text-[13.5px] text-muted">{subtitle}</p>}
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </div>
  );
}

/** Page wrapper: centred, max width, the standard page fade-in. `dockPad` leaves room for the bottom dock. */
export function Page({ children, className, dockPad }: { children: ReactNode; className?: string; dockPad?: boolean }) {
  return <div className={cn("page-container u-page mx-auto max-w-[1680px] px-6 py-6 lg:px-8 lg:py-8 2xl:px-12", dockPad && "pb-24 lg:pb-24", className)}>{children}</div>;
}
