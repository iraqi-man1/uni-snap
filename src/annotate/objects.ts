/** Annotations. Each one stays a separate, immutable object until export. */
import type { Point, Rect, Size } from "../lib/coords";
import { HANDLES, resizeRect, type Handle } from "../lib/selection";
import { bendFor, distanceToCurve, middleOf, snapAngle, type ArrowHandle, type ArrowShape } from "./arrow";
import { textBox } from "./text";

interface Base {
  id: number;
  color: string;
  /**
   * The size setting, in physical pixels: the widest part of an arrow, the line of a rectangle or
   * highlighter, the letter size of a text, the block of a pixelated area.
   */
  width: number;
}
export interface Arrow extends Base, ArrowShape { type: "arrow" }
/** Whole pixels, so its line stays sharp. */
export interface Box extends Base, Rect { type: "rect" }
/** Whole pixels, so no edge pixel is ever a mix that still holds some of the original. */
export interface Pixelate extends Base, Rect { type: "pixelate" }
export interface Highlight extends Base { type: "highlight"; points: Point[] }
/** `x` is where lines start: the left edge for English, the right edge for Arabic. `y` is the top. */
export interface Text extends Base, Point { type: "text"; text: string }

export type Annotation = Arrow | Box | Pixelate | Highlight | Text;
export type Kind = Annotation["type"];
export type AnyHandle = ArrowHandle | Handle;

/** Swaps one object for its new version, or adds it on top. */
export function put(list: Annotation[], item: Annotation): Annotation[] {
  const i = list.findIndex((o) => o.id === item.id);
  return i < 0 ? [...list, item] : list[i] === item ? list : list.with(i, item);
}

export function translate(o: Annotation, dx: number, dy: number): Annotation {
  if (o.type === "rect" || o.type === "pixelate") [dx, dy] = [Math.round(dx), Math.round(dy)];
  if (!dx && !dy) return o;
  const by = (p: Point) => ({ x: p.x + dx, y: p.y + dy });
  if (o.type === "arrow") return { ...o, start: by(o.start), tip: by(o.tip) };
  if (o.type === "highlight") return { ...o, points: o.points.map(by) };
  return { ...o, ...by(o) };
}

/** The visible handles. `middle` is the arrow's middle handle while its spring runs. */
export function handlesOf(o: Annotation, middle?: Point): [AnyHandle, Point][] {
  if (o.type === "arrow") return [["middle", middle ?? middleOf(o)], ["start", o.start], ["tip", o.tip]];
  if (o.type !== "rect" && o.type !== "pixelate") return [];
  return HANDLES.map((h) => [h, {
    x: o.x + (h.includes("w") ? 0 : h.includes("e") ? o.w : o.w / 2),
    y: o.y + (h.includes("n") ? 0 : h.includes("s") ? o.h : o.h / 2),
  }]);
}

/**
 * Puts one handle at `to`. An arrow's other handles follow its rules: moving an end keeps the shape
 * of the bend. `snap` turns an arrow in 15 degree steps.
 */
export function moveHandle(o: Annotation, handle: AnyHandle, to: Point, snap: boolean, bounds: Size): Annotation {
  if (o.type === "arrow") {
    if (handle === "middle") return { ...o, bend: bendFor(o.start, o.tip, to, o.bend) };
    const other = handle === "start" ? o.tip : o.start;
    return { ...o, [handle]: snap ? snapAngle(other, to) : to };
  }
  if (o.type !== "rect" && o.type !== "pixelate") return o;
  const from = handlesOf(o).find(([h]) => h === handle)![1];
  const whole = (p: Point) => ({ x: Math.round(p.x), y: Math.round(p.y) });
  return { ...o, ...resizeRect(o, handle as Handle, whole(from), whole(to), bounds) };
}

const within = (p: Point, r: Rect, slack: number) =>
  p.x >= r.x - slack && p.y >= r.y - slack && p.x <= r.x + r.w + slack && p.y <= r.y + r.h + slack;

function distanceToLine(p: Point, points: Point[]): number {
  let best = Infinity;
  points.forEach((b, i) => {
    const a = points[Math.max(0, i - 1)];
    const [x, y] = [b.x - a.x, b.y - a.y];
    const l2 = x * x + y * y;
    const t = l2 ? Math.min(1, Math.max(0, ((p.x - a.x) * x + (p.y - a.y) * y) / l2)) : 0;
    best = Math.min(best, Math.hypot(p.x - a.x - x * t, p.y - a.y - y * t));
  });
  return best;
}

function hits(o: Annotation, p: Point, slack: number): boolean {
  switch (o.type) {
    case "arrow": return distanceToCurve(p, o.start, middleOf(o), o.tip) <= o.width / 2 + slack;
    case "highlight": return distanceToLine(p, o.points) <= o.width / 2 + slack / 2;
    case "text": return within(p, textBox(o), slack);
    case "pixelate": return within(p, o, slack);
    // Only the line, so what is inside the rectangle can still be reached.
    case "rect": return within(p, o, slack) && !within(p, o, -o.width - slack);
  }
}

/** The topmost object within `slack` pixels of a point. */
export function objectAt(list: Annotation[], p: Point, slack: number): Annotation | null {
  return list.findLast((o) => hits(o, p, slack)) ?? null;
}
