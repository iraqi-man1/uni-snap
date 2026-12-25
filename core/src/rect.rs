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
