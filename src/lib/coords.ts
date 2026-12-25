/**
 * Two units exist. "px" are the monitor's physical pixels: selections and exports use only these,
 * as integers relative to the monitor's top left corner. CSS pixels are for drawing only.
 * `dpr` is window.devicePixelRatio: 1, 1.25, 1.5, 2 and so on.
 */
export interface Point { x: number; y: number }
export interface Size { w: number; h: number }
export interface Rect extends Point, Size {}

/** Absorbs rounding such as 57.6 * 1.25 = 71.99999, without reaching the next pixel. */
const EPSILON = 0.01;

/** The physical pixel under a CSS position, kept inside the monitor. */
export function cssToPixel(p: Point, dpr: number, bounds: Size): Point {
  const at = (v: number, max: number) => Math.min(max - 1, Math.max(0, Math.floor(v * dpr + EPSILON)));
  return { x: at(p.x, bounds.w), y: at(p.y, bounds.h) };
}

/** Where a physical rectangle is drawn. */
export function rectToCss(r: Rect, dpr: number): Rect {
  return { x: r.x / dpr, y: r.y / dpr, w: r.w / dpr, h: r.h / dpr };
}

export function sizeToCss(s: Size, dpr: number): Size {
  return { w: s.w / dpr, h: s.h / dpr };
}
