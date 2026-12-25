import { forwardRef } from "react";
import { Copy, Save, X } from "lucide-react";
import { Button } from "@blueprint/ui/button";
import { useT } from "@blueprint/shared/i18n";
import type { CaptureAction } from "../lib/keys";

const ITEMS = [
  { action: "copy", icon: Copy, variant: "primary" },
  { action: "save", icon: Save, variant: "ghost" },
  { action: "cancel", icon: X, variant: "ghost" },
] as const;

export const Toolbar = forwardRef<HTMLDivElement, { busy: boolean; onAction: (a: CaptureAction) => void }>(({ busy, onAction }, ref) => {
  const t = useT();
  return (
    <div
      ref={ref}
      role="toolbar"
      onPointerDown={(e) => e.stopPropagation()}
      className="absolute z-10 flex cursor-default items-center gap-1 rounded-lg border border-border bg-surface p-1 shadow-xl"
    >
      {ITEMS.map(({ action, icon: Icon, variant }) => {
        const label = t(`capture.${action}`);
        return (
          <Button key={action} size="icon" variant={variant} disabled={busy} title={label} aria-label={label} onClick={() => onAction(action)}>
            <Icon />
          </Button>
        );
      })}
    </div>
  );
});
Toolbar.displayName = "Toolbar";
