/** Annotations. Each one stays a separate, immutable object until export. */
import type { Point } from "../lib/coords";
import { bendFor, distanceToCurve, middleOf, snapAngle, type ArrowHandle, type ArrowShape } from "./arrow";

export interface Arrow extends ArrowShape {
  id: number;
  type: "arrow";
  color: string;
  /** Widest part of the body, in physical pixels. */
  width: number;
}
export type Annotation = Arrow;

/** Swaps one object for its new version, or adds it on top. */
export function put(list: Annotation[], item: Annotation): Annotation[] {
  const i = list.findIndex((o) => o.id === item.id);
  return i < 0 ? [...list, item] : list[i] === item ? list : list.with(i, item);
}

export function translate(o: Annotation, dx: number, dy: number): Annotation {
  const by = (p: Point) => ({ x: p.x + dx, y: p.y + dy });
  return dx || dy ? { ...o, start: by(o.start), tip: by(o.tip) } : o;
}

/** Puts one handle at `to`. The other two follow the rules of the arrow: ends keep the bend's shape. */
export function moveHandle(a: Arrow, handle: ArrowHandle, to: Point, snap: boolean): Arrow {
  if (handle === "middle") return { ...a, bend: bendFor(a.start, a.tip, to, a.bend) };
  const other = handle === "start" ? a.tip : a.start;
  return { ...a, [handle]: snap ? snapAngle(other, to) : to };
}

/** The topmost object within `slack` pixels of a point. */
export function objectAt(list: Annotation[], p: Point, slack: number): Annotation | null {
  return list.findLast((o) => distanceToCurve(p, o.start, middleOf(o), o.tip) <= o.width / 2 + slack) ?? null;
}
