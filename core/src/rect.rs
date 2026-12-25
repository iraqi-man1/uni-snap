use serde::{Deserialize, Serialize};

/// A rectangle in physical pixels. On the virtual desktop `x` and `y` can be negative, because
/// monitors left of or above the primary one have negative coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }

    /// The part inside `outer`, relative to it.
    pub fn within(&self, outer: Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(outer.x), self.y.max(outer.y));
        let (r, b) = (self.right().min(outer.right()), self.bottom().min(outer.bottom()));
        (r > x && b > y).then(|| Rect::new(x - outer.x, y - outer.y, (r - x) as u32, (b - y) as u32))
    }

    /// The left and top edges are inside; the right and bottom edges are not.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let (dx, dy) = (x as i64 - self.x as i64, y as i64 - self.y as i64);
        dx >= 0 && dy >= 0 && dx < self.w as i64 && dy < self.h as i64
    }
}

/// Index of the monitor that holds a virtual-desktop point.
pub fn monitor_at(monitors: &[Rect], x: i32, y: i32) -> Option<usize> {
    monitors.iter().position(|m| m.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_a_window_to_its_monitor() {
        let left = Rect::new(-1920, 200, 1920, 1080);
        assert_eq!(Rect::new(-100, 100, 300, 300).within(left), Some(Rect::new(1820, 0, 100, 200)));
        assert_eq!(Rect::new(0, 200, 50, 50).within(left), None);
    }

    #[test]
    fn finds_monitors_at_negative_coordinates() {
        let monitors = [
            Rect::new(0, 0, 3840, 2160),
            Rect::new(-1920, 200, 1920, 1080),
            Rect::new(400, -1440, 2560, 1440),
        ];
        assert_eq!(monitor_at(&monitors, 0, 0), Some(0));
        assert_eq!(monitor_at(&monitors, -1, 200), Some(1));
        assert_eq!(monitor_at(&monitors, -1920, 1279), Some(1));
        assert_eq!(monitor_at(&monitors, 400, -1), Some(2));
        assert_eq!(monitor_at(&monitors, -1, 0), None);
        assert_eq!(monitor_at(&monitors, 3840, 0), None);
    }
}
