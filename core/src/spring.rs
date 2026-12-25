//! The spring that lets an arrow's bend trail behind its ends. Time is in seconds.
use crate::{pt, Point};

pub const STIFFNESS: f64 = 240.0;
pub const RATIO: f64 = 0.72;
pub const MAX_DT: f64 = 0.032;
pub const SUBSTEPS: u32 = 4;
/// Closer (pixels) and slower (pixels per second) than this cannot be seen.
const REST_DISTANCE: f64 = 0.1;
const REST_SPEED: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub pos: Point,
    pub v: Point,
}

impl Spring {
    pub fn at(pos: Point) -> Self {
        Self { pos, v: pt(0.0, 0.0) }
    }

    /// Moves forward. Returns true once it rests exactly on the target.
    pub fn step(&mut self, target: Point, elapsed: f64) -> bool {
        let damping = 2.0 * RATIO * STIFFNESS.sqrt();
        let dt = elapsed.clamp(0.0, MAX_DT) / SUBSTEPS as f64;
        for _ in 0..SUBSTEPS {
            self.v = self.v + ((target - self.pos) * STIFFNESS - self.v * damping) * dt;
            self.pos = self.pos + self.v * dt;
        }
        let settled = self.pos.distance(target) < REST_DISTANCE && self.v.length() < REST_SPEED;
        if settled {
            *self = Self::at(target);
        }
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TARGET: Point = pt(300.0, -120.0);

    fn run(hz: f64, seconds: f64) -> Spring {
        let mut s = Spring::at(pt(0.0, 0.0));
        for _ in 0..(hz * seconds).round() as u32 {
            s.step(TARGET, 1.0 / hz);
        }
        s
    }

    #[test]
    fn follows_the_given_formula() {
        let mut s = Spring::at(pt(0.0, 0.0));
        s.step(TARGET, 0.016);
        let d = 2.0 * 0.72 * 240f64.sqrt();
        let (mut pos, mut v) = (0.0, 0.0);
        for _ in 0..4 {
            v += ((300.0 - pos) * 240.0 - v * d) * 0.004;
            pos += v * 0.004;
        }
        assert!((s.pos.x - pos).abs() < 1e-9);
    }

    #[test]
    fn behaves_the_same_at_60_and_144_hz() {
        for time in [0.05, 0.1, 0.15, 0.25, 0.5] {
            // Whole frames do not end at exactly the same time: allow a small part of the 323 px.
            assert!(run(60.0, time).pos.distance(run(144.0, time).pos) < 323.0 * 0.04, "{time}");
        }
    }

    #[test]
    fn overshoots_slightly_then_stops_exactly() {
        let mut s = Spring::at(pt(0.0, 0.0));
        let (mut frames, mut most) = (0, 0f64);
        while !s.step(TARGET, 1.0 / 60.0) {
            most = most.max(s.pos.x);
            frames += 1;
            assert!(frames < 60);
        }
        assert!(most > 300.0 && most < 318.0);
        assert_eq!(s, Spring::at(TARGET));
    }

    #[test]
    fn stays_stable_after_a_long_pause() {
        let (mut a, mut b) = (Spring::at(pt(0.0, 0.0)), Spring::at(pt(0.0, 0.0)));
        a.step(TARGET, 10.0);
        b.step(TARGET, MAX_DT);
        assert_eq!(a, b);
    }
}
