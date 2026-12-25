import type { ReactNode } from "react";
import { X } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT, registerMessages } from "@blueprint/shared/i18n";
import { Button } from "./button";

registerMessages("ar", { "selection.count": "{n} محدد", "selection.clear": "إلغاء التحديد" });
registerMessages("en", { "selection.count": "{n} selected", "selection.clear": "Clear selection" });

/**
 * Floating bar for bulk actions on the selected rows. It appears at the bottom centre while anything
 * is selected. Pass the actions as children (buttons such as Export, Mark done, Delete).
 */
export function SelectionBar({ count, onClear, children, className }: {
  count: number; onClear: () => void; children?: ReactNode; className?: string;
}) {
  const t = useT();
  if (count <= 0) return null;
  return (
    <div
      role="toolbar"
      aria-label={t("selection.count", { n: count })}
      className={cn("u-rise no-print fixed bottom-6 left-1/2 z-40 flex -translate-x-1/2 items-center gap-1 rounded-xl border border-border bg-surface p-1.5 ps-4 shadow-2xl", className)}
    >
      <span className="tabular me-2 text-[13px] font-semibold">{t("selection.count", { n: count })}</span>
      <span className="mx-1 h-5 w-px bg-border" />
      {children}
      <Button size="sm" variant="ghost" onClick={onClear} aria-label={t("selection.clear")}><X />{t("common.cancel")}</Button>
    </div>
  );
}

/** "Show more" for long lists: loads the next batch. Renders nothing when everything is shown. */
export function LoadMore({ remaining, onMore, step }: { remaining: number; onMore: () => void; step?: number }) {
  const t = useT();
  if (remaining <= 0) return null;
  return (
    <div className="border-t border-border p-3 text-center">
      <Button variant="ghost" size="sm" onClick={onMore}>
        {t("common.items", { n: step ?? remaining })} …
      </Button>
    </div>
  );
}
