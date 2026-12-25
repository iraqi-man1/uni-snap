//! Arrow geometry: a quadratic Bezier with three handles, drawn as one tapered outline.
use crate::{pt, Point};

/// Where the middle handle sits, relative to the line from start to tip and as fractions of its
/// length. Stretching or turning the arrow therefore keeps its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub along: f64,
    pub across: f64,
}

/// Negative bends to the left of the direction of travel: an arrow to the right curves upwards.
pub const DEFAULT_BEND: Bend = Bend { along: 0.5, across: -0.18 };
pub const STRAIGHT: Bend = Bend { along: 0.5, across: 0.0 };

/// All relative to the stroke width at the widest point of the body.
const TAIL_WIDTH: f64 = 0.3;
const HEAD_MIN: f64 = 2.6;
const HEAD_MAX: f64 = 6.0;
/// Relative to the arrow's length.
const HEAD_SHARE: f64 = 0.2;
/// A very short arrow keeps some body, even below HEAD_MIN.
const HEAD_MOST: f64 = 0.6;
/// Width of the head relative to its length.
const HEAD_ASPECT: f64 = 0.95;
const SEGMENTS: usize = 32;

pub fn middle_of(start: Point, tip: Point, bend: Bend) -> Point {
    let line = tip - start;
    start + line * bend.along + line.turned() * bend.across
}

/// The bend that puts the middle handle at `m`. A zero-length arrow has none and keeps `fallback`.
pub fn bend_for(start: Point, tip: Point, m: Point, fallback: Bend) -> Bend {
    let line = tip - start;
    let l2 = line.dot(line);
    if l2 < 1e-6 {
        return fallback;
    }
    let d = m - start;
    Bend { along: d.dot(line) / l2, across: d.dot(line.turned()) / l2 }
}

/// The Bezier control point that makes the curve itself pass through the middle handle.
pub fn control_for(start: Point, m: Point, tip: Point) -> Point {
    m * 2.0 - (start + tip) * 0.5
}

pub fn curve_at(a: Point, c: Point, b: Point, t: f64) -> Point {
    a.mix(c, t).mix(c.mix(b, t), t)
}

/// Turns `p` around `pivot` to the nearest multiple of 15 degrees, at the same distance.
pub fn snap_angle(pivot: Point, p: Point) -> Point {
    let step = std::f64::consts::PI / 12.0;
    let d = p - pivot;
    let angle = (d.y.atan2(d.x) / step).round() * step;
    pivot + pt(angle.cos(), angle.sin()) * d.length()
}

pub struct Outline {
    /// One closed polygon for body and head together, so no seam can show between them.
    pub points: Vec<Point>,
    /// Centre of the head's base: on the curve, where the body ends.
    pub base: Point,
    pub head_length: f64,
}

/// `m` is passed in because it trails behind the stored bend while the spring runs.
pub fn outline(start: Point, m: Point, tip: Point, width: f64) -> Outline {
    let c = control_for(start, m, tip);
    let at = |t: f64| curve_at(start, c, tip, t);
    let step = 1.0 / SEGMENTS as f64;

    let length: f64 = (0..SEGMENTS).map(|i| at(i as f64 * step).distance(at((i + 1) as f64 * step))).sum();
    let head_length = (length * HEAD_SHARE).min(width * HEAD_MAX).max(width * HEAD_MIN).min(length * HEAD_MOST);

    // Walk back from the tip to the point of the curve that is one head length away from it.
    let (mut near, mut far) = (1.0, 1.0);
    while far > 0.0 && at(far).distance(tip) < head_length {
        near = far;
        far = f64::max(0.0, far - step);
    }
    for _ in 0..20 {
        let t = (near + far) / 2.0;
        if at(t).distance(tip) < head_length {
            near = t;
        } else {
            far = t;
        }
    }
    let end = far;
    let base = at(end);
    // Pointing from there to the tip makes the head follow the curve and sit exactly on the body.
    let ahead = (tip - base).unit().unwrap_or(pt(1.0, 0.0));

    let half_head = head_length * HEAD_ASPECT / 2.0;
    let widest = (width / 2.0).min(half_head * 0.6);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut side = ahead.turned();
    for i in (0..=SEGMENTS).rev() {
        let share = i as f64 * step;
        let t = end * share;
        if i < SEGMENTS {
            let slope = (c - start) * (1.0 - t) + (tip - c) * t;
            side = slope.unit().map_or(side, Point::turned);
        }
        let half = widest * (TAIL_WIDTH + (1.0 - TAIL_WIDTH) * share);
        left.push(at(t) + side * half);
        right.push(at(t) - side * half);
    }

    let wing = ahead.turned() * half_head;
    let mut points = vec![tip, base + wing];
    points.append(&mut left);
    // A round tail.
    let (r, back) = (widest * TAIL_WIDTH, side.turned());
    points.extend((1..6).map(|i| {
        let a = std::f64::consts::PI * i as f64 / 6.0;
        start + side * (a.cos() * r) + back * (a.sin() * r)
    }));
    points.extend(right.into_iter().rev());
    points.push(base - wing);
    Outline { points, base, head_length }
}

/// Distance from `p` to the centre line.
pub fn distance_to_curve(p: Point, start: Point, m: Point, tip: Point) -> f64 {
    let c = control_for(start, m, tip);
    let at = |i: usize| curve_at(start, c, tip, i as f64 / SEGMENTS as f64);
    (0..SEGMENTS).map(|i| p.to_segment(at(i), at(i + 1))).fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Point = pt(100.0, 100.0);
    fn near(a: Point, b: Point) {
        assert!(a.distance(b) < 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn bends_18_percent_by_default() {
        near(middle_of(S, pt(500.0, 100.0), DEFAULT_BEND), pt(300.0, 100.0 - 0.18 * 400.0));
    }

    #[test]
    fn passes_through_the_middle_handle() {
        let (s, m, t) = (pt(3.0, 8.0), pt(90.0, -40.0), pt(140.0, 77.0));
        near(control_for(s, m, t), pt(180.0 - 143.0 / 2.0, -80.0 - 85.0 / 2.0));
        near(curve_at(s, control_for(s, m, t), t, 0.5), m);
    }

    #[test]
    fn finds_the_bend_again_from_the_handle() {
        let b = Bend { along: 0.3, across: 0.44 };
        let tip = pt(230.0, 410.0);
        let got = bend_for(S, tip, middle_of(S, tip, b), STRAIGHT);
        assert!((got.along - 0.3).abs() < 1e-9 && (got.across - 0.44).abs() < 1e-9);
        assert_eq!(bend_for(S, S, tip, b), b);
    }

    #[test]
    fn keeps_its_shape_when_stretched_and_turned() {
        let b = Bend { along: 0.35, across: 0.25 };
        let a = middle_of(S, pt(500.0, 100.0), b) - S;
        // Twice as long and a quarter turn.
        near(middle_of(S, pt(100.0, 900.0), b) - S, a.turned() * 2.0);
    }

    #[test]
    fn head_sits_on_the_curve_and_points_along_it() {
        let tip = pt(500.0, 100.0);
        for across in [-0.6, -0.18, 0.0, 0.3, 1.2] {
            let m = middle_of(S, tip, Bend { along: 0.4, across });
            let o = outline(S, m, tip, 8.0);
            assert_eq!(o.points[0], tip);
            assert!((o.base.distance(tip) - o.head_length).abs() < 1e-3);
            assert!(distance_to_curve(o.base, S, m, tip) < 0.5);
            // The wings are level with the base and equally far from it.
            let (l, r) = (o.points[1], *o.points.last().unwrap());
            near((l + r) * 0.5, o.base);
            assert!((l - o.base).dot(tip - o.base).abs() < 1e-6);
        }
    }

    #[test]
    fn head_scales_between_limits() {
        let head = |l: f64| {
            let tip = pt(100.0 + l, 100.0);
            outline(S, middle_of(S, tip, STRAIGHT), tip, 8.0).head_length
        };
        for (length, want) in [(60.0, 8.0 * 2.6), (200.0, 40.0), (3000.0, 48.0), (10.0, 6.0)] {
            assert!((head(length) - want).abs() < 1e-6, "{length}: {}", head(length));
        }
    }

    #[test]
    fn is_thin_at_the_start_and_wide_at_the_head() {
        let tip = pt(500.0, 100.0);
        let o = outline(S, middle_of(S, tip, STRAIGHT), tip, 8.0);
        let body = &o.points[2..o.points.len() - 1];
        let width_at = |x: f64| 2.0 * body.iter().filter(|p| (p.x - x).abs() < 8.0).map(|p| (p.y - 100.0).abs()).fold(0.0, f64::max);
        assert!(width_at(100.0) < 3.0 && width_at(440.0) > 7.0);
    }

    #[test]
    fn never_makes_an_invalid_point() {
        let p = pt(5.0, 5.0);
        for (s, m, t) in [(p, p, p), (p, pt(90.0, 5.0), p), (p, pt(-40.0, 5.0), pt(50.0, 5.0)), (p, p, pt(6.0, 5.0))] {
            assert!(outline(s, m, t, 8.0).points.iter().all(|q| q.x.is_finite() && q.y.is_finite()));
        }
    }

    #[test]
    fn snaps_to_15_degree_steps_at_the_same_length() {
        near(snap_angle(pt(10.0, 10.0), pt(110.0, 17.0)), pt(10.0 + 100f64.hypot(7.0), 10.0));
        for deg in (0..360).step_by(7) {
            let a = (deg as f64).to_radians();
            let q = snap_angle(pt(0.0, 0.0), pt(a.cos(), a.sin()) * 50.0);
            let steps = q.y.atan2(q.x).to_degrees() / 15.0;
            assert!((steps - steps.round()).abs() < 1e-9 && (q.length() - 50.0).abs() < 1e-9);
        }
    }
}
