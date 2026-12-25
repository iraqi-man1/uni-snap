/** Where the toolbar and the size label go. CSS pixels. Neither ever leaves the screen. */
import type { Point, Rect, Size } from "./coords";

export const GAP = 10;
export const MARGIN = 8;

const clamp = (v: number, size: number, max: number) => Math.max(MARGIN, Math.min(v, max - size - MARGIN));

/** Below the selection, else above it, else inside at the bottom. Aligned to the end side. */
export function placeToolbar(sel: Rect, bar: Size, screen: Size, rtl: boolean): Point {
  const x = clamp(rtl ? sel.x : sel.x + sel.w - bar.w, bar.w, screen.w);
  const below = sel.y + sel.h + GAP;
  const above = sel.y - GAP - bar.h;
  const y = below + bar.h + MARGIN <= screen.h ? below : above >= MARGIN ? above : sel.y + sel.h - bar.h - GAP;
  return { x, y: clamp(y, bar.h, screen.h) };
}

const overlaps = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/** Above the selection at its start side, or just inside it. Moves out of the toolbar's way. */
export function placeLabel(sel: Rect, label: Size, screen: Size, rtl: boolean, bar: Rect | null): Point {
  const x = clamp(rtl ? sel.x + sel.w - label.w : sel.x, label.w, screen.w);
  const free = (y: number) =>
    y >= MARGIN && y + label.h + MARGIN <= screen.h && !(bar && overlaps({ x, y, ...label }, bar));
  const options = [sel.y - GAP / 2 - label.h, sel.y + GAP / 2, sel.y + sel.h + GAP / 2];
  if (bar) options.push(bar.y - GAP / 2 - label.h, bar.y + bar.h + GAP / 2);
  return { x, y: options.find(free) ?? clamp(options[0], label.h, screen.h) };
}
