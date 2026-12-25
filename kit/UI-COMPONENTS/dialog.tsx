import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { cn } from "@blueprint/shared/utils";
import { useT } from "@blueprint/shared/i18n";

/**
 * Native <dialog> used as a modal: focus trap, top layer and Esc come from the platform,
 * the look is ours. Put `data-autofocus` on the control that should get focus first.
 */
export function Dialog({ open, onClose, title, children, footer, className, wide }: {
  open: boolean; onClose: () => void; title: ReactNode; children: ReactNode; footer?: ReactNode; className?: string; wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const t = useT();
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      d.showModal();
      requestAnimationFrame(() => {
        const f = d.querySelector<HTMLElement>("[data-autofocus]") ?? d.querySelector<HTMLElement>("input:not([type=hidden]):not([disabled]), textarea");
        f?.focus();
      });
    }
    if (!open && d.open) d.close();
  }, [open]);
  return (
    <dialog
      ref={ref}
      onCancel={(e) => { e.preventDefault(); onClose(); }}
      onMouseDown={(e) => { if (e.target === ref.current) onClose(); }}
      className={cn("m-auto max-h-[88vh] overflow-visible rounded-xl border border-border bg-surface shadow-2xl", wide ? "w-[min(94vw,760px)]" : "w-[min(92vw,520px)]", className)}
    >
      {open && (
        <div className="flex max-h-[88vh] flex-col">
          <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-3.5">
            <h2 className="text-[15px] font-semibold">{title}</h2>
            <button type="button" onClick={onClose} aria-label={t("common.close")} className="u-press grid size-8 place-items-center rounded-md text-muted hover:bg-surface-2 hover:text-fg">
              <X className="size-4" />
            </button>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">{children}</div>
          {footer && <div className="flex items-center justify-end gap-2 border-t border-border bg-surface-2/50 px-5 py-3">{footer}</div>}
        </div>
      )}
    </dialog>
  );
}
