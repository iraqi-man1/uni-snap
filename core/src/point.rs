use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub const fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

impl Point {
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn distance(self, o: Point) -> f64 {
        (self - o).length()
    }
    pub fn dot(self, o: Point) -> f64 {
        self.x * o.x + self.y * o.y
    }
    /// A quarter turn.
    pub fn turned(self) -> Point {
        pt(-self.y, self.x)
    }
    pub fn mix(self, o: Point, t: f64) -> Point {
        self + (o - self) * t
    }
    pub fn unit(self) -> Option<Point> {
        let l = self.length();
        (l > 1e-6).then(|| self * (1.0 / l))
    }
    /// Distance to a line segment.
    pub fn to_segment(self, a: Point, b: Point) -> f64 {
        let ab = b - a;
        let l2 = ab.dot(ab);
        let t = if l2 > 0.0 { ((self - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        self.distance(a.mix(b, t))
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        pt(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Point {
    type Output = Point;
    fn sub(self, o: Point) -> Point {
        pt(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, k: f64) -> Point {
        pt(self.x * k, self.y * k)
    }
}
