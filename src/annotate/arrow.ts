/** Arrow geometry. No drawing and no state. Positions are the monitor's physical pixels. */
import type { Point } from "../lib/coords";

/**
 * Where the middle handle sits, relative to the line from start to tip and as fractions of its
 * length. Stretching or turning the arrow therefore keeps its shape.
 */
export interface Bend { along: number; across: number }
export interface ArrowShape { start: Point; tip: Point; bend: Bend }
export type ArrowHandle = "start" | "middle" | "tip";

/** Negative bends to the left of the direction of travel: an arrow to the right curves upwards. */
export const DEFAULT_BEND: Bend = { along: 0.5, across: -0.18 };
export const STRAIGHT: Bend = { along: 0.5, across: 0 };

/** All relative to the stroke width at the widest point of the body. */
const TAIL_WIDTH = 0.3;
const HEAD_MIN = 2.6;
const HEAD_MAX = 6;
/** Relative to the arrow's length. */
const HEAD_SHARE = 0.2;
/** A very short arrow keeps some body, even below HEAD_MIN. */
const HEAD_MOST = 0.6;
/** Width of the head relative to its length. */
const HEAD_ASPECT = 0.95;

const SEGMENTS = 32;

const add = (a: Point, b: Point): Point => ({ x: a.x + b.x, y: a.y + b.y });
const sub = (a: Point, b: Point): Point => ({ x: a.x - b.x, y: a.y - b.y });
const mul = (a: Point, k: number): Point => ({ x: a.x * k, y: a.y * k });
const mix = (a: Point, b: Point, t: number): Point => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
const turn = (a: Point): Point => ({ x: -a.y, y: a.x });
export const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const unit = (a: Point): Point | null => {
  const l = Math.hypot(a.x, a.y);
  return l > 1e-6 ? mul(a, 1 / l) : null;
};

export function middleOf({ start, tip, bend }: ArrowShape): Point {
  const line = sub(tip, start);
  return add(start, add(mul(line, bend.along), mul(turn(line), bend.across)));
}

/** The bend that puts the middle handle at `m`. Undefined for a zero-length arrow, so it keeps `fallback`. */
export function bendFor(start: Point, tip: Point, m: Point, fallback: Bend): Bend {
  const line = sub(tip, start);
  const l2 = line.x * line.x + line.y * line.y;
  if (l2 < 1e-6) return fallback;
  const d = sub(m, start);
  const side = turn(line);
  return { along: (d.x * line.x + d.y * line.y) / l2, across: (d.x * side.x + d.y * side.y) / l2 };
}

/** The Bezier control point that makes the curve itself pass through the middle handle. */
export function controlFor(start: Point, m: Point, tip: Point): Point {
  return sub(mul(m, 2), mul(add(start, tip), 0.5));
}

export function curveAt(a: Point, c: Point, b: Point, t: number): Point {
  return mix(mix(a, c, t), mix(c, b, t), t);
}

/** Turns `p` around `pivot` to the nearest multiple of 15 degrees, at the same distance. */
export function snapAngle(pivot: Point, p: Point): Point {
  const step = Math.PI / 12;
  const angle = Math.round(Math.atan2(p.y - pivot.y, p.x - pivot.x) / step) * step;
  const l = distance(pivot, p);
  return { x: pivot.x + Math.cos(angle) * l, y: pivot.y + Math.sin(angle) * l };
}

export interface Outline {
  /** One closed polygon for body and head together, so no seam can show between them. */
  points: Point[];
  /** Centre of the head's base: on the curve, where the body ends. */
  base: Point;
  headLength: number;
}

/** `m` is passed in because it trails behind the stored bend while the spring runs. */
export function outline(start: Point, m: Point, tip: Point, width: number): Outline {
  const c = controlFor(start, m, tip);
  const at = (t: number) => curveAt(start, c, tip, t);

  let length = 0;
  for (let i = 1, p = start; i <= SEGMENTS; i++) {
    const q = at(i / SEGMENTS);
    length += distance(p, q);
    p = q;
  }
  const headLength = Math.min(length * HEAD_MOST, Math.max(width * HEAD_MIN, Math.min(width * HEAD_MAX, length * HEAD_SHARE)));

  // Walk back from the tip to the point of the curve that is one head length away from it.
  let near = 1;
  let far = 1;
  while (far > 0 && distance(at(far), tip) < headLength) {
    near = far;
    far = Math.max(0, far - 1 / SEGMENTS);
  }
  for (let i = 0; i < 20; i++) {
    const t = (near + far) / 2;
    if (distance(at(t), tip) < headLength) near = t;
    else far = t;
  }
  const end = far;
  const base = at(end);
  // Pointing from there to the tip makes the head follow the curve and sit exactly on the body.
  const ahead = unit(sub(tip, base)) ?? { x: 1, y: 0 };

  const left: Point[] = [];
  const right: Point[] = [];
  const headHalf = (headLength * HEAD_ASPECT) / 2;
  const widest = Math.min(width / 2, headHalf * 0.6);
  let side = turn(ahead);
  let first = side;
  for (let i = SEGMENTS; i >= 0; i--) {
    const t = (end * i) / SEGMENTS;
    const slope = add(mul(sub(c, start), 1 - t), mul(sub(tip, c), t));
    side = i === SEGMENTS ? side : turn(unit(slope) ?? mul(turn(side), -1));
    const half = widest * (TAIL_WIDTH + (1 - TAIL_WIDTH) * (i / SEGMENTS));
    const p = at(t);
    left.push(add(p, mul(side, half)));
    right.push(sub(p, mul(side, half)));
    first = side;
  }

  // A round tail.
  const cap: Point[] = [];
  const back = turn(first);
  for (let i = 1; i < 6; i++) {
    const a = (Math.PI * i) / 6;
    cap.push(add(start, add(mul(first, Math.cos(a) * widest * TAIL_WIDTH), mul(back, Math.sin(a) * widest * TAIL_WIDTH))));
  }
  const wing = mul(turn(ahead), headHalf);
  return { points: [tip, add(base, wing), ...left, ...cap, ...right.reverse(), sub(base, wing)], base, headLength };
}

/** Distance from `p` to the centre line. */
export function distanceToCurve(p: Point, start: Point, m: Point, tip: Point): number {
  const c = controlFor(start, m, tip);
  let best = Infinity;
  for (let i = 1, a = start; i <= SEGMENTS; i++) {
    const b = curveAt(start, c, tip, i / SEGMENTS);
    const ab = sub(b, a);
    const l2 = ab.x * ab.x + ab.y * ab.y;
    const t = l2 ? Math.min(1, Math.max(0, ((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / l2)) : 0;
    best = Math.min(best, distance(p, mix(a, b, t)));
    a = b;
  }
  return best;
}

/** The nearest handle within `radius`. On a tie the tip wins, then the start. */
export function handleAt(p: Point, start: Point, m: Point, tip: Point, radius: number): ArrowHandle | null {
  let best: ArrowHandle | null = null;
  let least = radius;
  for (const [name, at] of [["middle", m], ["start", start], ["tip", tip]] as const) {
    const d = distance(p, at);
    if (d <= least) [best, least] = [name, d];
  }
  return best;
}
