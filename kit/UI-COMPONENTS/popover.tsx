import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { cn } from "@blueprint/shared/utils";
import { usePrefs } from "@blueprint/settings/prefs";

/** CSS zoom on <html> scales fixed positions; viewport coordinates must be divided by it. */
export const zoomFactor = () => usePrefs.getState().zoom / 100;

/**
 * A floating panel anchored to a trigger. Flips above when there is no room below, aligns to the
 * start edge (right in RTL), and closes on outside click, Esc and window blur.
 */
export function Popover({ anchor, open, onClose, children, className, width, matchWidth }: {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  className?: string;
  width?: number;
  matchWidth?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ top: number; left: number; width?: number; up: boolean } | null>(null);

  useLayoutEffect(() => {
    if (!open) return setPos(null);
    const place = () => {
      const a = anchor.current;
      const p = ref.current;
      if (!a) return;
      const z = zoomFactor();
      const r = a.getBoundingClientRect();
      const vw = window.innerWidth / z;
      const vh = window.innerHeight / z;
      const rect = { top: r.top / z, bottom: r.bottom / z, left: r.left / z, right: r.right / z, width: r.width / z };
      const w = matchWidth ? Math.max(rect.width, width ?? 0) : (width ?? p?.offsetWidth ?? 240);
      const h = p?.offsetHeight ?? 280;
      const rtl = document.documentElement.dir === "rtl";
      let left = rtl ? rect.right - w : rect.left;
      left = Math.max(8, Math.min(vw - w - 8, left));
      const up = rect.bottom + h + 8 > vh && rect.top - h - 8 > 0;
      const top = up ? rect.top - h - 6 : rect.bottom + 6;
      setPos({ top, left, width: matchWidth ? w : width, up });
    };
    place();
    const raf = requestAnimationFrame(place);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [open, anchor, width, matchWidth]);

  useEffect(() => {
    if (!open) return;
    const down = (e: PointerEvent) => {
      const tgt = e.target as Node;
      if (ref.current?.contains(tgt) || anchor.current?.contains(tgt)) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        // Close only this popover; without preventDefault an enclosing <dialog> would close too.
        e.preventDefault();
        e.stopPropagation();
        onClose();
        anchor.current?.focus();
      }
    };
    document.addEventListener("pointerdown", down, true);
    document.addEventListener("keydown", key, true);
    window.addEventListener("blur", onClose);
    return () => {
      document.removeEventListener("pointerdown", down, true);
      document.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", onClose);
    };
  }, [open, onClose, anchor]);

  if (!open) return null;
  // Rendered inside an open <dialog> when the anchor is in one, so it stays above the top layer.
  const host = (anchor.current?.closest("dialog[open]") as HTMLElement | null) ?? document.body;
  return createPortal(
    <div
      ref={ref}
      className={cn("u-pop-in fixed z-[900] rounded-lg border border-border bg-surface text-fg shadow-xl", className)}
      style={{ top: pos?.top ?? -9999, left: pos?.left ?? -9999, width: pos?.width, transformOrigin: pos?.up ? "bottom" : "top", visibility: pos ? "visible" : "hidden" }}
    >
      {children}
    </div>,
    host,
  );
}
