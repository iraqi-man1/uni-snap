//! Annotations. Each one stays a separate object until export.
use crate::arrow::{self, bend_for, distance_to_curve, middle_of, snap_angle, Bend};
use crate::selection::{resize_rect, Handle, HANDLES};
use crate::text::{direction_of, Dir, LINE_HEIGHT};
use crate::{pt, Point, Rect};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Arrow,
    Text,
    Rect,
    Highlight,
    Pixelate,
    Cover,
    Step,
}
/// New kinds go to the end: stored styles are found by position.
pub const KINDS: [Kind; 7] = [Kind::Arrow, Kind::Text, Kind::Rect, Kind::Highlight, Kind::Pixelate, Kind::Cover, Kind::Step];

impl Kind {
    pub fn has_color(self) -> bool {
        self != Kind::Pixelate
    }
    pub fn has_size(self) -> bool {
        self != Kind::Cover
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Arrow { start: Point, tip: Point, bend: Bend },
    /// `at.x` is where lines start: the left edge for English, the right edge for Arabic.
    Text { at: Point, text: String },
    /// Whole pixels, so the line stays sharp.
    Rect(Rect),
    Highlight(Vec<Point>),
    /// Whole pixels, so no edge pixel is ever a mix that still holds some of the original.
    Pixelate(Rect),
    /// One flat colour. Nothing of what lies below is left.
    Cover(Rect),
    /// A numbered circle around `at`.
    Step { at: Point, n: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub id: u32,
    /// 0xRRGGBB
    pub color: u32,
    /// The size setting: the widest part of an arrow, the line of a rectangle or highlighter, the
    /// letter size of a text, the block of a pixelated area, the circle of a number.
    pub width: f64,
    pub shape: Shape,
}
pub type List = Vec<Rc<Annotation>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Start,
    Middle,
    Tip,
    Side(Handle),
}

/// A rectangle that need not lie on whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn center(&self) -> Point {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// Grown by `by` on every side.
    pub fn grown(&self, by: f64) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x <= self.right() && p.y <= self.bottom()
    }
    pub fn overlaps(&self, o: &Area) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
}
impl From<Rect> for Area {
    fn from(r: Rect) -> Self {
        Self::new(r.x as f64, r.y as f64, r.w as f64, r.h as f64)
    }
}

/// The width of one line of text. DirectWrite answers in the app; tests use a simple stand-in.
pub trait Measure {
    fn line_width(&self, line: &str, size: f64) -> f64;
}

/// The space a text takes up.
pub fn text_area(at: Point, text: &str, size: f64, m: &dyn Measure) -> Area {
    let w = text.split('\n').map(|l| m.line_width(l, size)).fold(1.0, f64::max);
    let x = if direction_of(text, Dir::Ltr) == Dir::Rtl { at.x - w } else { at.x };
    Area::new(x, at.y, w, text.split('\n').count() as f64 * size * LINE_HEIGHT)
}

impl Annotation {
    pub fn kind(&self) -> Kind {
        match self.shape {
            Shape::Arrow { .. } => Kind::Arrow,
            Shape::Text { .. } => Kind::Text,
            Shape::Rect(_) => Kind::Rect,
            Shape::Highlight(_) => Kind::Highlight,
            Shape::Pixelate(_) => Kind::Pixelate,
            Shape::Cover(_) => Kind::Cover,
            Shape::Step { .. } => Kind::Step,
        }
    }

    fn with(&self, shape: Shape) -> Self {
        Self { shape, ..*self }
    }

    /// The settled middle handle of an arrow.
    pub fn middle(&self) -> Option<Point> {
        match self.shape {
            Shape::Arrow { start, tip, bend } => Some(middle_of(start, tip, bend)),
            _ => None,
        }
    }

    pub fn moved(&self, dx: f64, dy: f64) -> Self {
        let d = pt(dx, dy);
        let whole = |r: &Rect| Rect { x: r.x + dx.round() as i32, y: r.y + dy.round() as i32, ..*r };
        self.with(match &self.shape {
            Shape::Arrow { start, tip, bend } => Shape::Arrow { start: *start + d, tip: *tip + d, bend: *bend },
            Shape::Text { at, text } => Shape::Text { at: *at + d, text: text.clone() },
            Shape::Rect(r) => Shape::Rect(whole(r)),
            Shape::Pixelate(r) => Shape::Pixelate(whole(r)),
            Shape::Cover(r) => Shape::Cover(whole(r)),
            Shape::Step { at, n } => Shape::Step { at: *at + d, n: *n },
            Shape::Highlight(points) => Shape::Highlight(points.iter().map(|p| *p + d).collect()),
        })
    }

    /// The visible handles. `middle` is the arrow's middle handle while its spring runs.
    /// Later ones win when they lie on top of each other.
    pub fn grips(&self, middle: Option<Point>) -> Vec<(Grip, Point)> {
        match self.shape {
            Shape::Arrow { start, tip, bend } => {
                vec![(Grip::Middle, middle.unwrap_or(middle_of(start, tip, bend))), (Grip::Start, start), (Grip::Tip, tip)]
            }
            Shape::Rect(r) | Shape::Pixelate(r) | Shape::Cover(r) => HANDLES.map(|h| (Grip::Side(h), h.on(r))).to_vec(),
            _ => vec![],
        }
    }

    pub fn grip_at(&self, p: Point, middle: Option<Point>, reach: f64) -> Option<(Grip, Point)> {
        let mut best = None;
        let mut least = reach;
        for (grip, at) in self.grips(middle) {
            if p.distance(at) <= least {
                least = p.distance(at);
                best = Some((grip, at));
            }
        }
        best
    }

    /// Puts one handle at `to`. Moving an arrow's end keeps the shape of its bend. `snap` turns an
    /// arrow in 15 degree steps.
    pub fn with_grip(&self, grip: Grip, to: Point, snap: bool, bounds: (u32, u32)) -> Self {
        let whole = |p: Point| (p.x.round() as i32, p.y.round() as i32);
        let resized = |r: Rect, h: Handle| resize_rect(r, h, whole(h.on(r)), whole(to), bounds);
        self.with(match (&self.shape, grip) {
            (Shape::Arrow { start: _, tip, bend }, Grip::Start) => {
                Shape::Arrow { start: if snap { snap_angle(*tip, to) } else { to }, tip: *tip, bend: *bend }
            }
            (Shape::Arrow { start, tip: _, bend }, Grip::Tip) => {
                Shape::Arrow { start: *start, tip: if snap { snap_angle(*start, to) } else { to }, bend: *bend }
            }
            (Shape::Arrow { start, tip, bend }, Grip::Middle) => {
                Shape::Arrow { start: *start, tip: *tip, bend: bend_for(*start, *tip, to, *bend) }
            }
            (Shape::Rect(r), Grip::Side(h)) => Shape::Rect(resized(*r, h)),
            (Shape::Pixelate(r), Grip::Side(h)) => Shape::Pixelate(resized(*r, h)),
            (Shape::Cover(r), Grip::Side(h)) => Shape::Cover(resized(*r, h)),
            (other, _) => other.clone(),
        })
    }

    pub fn straightened(&self) -> Self {
        match self.shape {
            Shape::Arrow { start, tip, .. } => self.with(Shape::Arrow { start, tip, bend: arrow::STRAIGHT }),
            _ => self.clone(),
        }
    }

    /// Whether a point within `slack` pixels grabs the object.
    pub fn hit(&self, p: Point, slack: f64, m: &dyn Measure) -> bool {
        match &self.shape {
            Shape::Arrow { start, tip, bend } => {
                distance_to_curve(p, *start, middle_of(*start, *tip, *bend), *tip) <= self.width / 2.0 + slack
            }
            Shape::Text { at, text } => text_area(*at, text, self.width, m).grown(slack).contains(p),
            Shape::Pixelate(r) | Shape::Cover(r) => Area::from(*r).grown(slack).contains(p),
            Shape::Step { at, .. } => p.distance(*at) <= self.width / 2.0 + slack / 2.0,
            // Only the line, so what is inside the rectangle can still be reached.
            Shape::Rect(r) => {
                let inner = Area::from(*r).grown(-self.width - slack);
                Area::from(*r).grown(slack).contains(p) && !(inner.w > 0.0 && inner.h > 0.0 && inner.contains(p))
            }
            Shape::Highlight(points) => {
                let near = points.iter().zip(points.iter().skip(1).chain(points.last())).map(|(a, b)| p.to_segment(*a, *b));
                near.fold(f64::INFINITY, f64::min) <= self.width / 2.0 + slack / 2.0
            }
        }
    }
}

/// Swaps one object for its new version, or adds it on top.
pub fn put(list: &List, item: Rc<Annotation>) -> List {
    let mut list = list.clone();
    match list.iter_mut().find(|o| o.id == item.id) {
        Some(o) => *o = item,
        None => list.push(item),
    }
    list
}

/// The topmost object at a point.
pub fn object_at<'a>(list: &'a List, p: Point, slack: f64, m: &dyn Measure) -> Option<&'a Rc<Annotation>> {
    list.iter().rev().find(|o| o.hit(p, slack, m))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::arrow::DEFAULT_BEND;
    const B: (u32, u32) = (1000, 800);

    /// Every letter is half as wide as it is high.
    pub struct Mono;
    impl Measure for Mono {
        fn line_width(&self, line: &str, size: f64) -> f64 {
            line.chars().count() as f64 * size / 2.0
        }
    }
    fn make(shape: Shape) -> Annotation {
        Annotation { id: 1, color: 0, width: 8.0, shape }
    }
    fn arrow() -> Annotation {
        make(Shape::Arrow { start: pt(100.0, 100.0), tip: pt(500.0, 100.0), bend: DEFAULT_BEND })
    }

    #[test]
    fn a_dragged_handle_is_exactly_under_the_pointer() {
        let to = pt(317.25, 41.5);
        for g in [Grip::Start, Grip::Tip, Grip::Middle] {
            let a = arrow().with_grip(g, to, false, B);
            let at = a.grips(None).into_iter().find(|(x, _)| *x == g).unwrap().1;
            assert!(at.distance(to) < 1e-9, "{g:?}");
        }
    }

    #[test]
    fn arrows_are_easy_to_hit() {
        let a = arrow();
        let m = a.middle().unwrap();
        assert!(a.hit(m + pt(0.0, 13.0), 10.0, &Mono) && !a.hit(m + pt(0.0, 20.0), 10.0, &Mono));
        assert_eq!(a.grip_at(pt(508.0, 108.0), None, 14.0).unwrap().0, Grip::Tip);
        assert_eq!(a.grip_at(pt(520.0, 100.0), None, 14.0), None);
        let dot = make(Shape::Arrow { start: pt(5.0, 5.0), tip: pt(5.0, 5.0), bend: DEFAULT_BEND });
        assert_eq!(dot.grip_at(pt(5.0, 5.0), None, 14.0).unwrap().0, Grip::Tip);
    }

    #[test]
    fn rectangles_stay_on_whole_pixels() {
        let r = make(Shape::Rect(Rect::new(100, 100, 200, 120)));
        assert_eq!(r.moved(3.4, -2.6).shape, Shape::Rect(Rect::new(103, 97, 200, 120)));
        let se = r.with_grip(Grip::Side(Handle::SE), pt(350.4, 260.7), false, B);
        assert_eq!(se.shape, Shape::Rect(Rect::new(100, 100, 250, 161)));
    }

    #[test]
    fn a_rectangle_is_grabbed_by_its_line_and_a_pixelated_area_by_its_inside() {
        let area = Rect::new(100, 100, 200, 120);
        let r = make(Shape::Rect(area));
        assert!(r.hit(pt(200.0, 106.0), 10.0, &Mono) && !r.hit(pt(200.0, 160.0), 10.0, &Mono));
        assert!(make(Shape::Pixelate(area)).hit(pt(200.0, 160.0), 10.0, &Mono));
    }

    #[test]
    fn a_stroke_and_a_text_can_be_grabbed() {
        let h = make(Shape::Highlight(vec![pt(0.0, 0.0), pt(100.0, 0.0), pt(100.0, 50.0)]));
        assert!(h.hit(pt(50.0, 8.0), 10.0, &Mono) && !h.hit(pt(50.0, 25.0), 10.0, &Mono));
        let at = pt(300.0, 50.0);
        assert_eq!(text_area(at, "abc\nd", 10.0, &Mono), Area::new(300.0, 50.0, 15.0, 30.0));
        assert_eq!(text_area(at, "سلام", 10.0, &Mono), Area::new(280.0, 50.0, 20.0, 15.0), "Arabic grows to the left");
    }

    #[test]
    fn the_topmost_object_wins_and_lists_share_the_rest() {
        let list: List = vec![Rc::new(arrow()), Rc::new(Annotation { id: 2, ..arrow() })];
        let m = arrow().middle().unwrap();
        assert_eq!(object_at(&list, m, 5.0, &Mono).unwrap().id, 2);
        let next = put(&list, Rc::new(arrow().moved(1.0, 0.0)));
        assert_eq!(next.len(), 2);
        assert!(Rc::ptr_eq(&next[1], &list[1]) && next[0].id == 1);
    }
}
