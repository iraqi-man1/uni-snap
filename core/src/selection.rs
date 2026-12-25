//! Making, moving and resizing a rectangle of whole pixels inside a monitor.
use crate::{Point, Rect};

/// A pixel position.
pub type Px = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}
use Handle::*;
pub const HANDLES: [Handle; 8] = [NW, N, NE, E, SE, S, SW, W];

/// Which edge a handle moves on one axis.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Low,
    High,
    None,
}

impl Handle {
    fn edges(self) -> (Edge, Edge) {
        let h = match self {
            NW | W | SW => Edge::Low,
            NE | E | SE => Edge::High,
            _ => Edge::None,
        };
        let v = match self {
            NW | N | NE => Edge::Low,
            SW | S | SE => Edge::High,
            _ => Edge::None,
        };
        (h, v)
    }

    pub fn is_corner(self) -> bool {
        let (h, v) = self.edges();
        h != Edge::None && v != Edge::None
    }

    /// Where the handle sits on a rectangle.
    pub fn on(self, r: Rect) -> Point {
        let at = |e, lo: i32, size: u32| {
            lo as f64
                + match e {
                    Edge::Low => 0.0,
                    Edge::High => size as f64,
                    Edge::None => size as f64 / 2.0,
                }
        };
        let (h, v) = self.edges();
        Point { x: at(h, r.x, r.w), y: at(v, r.y, r.h) }
    }
}

/// A shorter drag is a click, not a selection.
pub const MIN_DRAG: i32 = 3;

/// The pixel under a position, kept inside the monitor.
pub fn pixel(p: Point, bounds: (u32, u32)) -> Px {
    let at = |v: f64, max: u32| (v.floor() as i32).clamp(0, max as i32 - 1);
    (at(p.x, bounds.0), at(p.y, bounds.1))
}

/// Both end pixels are included, so a drag from corner to corner covers the whole monitor.
pub fn from_drag(a: Px, b: Px) -> Rect {
    Rect::new(a.0.min(b.0), a.1.min(b.1), a.0.abs_diff(b.0) + 1, a.1.abs_diff(b.1) + 1)
}

pub fn is_click(a: Px, b: Px) -> bool {
    (a.0 - b.0).abs() < MIN_DRAG && (a.1 - b.1).abs() < MIN_DRAG
}

/// Moves without changing the size, and stops at the monitor's edges.
pub fn move_rect(r: Rect, from: Px, to: Px, bounds: (u32, u32)) -> Rect {
    let at = |v: i32, size: u32, max: u32| v.clamp(0, max as i32 - size as i32);
    Rect { x: at(r.x + to.0 - from.0, r.w, bounds.0), y: at(r.y + to.1 - from.1, r.h, bounds.1), ..r }
}

/// One axis: `lo` and `hi` are edges, so `hi` is one past the last pixel.
fn resize_axis(lo: i32, hi: i32, edge: Edge, from: i32, to: i32, max: i32) -> (i32, i32) {
    let (fixed, start) = match edge {
        Edge::None => return (lo, hi),
        Edge::Low => (hi, lo),
        Edge::High => (lo, hi),
    };
    // The pointer cannot leave the screen, so its first and last pixel stand for the screen edge.
    let mut moved = match to {
        t if t <= 0 => 0,
        t if t >= max - 1 => max,
        t => (start + t - from).clamp(0, max),
    };
    if moved == fixed {
        moved = match edge {
            Edge::Low if fixed > 0 => fixed - 1,
            Edge::Low => 1,
            _ if fixed < max => fixed + 1,
            _ => max - 1,
        };
    }
    (fixed.min(moved), fixed.max(moved))
}

/// Drags one edge or corner. Dragging past the opposite edge flips the rectangle.
pub fn resize_rect(r: Rect, handle: Handle, from: Px, to: Px, bounds: (u32, u32)) -> Rect {
    let (h, v) = handle.edges();
    let (x1, x2) = resize_axis(r.x, r.right(), h, from.0, to.0, bounds.0 as i32);
    let (y1, y2) = resize_axis(r.y, r.bottom(), v, from.1, to.1, bounds.1 as i32);
    Rect::new(x1, y1, (x2 - x1) as u32, (y2 - y1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pt;
    const B: (u32, u32) = (1000, 800);
    const R: Rect = Rect::new(100, 200, 300, 150);

    #[test]
    fn finds_the_pixel_inside_the_monitor() {
        assert_eq!(pixel(pt(-5.0, 9999.0), (100, 50)), (0, 49));
        assert_eq!(pixel(pt(12.9, 3.0), (100, 50)), (12, 3));
    }

    #[test]
    fn includes_both_end_pixels_in_any_direction() {
        assert_eq!(from_drag((0, 0), (999, 799)), Rect::new(0, 0, 1000, 800));
        assert_eq!(from_drag((9, 9), (5, 7)), Rect::new(5, 7, 5, 3));
        assert!(is_click((5, 5), (7, 6)) && !is_click((5, 5), (5, 8)));
    }

    #[test]
    fn moves_with_a_fixed_size_and_stops_at_the_edges() {
        assert_eq!(move_rect(R, (0, 0), (7, -9), B), Rect::new(107, 191, 300, 150));
        assert_eq!(move_rect(R, (0, 0), (5000, -5000), B), Rect::new(700, 0, 300, 150));
    }

    #[test]
    fn resizes_only_the_dragged_edges() {
        assert_eq!(resize_rect(R, E, (402, 0), (412, 90), B), Rect::new(100, 200, 310, 150));
        assert_eq!(resize_rect(R, NW, (100, 200), (90, 220), B), Rect::new(90, 220, 310, 130));
        assert_eq!(resize_rect(R, W, (100, 0), (450, 0), B), Rect::new(400, 200, 50, 150), "flips");
    }

    #[test]
    fn reaches_the_screen_edge_when_grabbed_off_centre() {
        assert_eq!(resize_rect(R, SE, (394, 344), (999, 799), B), Rect::new(100, 200, 900, 600));
        assert_eq!(resize_rect(R, NW, (106, 206), (0, 0), B), Rect::new(0, 0, 400, 350));
    }

    #[test]
    fn is_always_a_non_empty_rectangle_inside_the_monitor() {
        for start in [R, Rect::new(0, 0, 1, 1), Rect::new(999, 799, 1, 1), Rect::new(0, 0, 1000, 800)] {
            for h in HANDLES {
                for x in (0..1000).step_by(37) {
                    for y in (0..800).step_by(47) {
                        let g = resize_rect(start, h, (100, 200), (x, y), B);
                        assert!(g.x >= 0 && g.y >= 0 && g.w >= 1 && g.h >= 1 && g.right() <= 1000 && g.bottom() <= 800, "{h:?} {g:?}");
                    }
                }
            }
        }
    }
}
