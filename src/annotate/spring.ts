/** The spring that lets an arrow's bend trail behind its ends. Time is in seconds, distance in pixels. */
import type { Point } from "../lib/coords";

export const STIFFNESS = 240;
export const RATIO = 0.72;
export const MAX_DT = 0.032;
export const SUBSTEPS = 4;
const DAMPING = 2 * RATIO * Math.sqrt(STIFFNESS);
/** Closer and slower than this cannot be seen. */
const REST_DISTANCE = 0.1;
const REST_SPEED = 2;

export interface Spring { pos: Point; v: Point }

export const springAt = (pos: Point): Spring => ({ pos: { ...pos }, v: { x: 0, y: 0 } });

/** Moves the spring forward. Returns true once it rests exactly on the target. */
export function stepSpring(s: Spring, target: Point, elapsed: number): boolean {
  const dt = Math.min(MAX_DT, Math.max(0, elapsed)) / SUBSTEPS;
  for (let i = 0; i < SUBSTEPS; i++)
    for (const axis of ["x", "y"] as const) {
      s.v[axis] += ((target[axis] - s.pos[axis]) * STIFFNESS - s.v[axis] * DAMPING) * dt;
      s.pos[axis] += s.v[axis] * dt;
    }
  const settled = Math.hypot(target.x - s.pos.x, target.y - s.pos.y) < REST_DISTANCE && Math.hypot(s.v.x, s.v.y) < REST_SPEED;
  if (settled) {
    s.pos = { ...target };
    s.v = { x: 0, y: 0 };
  }
  return settled;
}
