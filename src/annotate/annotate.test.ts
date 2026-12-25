import { describe, expect, it } from "vitest";
import type { Point } from "../lib/coords";
import { bendFor, controlFor, curveAt, DEFAULT_BEND, distance, distanceToCurve, handleAt, middleOf, outline, snapAngle, STRAIGHT } from "./arrow";
import { commit, newHistory, redo, undo } from "./history";
import { moveHandle, objectAt, put, translate, type Arrow } from "./objects";
import { MAX_DT, springAt, stepSpring } from "./spring";

const near = (a: Point, b: Point, digits = 6) => {
  expect(a.x).toBeCloseTo(b.x, digits);
  expect(a.y).toBeCloseTo(b.y, digits);
};
const arrow = (o: Partial<Arrow> = {}): Arrow =>
  ({ id: 1, type: "arrow", color: "#000", width: 8, start: { x: 100, y: 100 }, tip: { x: 500, y: 100 }, bend: DEFAULT_BEND, ...o });
const shape = (a: Arrow) => outline(a.start, middleOf(a), a.tip, a.width);

describe("arrow geometry", () => {
  it("bends 18% of its length by default", () => {
    near(middleOf(arrow()), { x: 300, y: 100 - 0.18 * 400 });
  });
  it("passes through the middle handle", () => {
    const [s, m, t] = [{ x: 3, y: 8 }, { x: 90, y: -40 }, { x: 140, y: 77 }];
    near(controlFor(s, m, t), { x: 2 * 90 - 143 / 2, y: 2 * -40 - 85 / 2 });
    near(curveAt(s, controlFor(s, m, t), t, 0.5), m);
  });
  it("finds the bend again from the handle, and keeps it for a zero-length arrow", () => {
    const a = arrow({ tip: { x: 230, y: 410 }, bend: { along: 0.3, across: 0.44 } });
    const b = bendFor(a.start, a.tip, middleOf(a), STRAIGHT);
    expect(b.along).toBeCloseTo(0.3);
    expect(b.across).toBeCloseTo(0.44);
    expect(bendFor(a.start, a.start, a.tip, a.bend)).toBe(a.bend);
  });
  it("keeps its shape when stretched and turned", () => {
    const a = arrow({ bend: { along: 0.35, across: 0.25 } });
    // Twice as long and a quarter turn.
    const b = moveHandle(a, "tip", { x: 100, y: 900 }, false);
    const [ma, mb] = [middleOf(a), middleOf(b)];
    near({ x: mb.x - 100, y: mb.y - 100 }, { x: -2 * (ma.y - 100), y: 2 * (ma.x - 100) });
  });
  it("puts a dragged handle exactly under the pointer", () => {
    const to = { x: 317.25, y: 41.5 };
    for (const h of ["start", "tip"] as const) expect(moveHandle(arrow(), h, to, false)[h]).toEqual(to);
    near(middleOf(moveHandle(arrow(), "middle", to, false)), to);
  });
  it("ends at the tip, with the head on the curve and pointing along it", () => {
    for (const across of [-0.6, -0.18, 0, 0.3, 1.2]) {
      const a = arrow({ bend: { along: 0.4, across } });
      const o = shape(a);
      expect(o.points[0]).toEqual(a.tip);
      expect(distance(o.base, a.tip)).toBeCloseTo(o.headLength, 3);
      expect(distanceToCurve(o.base, a.start, middleOf(a), a.tip)).toBeLessThan(0.5);
      // The wings are level with the base and equally far from it.
      const [l, r] = [o.points[1], o.points[o.points.length - 1]];
      near({ x: (l.x + r.x) / 2, y: (l.y + r.y) / 2 }, o.base);
      expect((l.x - o.base.x) * (a.tip.x - o.base.x) + (l.y - o.base.y) * (a.tip.y - o.base.y)).toBeCloseTo(0, 6);
    }
  });
  it("scales the head between a minimum and a maximum", () => {
    const head = (l: number) => shape(arrow({ tip: { x: 100 + l, y: 100 }, bend: STRAIGHT })).headLength;
    expect(head(60)).toBeCloseTo(8 * 2.6);
    expect(head(200)).toBeCloseTo(40);
    expect(head(3000)).toBeCloseTo(48);
    expect(head(10)).toBeCloseTo(6); // too short even for the minimum
  });
  it("is thin at the start and wide at the head", () => {
    const { points } = shape(arrow({ bend: STRAIGHT }));
    const widthAt = (x: number) => 2 * Math.max(...points.slice(2, -1).filter((p) => Math.abs(p.x - x) < 8).map((p) => Math.abs(p.y - 100)));
    expect(widthAt(100)).toBeLessThan(3);
    expect(widthAt(440)).toBeGreaterThan(7);
  });
  it("never produces an invalid point", () => {
    const p = { x: 5, y: 5 };
    for (const [s, m, t] of [[p, p, p], [p, { x: 90, y: 5 }, p], [p, { x: -40, y: 5 }, { x: 50, y: 5 }], [p, p, { x: 6, y: 5 }]])
      for (const q of outline(s, m, t, 8).points) expect(Number.isFinite(q.x) && Number.isFinite(q.y)).toBe(true);
  });
  it("snaps to 15 degree steps at the same length", () => {
    const p = snapAngle({ x: 10, y: 10 }, { x: 110, y: 17 });
    near(p, { x: 10 + Math.hypot(100, 7), y: 10 });
    for (let deg = 0; deg < 360; deg += 7) {
      const a = (deg * Math.PI) / 180;
      const q = snapAngle({ x: 0, y: 0 }, { x: 50 * Math.cos(a), y: 50 * Math.sin(a) });
      const steps = Math.atan2(q.y, q.x) / (Math.PI / 12);
      expect(steps).toBeCloseTo(Math.round(steps), 6);
      expect(Math.hypot(q.x, q.y)).toBeCloseTo(50);
    }
  });
  it("is easy to hit", () => {
    const a = arrow();
    const m = middleOf(a);
    expect(objectAt([a], { x: m.x, y: m.y + 13 }, 10)).toBe(a);
    expect(objectAt([a], { x: m.x, y: m.y + 20 }, 10)).toBeNull();
    const above = arrow({ id: 2 });
    expect(objectAt([a, above], m, 10)).toBe(above);
    expect(handleAt({ x: 508, y: 108 }, a.start, m, a.tip, 14)).toBe("tip");
    expect(handleAt({ x: 520, y: 100 }, a.start, m, a.tip, 14)).toBeNull();
    expect(handleAt(a.tip, a.tip, a.tip, a.tip, 14)).toBe("tip");
  });
});

describe("spring", () => {
  const target = { x: 300, y: -120 };
  const run = (hz: number, seconds: number) => {
    const s = springAt({ x: 0, y: 0 });
    for (let i = 0; i < Math.round(hz * seconds); i++) stepSpring(s, target, 1 / hz);
    return s;
  };
  it("follows the given formula", () => {
    const s = springAt({ x: 0, y: 0 });
    stepSpring(s, target, 0.016);
    const d = 2 * 0.72 * Math.sqrt(240);
    let [pos, v] = [0, 0];
    for (let i = 0; i < 4; i++) {
      v += ((300 - pos) * 240 - v * d) * 0.004;
      pos += v * 0.004;
    }
    expect(s.pos.x).toBeCloseTo(pos, 9);
  });
  it("behaves the same at 60 and 144 Hz", () => {
    for (const time of [0.05, 0.1, 0.15, 0.25, 0.5]) {
      const [a, b] = [run(60, time), run(144, time)];
      // Whole frames do not end at exactly the same time, so allow a small part of the 323 px travelled.
      expect(distance(a.pos, b.pos)).toBeLessThan(323 * 0.04);
    }
  });
  it("overshoots slightly, then stops exactly on the target", () => {
    const s = springAt({ x: 0, y: 0 });
    let [frames, most] = [0, 0];
    while (!stepSpring(s, target, 1 / 60)) {
      most = Math.max(most, s.pos.x);
      expect(++frames).toBeLessThan(60);
    }
    expect(most).toBeGreaterThan(300);
    expect(most).toBeLessThan(300 * 1.06);
    expect(s).toEqual({ pos: target, v: { x: 0, y: 0 } });
  });
  it("stays stable after a long pause", () => {
    const [a, b] = [springAt({ x: 0, y: 0 }), springAt({ x: 0, y: 0 })];
    stepSpring(a, target, 10);
    stepSpring(b, target, MAX_DT);
    expect(a).toEqual(b);
  });
});

describe("undo and redo", () => {
  it("walks back and forward", () => {
    let h = newHistory("a");
    h = commit(commit(h, "b"), "c");
    h = undo(undo(h));
    expect(h.present).toBe("a");
    expect(undo(h)).toBe(h);
    h = redo(redo(h));
    expect(h.present).toBe("c");
    expect(redo(h)).toBe(h);
  });
  it("drops the redo steps after a new change, but not after no change", () => {
    const h = undo(commit(newHistory("a"), "b"));
    expect(commit(h, "a")).toBe(h);
    expect(commit(h, "x").future).toEqual([]);
  });
  it("keeps a limited number of steps", () => {
    let h = newHistory(0);
    for (let i = 1; i <= 500; i++) h = commit(h, i);
    expect(h.past.length).toBe(200);
    expect(undo(h).present).toBe(499);
  });
  it("does not change earlier versions of the objects", () => {
    const [a, b] = [arrow(), arrow({ id: 2 })];
    let h = newHistory([a, b]);
    h = commit(h, put(h.present, translate(a, 10, 5) as Arrow));
    expect(h.present.map((o) => o.id)).toEqual([1, 2]);
    expect(h.present[0].start).toEqual({ x: 110, y: 105 });
    expect(undo(h).present[0]).toBe(a);
    expect(translate(a, 0, 0)).toBe(a);
  });
});
