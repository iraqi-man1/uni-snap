import { useEffect, useState } from "react";
import { FileUp } from "lucide-react";
import { cn } from "@blueprint/shared/utils";

/**
 * Drag files from the desktop onto the window. Counts enter and leave so the overlay does not
 * flicker over child elements. Returns whether a drag is in progress (for DropOverlay).
 */
export function useFileDrop(onFiles: (files: File[]) => void, enabled = true): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!enabled) return;
    let depth = 0;
    const hasFiles = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes("Files");
    const enter = (e: DragEvent) => { if (!hasFiles(e)) return; depth++; setOver(true); };
    const leave = (e: DragEvent) => { if (!hasFiles(e)) return; depth = Math.max(0, depth - 1); if (!depth) setOver(false); };
    const over_ = (e: DragEvent) => { if (hasFiles(e)) { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = "copy"; } };
    const drop = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth = 0;
      setOver(false);
      const files = Array.from(e.dataTransfer?.files ?? []);
      if (files.length) onFiles(files);
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragleave", leave);
    window.addEventListener("dragover", over_);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("dragover", over_);
      window.removeEventListener("drop", drop);
    };
  }, [onFiles, enabled]);
  return over;
}

/** Full-window hint shown while files are dragged over the app. */
export function DropOverlay({ show, title, body }: { show: boolean; title: string; body?: string }) {
  return (
    <div className={cn("pointer-events-none fixed inset-0 z-[945] grid place-items-center bg-accent/10 backdrop-blur-[1px] transition-opacity duration-150", show ? "opacity-100" : "opacity-0")}>
      <div className="flex flex-col items-center gap-2 rounded-xl border-2 border-dashed border-accent bg-surface/90 px-10 py-8 text-center shadow-xl">
        <FileUp className="size-8 text-accent" />
        <div className="text-[15px] font-semibold">{title}</div>
        {body && <div className="text-[12.5px] text-muted">{body}</div>}
      </div>
    </div>
  );
}
