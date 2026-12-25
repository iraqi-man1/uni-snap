/** Making, moving and resizing the selected area. Everything is in physical pixels. */
import type { Point, Rect, Size } from "./coords";

export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
export const HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

/** A shorter drag is a click, not a selection. */
export const MIN_DRAG = 3;

/** Both end pixels are included, so a drag from corner to corner covers the whole monitor. */
export function fromDrag(a: Point, b: Point): Rect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, w: Math.abs(a.x - b.x) + 1, h: Math.abs(a.y - b.y) + 1 };
}

export const isClick = (a: Point, b: Point) => Math.abs(a.x - b.x) < MIN_DRAG && Math.abs(a.y - b.y) < MIN_DRAG;

/** Moves without changing the size, and stops at the monitor's edges. */
export function moveRect(r: Rect, from: Point, to: Point, bounds: Size): Rect {
  const at = (v: number, max: number) => Math.min(max, Math.max(0, v));
  return { ...r, x: at(r.x + to.x - from.x, bounds.w - r.w), y: at(r.y + to.y - from.y, bounds.h - r.h) };
}

/** One axis: `lo` and `hi` are edges, so hi is one past the last pixel. */
function resizeAxis(lo: number, hi: number, edge: "lo" | "hi" | null, from: number, to: number, max: number): [number, number] {
  if (!edge) return [lo, hi];
  const fixed = edge === "lo" ? hi : lo;
  // The pointer cannot leave the screen, so its first and last pixel stand for the screen edge.
  let moved = to <= 0 ? 0 : to >= max - 1 ? max : (edge === "lo" ? lo : hi) + to - from;
  moved = Math.min(max, Math.max(0, moved));
  if (moved === fixed) moved = edge === "lo" ? (fixed > 0 ? fixed - 1 : 1) : fixed < max ? fixed + 1 : max - 1;
  return [Math.min(fixed, moved), Math.max(fixed, moved)];
}

/** Drags one edge or corner. Dragging past the opposite edge flips the rectangle. */
export function resizeRect(r: Rect, handle: Handle, from: Point, to: Point, bounds: Size): Rect {
  const h = handle.includes("w") ? "lo" : handle.includes("e") ? "hi" : null;
  const v = handle.includes("n") ? "lo" : handle.includes("s") ? "hi" : null;
  const [x1, x2] = resizeAxis(r.x, r.x + r.w, h, from.x, to.x, bounds.w);
  const [y1, y2] = resizeAxis(r.y, r.y + r.h, v, from.y, to.y, bounds.h);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
}
