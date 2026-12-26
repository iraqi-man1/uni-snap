//! One monitor's capture while it is edited: the selected area, the annotations with their history,
//! the tool, and whatever is being dragged or typed. The app only passes input in and draws.
use crate::arrow::DEFAULT_BEND;
use crate::history::History;
use crate::objects::{object_at, put, text_area, Annotation, Area, Grip, Kind, List, Measure, Shape, KINDS};
use crate::selection::{from_drag, is_click, move_rect, pixel, resize_rect, Handle, HANDLES};
use crate::spring::Spring;
use crate::text::{direction_of, tidy, Dir, TextEdit, LINE_HEIGHT};
use crate::{pt, Point, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::rc::Rc;

pub const COLORS: [u32; 5] = [0xe5342b, 0xf0a020, 0x1f9d61, 0x2374e1, 0x15181e];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StrokeSize {
    S,
    M,
    L,
}
pub const SIZES: [StrokeSize; 3] = [StrokeSize::S, StrokeSize::M, StrokeSize::L];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub color: u32,
    pub size: StrokeSize,
}

/// One style per tool, in the order of `KINDS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<Style>", into = "Vec<Style>")]
pub struct Styles(pub [Style; KINDS.len()]);

/// A list from an older version is shorter: the new tools get their default.
impl From<Vec<Style>> for Styles {
    fn from(stored: Vec<Style>) -> Self {
        let mut all = Self::default();
        for (to, from) in all.0.iter_mut().zip(stored) {
            if COLORS.contains(&from.color) {
                *to = from;
            }
        }
        all
    }
}
impl From<Styles> for Vec<Style> {
    fn from(s: Styles) -> Self {
        s.0.to_vec()
    }
}

impl Default for Styles {
    fn default() -> Self {
        let mut all = [Style { color: COLORS[0], size: StrokeSize::M }; KINDS.len()];
        all[Kind::Highlight as usize].color = COLORS[1];
        all[Kind::Cover as usize].color = COLORS[4];
        Self(all)
    }
}

/// Pixels at 100%, so a size looks the same on every monitor. See `Annotation::width`.
pub fn width_of(kind: Kind, size: StrokeSize) -> f64 {
    let [s, m, l] = match kind {
        Kind::Arrow => [5.0, 8.0, 13.0],
        Kind::Text => [16.0, 24.0, 38.0],
        Kind::Rect => [2.0, 4.0, 7.0],
        Kind::Highlight => [14.0, 22.0, 34.0],
        // Large on purpose: small blocks leave text guessable.
        Kind::Pixelate => [12.0, 18.0, 28.0],
        Kind::Cover => [1.0; 3],
        Kind::Step => [24.0, 34.0, 48.0],
    };
    match size {
        StrokeSize::S => s,
        StrokeSize::M => m,
        StrokeSize::L => l,
    }
}

/// Pixels at 100%: how far from a handle, a body or the area's edge the pointer still grabs it.
const GRIP_REACH: f64 = 14.0;
const BODY_REACH: f64 = 10.0;
const EDGE_REACH: f64 = 8.0;
/// A shorter arrow is a click and draws nothing.
const MIN_LENGTH: f64 = 5.0;
/// Between recorded points of a highlighter stroke.
const POINT_STEP: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Draw(Kind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Cross,
    Text,
    Move,
    Hand,
    Resize(Handle),
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Grip(Grip),
    Body,
    Draw,
    NewArea,
    MoveArea,
    ResizeArea(Handle),
}

struct Drag {
    what: What,
    from: Point,
    /// From the pointer to the handle, so grabbing a handle off-centre does not make it jump.
    grip: Point,
    /// The object before the drag; for the area, its old rectangle.
    before: Option<Rc<Annotation>>,
    area: Option<Rect>,
    pointer: Point,
    snap: bool,
}

/// The text being typed. It enters the history only once typing ends.
pub struct Typing {
    pub id: u32,
    pub color: u32,
    pub size: f64,
    pub at: Point,
    pub edit: TextEdit,
}

impl Typing {
    pub fn area(&self, m: &dyn Measure) -> Area {
        text_area(self.at, &self.edit.text(), self.size, m)
    }
}

/// What a press of the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    Nothing,
    Taken,
    /// A new area begins here, so other monitors must drop theirs.
    NewArea,
}

pub struct Editor {
    bounds: (u32, u32),
    scale: f64,
    pub reduce_motion: bool,
    area: Option<Rect>,
    /// Windows on this monitor when the screen was frozen, front first.
    windows: Vec<Rect>,
    history: History<List>,
    selected: Option<u32>,
    tool: Tool,
    /// The kind whose style the toolbar shows: the selected object's, else the last tool's.
    kind: Kind,
    styles: Styles,
    typing: Option<Typing>,
    drag: Option<Drag>,
    draft: Option<Rc<Annotation>>,
    /// Middle handles still on their way to their settled place, by object.
    springs: HashMap<u32, Spring>,
    last_id: u32,
    /// Step numbers used by the captures before this one.
    steps_before: u32,
}

impl Editor {
    pub fn new(bounds: (u32, u32), scale: f64, styles: Styles) -> Self {
        Self {
            bounds,
            scale,
            reduce_motion: false,
            area: None,
            windows: vec![],
            history: History::default(),
            selected: None,
            tool: Tool::Select,
            kind: Kind::Arrow,
            styles,
            typing: None,
            drag: None,
            draft: None,
            springs: HashMap::new(),
            last_id: 0,
            steps_before: 0,
        }
    }

    pub fn area(&self) -> Option<Rect> {
        self.area
    }
    /// Without an area yet, a click selects the window under the pointer.
    pub fn set_windows(&mut self, windows: Vec<Rect>) {
        self.windows = windows;
    }
    pub fn window_at(&self, p: Point) -> Option<Rect> {
        if self.area.is_some() || self.drag.as_ref().is_some_and(|d| !is_click(pixel(d.from, self.bounds), pixel(p, self.bounds))) {
            return None;
        }
        self.windows.iter().find(|w| w.contains(p.x.floor() as i32, p.y.floor() as i32)).copied()
    }
    /// Selects an area directly. Does nothing once there is one.
    pub fn choose(&mut self, area: Rect) -> bool {
        let fits = area.x >= 0 && area.y >= 0 && area.w > 0 && area.h > 0 && area.right() <= self.bounds.0 as i32 && area.bottom() <= self.bounds.1 as i32;
        let free = self.area.is_none() && self.drag.is_none();
        if fits && free {
            self.area = Some(area);
        }
        fits && free
    }
    /// Steps count on from the captures of a guide.
    pub fn count_from(&mut self, steps_before: u32) {
        self.steps_before = steps_before;
    }
    /// Changes the number of the selected step. The next new step counts on from the highest one.
    pub fn change_step(&mut self, by: i32) -> bool {
        let Some(o) = self.find(self.selected).cloned() else { return false };
        let Shape::Step { at, n } = o.shape else { return false };
        let n = n.saturating_add_signed(by).clamp(1, 999);
        self.commit(Rc::new(Annotation { shape: Shape::Step { at, n }, ..(*o).clone() }));
        true
    }
    pub fn has_selected(&self) -> bool {
        self.find(self.selected).is_some()
    }
    /// Opens a finished capture again. What it held then is its first state.
    pub fn restore(&mut self, area: Rect, objects: List) {
        self.area = Some(area);
        self.last_id = objects.iter().map(|o| o.id).max().unwrap_or(0);
        self.history = History::new(objects);
    }
    /// Moves the selected object, or else the area, by whole pixels.
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        if self.drag.is_some() {
            return;
        }
        if let Some(o) = self.find(self.selected) {
            let next = o.moved(dx as f64, dy as f64);
            self.springs.clear();
            self.commit(Rc::new(next));
        } else if let Some(a) = self.area {
            self.area = Some(move_rect(a, (0, 0), (dx, dy), self.bounds));
        }
    }
    /// The number the next step gets.
    fn next_step(&self) -> u32 {
        self.objects().iter().filter_map(|o| if let Shape::Step { n, .. } = o.shape { Some(n) } else { None }).max().unwrap_or(self.steps_before) + 1
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn style(&self) -> Style {
        self.styles.0[self.kind as usize]
    }
    pub fn styles(&self) -> Styles {
        self.styles
    }
    pub fn set_styles(&mut self, styles: Styles) {
        self.styles = styles;
    }
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }
    pub fn typing(&self) -> Option<&Typing> {
        self.typing.as_ref()
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    /// The area itself is being made, moved or resized.
    pub fn dragging_area(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.area.is_some() || d.what == What::NewArea)
    }
    pub fn moving_area(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.what == What::MoveArea)
    }
    /// The finished objects, in their settled shapes. This is what gets exported.
    pub fn objects(&self) -> &List {
        self.history.present()
    }
    /// A new selection would lose something.
    pub fn has_work(&self) -> bool {
        !self.objects().is_empty() || self.typing.is_some()
    }

    fn find(&self, id: Option<u32>) -> Option<&Rc<Annotation>> {
        self.objects().iter().find(|o| Some(o.id) == id)
    }

    /// What to draw now, bottom first. A point comes with an arrow whose spring still runs.
    pub fn visible(&self) -> Vec<(Rc<Annotation>, Option<Point>)> {
        let list = match &self.draft {
            Some(d) => put(self.objects(), d.clone()),
            None => self.objects().clone(),
        };
        let typed = self.typing.as_ref().map(|t| t.id); // the text box shows it instead
        list.into_iter().filter(|o| Some(o.id) != typed).map(|o| (o.clone(), self.springs.get(&o.id).map(|s| s.pos))).collect()
    }

    /// The object whose handles are shown.
    pub fn active(&self) -> Option<(Rc<Annotation>, Option<Point>)> {
        let o = self.draft.as_ref().or_else(|| self.find(self.selected))?;
        Some((o.clone(), self.springs.get(&o.id).map(|s| s.pos)))
    }

    /// Moves the springs on. Returns true while any still runs.
    pub fn tick(&mut self, elapsed: f64) -> bool {
        let list = match &self.draft {
            Some(d) => put(self.objects(), d.clone()),
            None => self.objects().clone(),
        };
        self.springs.retain(|id, s| {
            let target = list.iter().find(|o| o.id == *id).and_then(|o| o.middle());
            target.is_some_and(|t| !s.step(t, elapsed))
        });
        !self.springs.is_empty()
    }

    // ---- Pointer ----

    /// What the pointer would grab at `p`.
    fn hit(&self, p: Point, m: &dyn Measure) -> Option<(What, Rc<Annotation>, Point)> {
        self.area?;
        if let Some(o) = self.find(self.selected) {
            let spring = self.springs.get(&o.id).map(|s| s.pos);
            if let Some((grip, at)) = o.grip_at(p, spring, GRIP_REACH * self.scale) {
                return Some((What::Grip(grip), o.clone(), at));
            }
        }
        if self.tool != Tool::Select {
            return None;
        }
        object_at(self.objects(), p, BODY_REACH * self.scale, m).map(|o| (What::Body, o.clone(), p))
    }

    fn hit_area(&self, p: Point) -> What {
        let Some(area) = self.area else { return What::NewArea };
        let reach = EDGE_REACH * self.scale;
        let corner = HANDLES.into_iter().filter(|h| h.is_corner()).find(|h| {
            let d = p - h.on(area);
            d.x.abs() <= reach && d.y.abs() <= reach
        });
        if let Some(h) = corner {
            return What::ResizeArea(h);
        }
        let a = Area::from(area);
        if a.grown(reach).contains(p) {
            for (h, d) in [(Handle::N, p.y - a.y), (Handle::S, p.y - a.bottom()), (Handle::W, p.x - a.x), (Handle::E, p.x - a.right())] {
                if d.abs() <= reach {
                    return What::ResizeArea(h);
                }
            }
            return What::MoveArea;
        }
        What::NewArea
    }

    fn in_area(&self, p: Point) -> bool {
        self.area.is_some_and(|a| a.contains(p.x.floor() as i32, p.y.floor() as i32))
    }

    pub fn cursor(&self, p: Point, m: &dyn Measure) -> Cursor {
        let what = match &self.drag {
            Some(d) => d.what,
            None => match (self.hit(p, m), self.tool) {
                (Some((what, ..)), _) => what,
                (None, Tool::Select) => self.hit_area(p),
                (None, Tool::Draw(kind)) => {
                    return if !self.in_area(p) {
                        Cursor::Arrow
                    } else if kind == Kind::Text {
                        Cursor::Text
                    } else {
                        Cursor::Cross
                    }
                }
            },
        };
        match what {
            What::Grip(Grip::Side(h)) | What::ResizeArea(h) => Cursor::Resize(h),
            What::Grip(_) => Cursor::Hand,
            What::Body | What::MoveArea => Cursor::Move,
            What::Draw | What::NewArea => Cursor::Cross,
        }
    }

    /// `blocked`: another monitor holds annotations, so no new area may begin here.
    pub fn down(&mut self, p: Point, snap: bool, blocked: bool, m: &dyn Measure) -> Down {
        // A click outside the text being typed only ends typing.
        if self.typing.is_some() {
            self.finish_typing();
            return Down::Taken;
        }
        let drag = |what| Drag { what, from: p, grip: pt(0.0, 0.0), before: None, area: None, pointer: p, snap };
        if let Some((what, o, at)) = self.hit(p, m) {
            let spring = self.springs.get(&o.id).map(|s| s.pos);
            self.draft = Some(match (what, spring) {
                // Take hold of the bend where it is seen now, not where its spring was heading.
                (What::Grip(Grip::Middle), Some(now)) => Rc::new(o.with_grip(Grip::Middle, now, false, self.bounds)),
                _ => o.clone(),
            });
            if matches!(what, What::Body | What::Grip(Grip::Middle)) {
                self.springs.remove(&o.id);
            }
            self.select(Some(o.id));
            self.drag = Some(Drag { grip: at - p, before: Some(o), ..drag(what) });
            return Down::Taken;
        }
        self.select(None);
        let Tool::Draw(kind) = self.tool else {
            let what = self.hit_area(p);
            if what == What::NewArea && (blocked || self.has_work()) {
                return Down::Nothing;
            }
            self.drag = Some(Drag { area: self.area, ..drag(what) });
            return if what == What::NewArea { Down::NewArea } else { Down::Taken };
        };
        if !self.in_area(p) {
            return Down::Taken;
        }
        let style = self.styles.0[kind as usize];
        let width = width_of(kind, style.size) * self.scale;
        if kind == Kind::Text {
            let old = object_at(self.objects(), p, 0.0, m).filter(|o| o.kind() == Kind::Text).cloned();
            match old {
                Some(o) => self.edit(&o),
                None => {
                    let id = self.new_id();
                    let at = p - pt(0.0, width * LINE_HEIGHT / 2.0);
                    self.typing = Some(Typing { id, color: style.color, size: width, at, edit: TextEdit::new("") });
                }
            }
            return Down::Taken;
        }
        let px = pixel(p, self.bounds);
        let shape = match kind {
            Kind::Arrow | Kind::Text => Shape::Arrow { start: p, tip: p, bend: DEFAULT_BEND },
            Kind::Rect => Shape::Rect(from_drag(px, px)),
            Kind::Pixelate => Shape::Pixelate(from_drag(px, px)),
            Kind::Cover => Shape::Cover(from_drag(px, px)),
            Kind::Step => Shape::Step { at: p, n: self.next_step() },
            Kind::Highlight => Shape::Highlight(vec![p]),
        };
        let o = Rc::new(Annotation { id: self.new_id(), color: style.color, width, shape });
        if kind == Kind::Step {
            self.draft = Some(o.clone()); // a click alone places it
        }
        self.drag = Some(Drag { before: Some(o), ..drag(What::Draw) });
        Down::Taken
    }

    fn new_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    /// Returns true when something changed on screen.
    pub fn moved(&mut self, p: Point, snap: bool) -> bool {
        let Some(d) = self.drag.as_mut() else { return false };
        if d.pointer == p && d.snap == snap {
            return false;
        }
        (d.pointer, d.snap) = (p, snap);
        let (what, from, to) = (d.what, d.from, p + d.grip);
        let (a, b) = (pixel(from, self.bounds), pixel(p, self.bounds));
        match (what, d.area, d.before.clone()) {
            (What::NewArea, ..) => self.area = (!is_click(a, b)).then(|| from_drag(a, b)),
            (What::MoveArea, Some(r), _) => self.area = Some(move_rect(r, a, b, self.bounds)),
            (What::ResizeArea(h), Some(r), _) => self.area = Some(resize_rect(r, h, a, b, self.bounds)),
            (What::Body, _, Some(o)) => self.draft = Some(Rc::new(o.moved(p.x - from.x, p.y - from.y))),
            (What::Grip(grip), _, Some(before)) => {
                let o = self.draft.clone().filter(|o| o.kind() == Kind::Arrow).unwrap_or(before);
                self.pull(&o, grip, to, snap);
            }
            (What::Draw, _, Some(before)) => {
                let o = self.draft.clone().unwrap_or(before);
                let boxed = |shape: fn(Rect) -> Shape| (!is_click(a, b)).then(|| Rc::new(Annotation { shape: shape(from_drag(a, b)), ..(*o).clone() }));
                match &o.shape {
                    Shape::Rect(_) => self.draft = boxed(Shape::Rect),
                    Shape::Pixelate(_) => self.draft = boxed(Shape::Pixelate),
                    Shape::Cover(_) => self.draft = boxed(Shape::Cover),
                    Shape::Step { n, .. } => self.draft = Some(Rc::new(Annotation { shape: Shape::Step { at: p, n: *n }, ..(*o).clone() })),
                    Shape::Highlight(points) => {
                        if points.last().is_some_and(|l| l.distance(p) >= POINT_STEP * self.scale) {
                            let mut points = points.clone();
                            points.push(p);
                            self.draft = Some(Rc::new(Annotation { shape: Shape::Highlight(points), ..(*o).clone() }));
                        }
                    }
                    _ => self.pull(&o, Grip::Tip, to, snap),
                }
            }
            _ => return false,
        }
        true
    }

    /// The handle follows the pointer exactly. Only an arrow's bend trails behind its ends.
    fn pull(&mut self, o: &Rc<Annotation>, grip: Grip, to: Point, snap: bool) {
        if let (Some(middle), true) = (o.middle(), matches!(grip, Grip::Start | Grip::Tip) && !self.reduce_motion) {
            // The spring starts from the bend as it is on screen now.
            self.springs.entry(o.id).or_insert(Spring::at(middle));
        }
        self.draft = Some(Rc::new(o.with_grip(grip, to, snap, self.bounds)));
    }

    /// Shift was pressed or released while the pointer rests.
    pub fn set_snap(&mut self, snap: bool) -> bool {
        self.drag.as_ref().map(|d| d.pointer).is_some_and(|p| self.moved(p, snap))
    }

    pub fn up(&mut self) {
        let (Some(drag), draft) = (self.drag.take(), self.draft.take()) else { return };
        if drag.what == What::NewArea && self.area.is_none() {
            // A click, not a drag: it keeps the old area, or takes the window under the pointer.
            self.area = drag.area.or_else(|| self.window_at(drag.pointer));
        }
        let Some(o) = draft else { return };
        let too_short = drag.what == What::Draw
            && match &o.shape {
                Shape::Arrow { start, tip, .. } => start.distance(*tip) < MIN_LENGTH * self.scale,
                Shape::Highlight(points) => points.len() < 2,
                _ => false,
            };
        if too_short {
            self.springs.remove(&o.id);
        } else {
            self.commit(o);
        }
    }

    /// Drops the drag in progress. Returns false when there was none.
    pub fn abort(&mut self) -> bool {
        let Some(d) = self.drag.take() else { return false };
        if let Some(o) = &d.before {
            self.springs.remove(&o.id);
        } else {
            self.area = d.area;
        }
        self.draft = None;
        true
    }

    /// Double-clicking a text edits it; double-clicking an arrow's middle handle makes it straight.
    pub fn double_click(&mut self, p: Point, m: &dyn Measure) {
        let Some(o) = self.find(self.selected).cloned() else { return };
        match o.kind() {
            Kind::Text if o.hit(p, 0.0, m) => {
                self.abort();
                self.edit(&o);
            }
            Kind::Arrow => {
                let spring = self.springs.get(&o.id).map(|s| s.pos);
                if o.grip_at(p, spring, GRIP_REACH * self.scale).is_some_and(|(g, _)| g == Grip::Middle) {
                    self.abort();
                    self.commit(Rc::new(o.straightened()));
                }
            }
            _ => {}
        }
    }

    // ---- Objects ----

    pub fn select(&mut self, id: Option<u32>) {
        self.selected = id;
        if let Some(o) = self.find(id) {
            self.kind = o.kind();
        }
    }

    fn commit(&mut self, o: Rc<Annotation>) {
        let (id, next) = (o.id, put(self.objects(), o));
        self.history.commit(next);
        self.select(Some(id));
    }

    fn after_step(&mut self) {
        self.springs.clear(); // they belong to the change that was replaced
        if self.find(self.selected).is_none() {
            self.selected = None;
        }
    }

    pub fn undo(&mut self) {
        self.history.undo();
        self.after_step();
    }
    pub fn redo(&mut self) {
        self.history.redo();
        self.after_step();
    }
    pub fn delete(&mut self) {
        let Some(id) = self.selected else { return };
        self.drop_object(id);
    }
    fn drop_object(&mut self, id: u32) {
        self.history.commit(self.objects().iter().filter(|o| o.id != id).cloned().collect());
        self.after_step();
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.finish_typing();
        self.tool = tool;
        if let Tool::Draw(kind) = tool {
            self.kind = kind;
            self.selected = None; // the new style must not change the object drawn before
        }
    }

    /// Applies to new objects, and to the selected one or the text being typed.
    pub fn set_style(&mut self, style: Style) {
        self.styles.0[self.kind as usize] = style;
        let width = width_of(self.kind, style.size) * self.scale;
        if let Some(t) = &mut self.typing {
            (t.color, t.size) = (style.color, width);
        } else if let Some(o) = self.find(self.selected) {
            let next = Annotation { color: style.color, width, ..(**o).clone() };
            self.commit(Rc::new(next));
        }
    }

    // ---- Text ----

    fn edit(&mut self, o: &Annotation) {
        if let Shape::Text { at, text } = &o.shape {
            self.selected = None;
            self.kind = Kind::Text;
            self.typing = Some(Typing { id: o.id, color: o.color, size: o.width, at: *at, edit: TextEdit::new(text) });
        }
    }

    /// Changes the text being typed. When its direction turns, it stays where it is and its start
    /// moves to the other side.
    pub fn edit_text(&mut self, m: &dyn Measure, change: impl FnOnce(&mut TextEdit)) {
        let Some(t) = &mut self.typing else { return };
        let old = t.edit.text();
        change(&mut t.edit);
        let side = |s: &str| direction_of(s, Dir::Ltr);
        if !old.trim().is_empty() && side(&old) != side(&t.edit.text()) {
            let was = text_area(t.at, &old, t.size, m);
            t.at.x = if t.at.x == was.x { was.right() } else { was.x };
        }
    }

    /// Ends typing. Empty text leaves no object behind. Returns false when nothing was typed on.
    pub fn finish_typing(&mut self) -> bool {
        let Some(t) = self.typing.take() else { return false };
        let text = tidy(&t.edit.text());
        if text.is_empty() {
            self.drop_object(t.id);
        } else {
            self.commit(Rc::new(Annotation { id: t.id, color: t.color, width: t.size, shape: Shape::Text { at: t.at, text } }));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::tests::Mono;

    fn editor() -> Editor {
        let mut e = Editor::new((2400, 1440), 1.0, Styles::default());
        drag(&mut e, (200.0, 150.0), (1900.0, 1100.0));
        e
    }
    fn p(a: (f64, f64)) -> Point {
        pt(a.0, a.1)
    }
    fn drag(e: &mut Editor, a: (f64, f64), b: (f64, f64)) -> Down {
        let d = e.down(p(a), false, false, &Mono);
        e.moved(p(a).mix(p(b), 0.5), false);
        e.moved(p(b), false);
        e.up();
        d
    }
    fn settle(e: &mut Editor) -> u32 {
        let mut frames = 1;
        while e.tick(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 100, "the spring never rests");
        }
        frames
    }
    fn arrow(e: &Editor) -> (Point, Point, crate::arrow::Bend) {
        match e.objects()[0].shape {
            Shape::Arrow { start, tip, bend } => (start, tip, bend),
            _ => panic!("not an arrow"),
        }
    }

    #[test]
    fn selects_moves_and_resizes_the_area() {
        let mut e = editor();
        assert_eq!(e.area(), Some(Rect::new(200, 150, 1701, 951)));
        assert_eq!(drag(&mut e, (700.0, 500.0), (750.0, 480.0)), Down::Taken);
        assert_eq!(e.area(), Some(Rect::new(250, 130, 1701, 951)));
        drag(&mut e, (1951.0, 1081.0), (2001.0, 1131.0));
        assert_eq!(e.area(), Some(Rect::new(250, 130, 1751, 1001)));
        assert_eq!(drag(&mut e, (10.0, 10.0), (90.0, 90.0)), Down::NewArea);
        assert_eq!(e.area(), Some(Rect::new(10, 10, 81, 81)));
        e.down(pt(500.0, 500.0), false, false, &Mono);
        e.up();
        assert_eq!(e.area(), Some(Rect::new(10, 10, 81, 81)), "a click alone changes nothing");
    }

    #[test]
    fn draws_and_reshapes_an_arrow() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Arrow));
        drag(&mut e, (600.0, 700.0), (1000.0, 700.0));
        assert_eq!(arrow(&e), (pt(600.0, 700.0), pt(1000.0, 700.0), DEFAULT_BEND));
        assert!(settle(&mut e) > 5, "the bend trails behind");
        assert_eq!(e.visible()[0].1, None, "and rests in the settled shape");
        // Off-centre by 3 pixels: the tip keeps that distance from the pointer.
        drag(&mut e, (1003.0, 700.0), (1203.0, 400.0));
        assert_eq!(arrow(&e), (pt(600.0, 700.0), pt(1200.0, 400.0), DEFAULT_BEND));
        settle(&mut e);
        let m = e.objects()[0].middle().unwrap();
        drag(&mut e, (m.x, m.y), (900.0, 800.0));
        assert!(e.objects()[0].middle().unwrap().distance(pt(900.0, 800.0)) < 1e-9);
        assert!(!e.tick(0.01), "the bend itself has no spring");
        e.double_click(pt(900.0, 800.0), &Mono);
        assert_eq!(arrow(&e).2, crate::arrow::STRAIGHT);
        (0..4).for_each(|_| e.undo());
        assert!(e.objects().is_empty() && !e.can_undo());
        (0..4).for_each(|_| e.redo());
        assert_eq!(arrow(&e).2, crate::arrow::STRAIGHT);
    }

    #[test]
    fn shift_works_while_the_pointer_rests() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Arrow));
        e.down(pt(600.0, 700.0), false, false, &Mono);
        e.moved(pt(1000.0, 730.0), false);
        assert!(e.set_snap(true));
        e.up();
        assert!((arrow(&e).1.y - 700.0).abs() < 1e-9);
    }

    #[test]
    fn exports_the_settled_shape_while_the_spring_runs() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Arrow));
        drag(&mut e, (600.0, 700.0), (1000.0, 700.0));
        assert!(e.tick(0.016));
        assert_ne!(e.visible()[0].1, e.objects()[0].middle());
        assert_eq!(e.objects()[0].middle(), Some(pt(800.0, 628.0)));
    }

    #[test]
    fn reduced_motion_has_no_spring() {
        let mut e = editor();
        e.reduce_motion = true;
        e.set_tool(Tool::Draw(Kind::Arrow));
        drag(&mut e, (600.0, 700.0), (1000.0, 700.0));
        assert!(!e.tick(0.016));
    }

    #[test]
    fn escape_drops_only_the_drag_and_clicks_draw_nothing() {
        let mut e = editor();
        for kind in [Kind::Arrow, Kind::Rect, Kind::Highlight, Kind::Pixelate, Kind::Cover] {
            e.set_tool(Tool::Draw(kind));
            e.down(pt(400.0, 300.0), false, false, &Mono);
            e.moved(pt(700.0, 500.0), false);
            assert!(e.abort() && !e.abort());
            e.down(pt(400.0, 300.0), false, false, &Mono);
            e.up();
            assert!(e.objects().is_empty(), "{kind:?}");
        }
        e.down(pt(10.0, 10.0), false, false, &Mono); // outside the area
        e.moved(pt(300.0, 300.0), false);
        e.up();
        assert!(e.objects().is_empty());
        assert_eq!(e.area(), Some(Rect::new(200, 150, 1701, 951)));
    }

    #[test]
    fn annotations_are_safe_from_a_new_area() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Rect));
        drag(&mut e, (300.0, 200.0), (700.0, 420.0));
        assert_eq!(e.objects()[0].shape, Shape::Rect(Rect::new(300, 200, 401, 221)));
        e.set_tool(Tool::Select);
        assert_eq!(drag(&mut e, (2000.0, 1200.0), (2200.0, 1300.0)), Down::Nothing);
        assert!(e.has_work());
        let mut other = Editor::new((100, 100), 1.0, Styles::default());
        assert_eq!(other.down(pt(5.0, 5.0), false, true, &Mono), Down::Nothing, "work on another monitor");
    }

    #[test]
    fn moves_restyles_and_deletes_the_selected_object() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Pixelate));
        drag(&mut e, (300.0, 200.0), (700.0, 420.0));
        e.set_tool(Tool::Select);
        drag(&mut e, (500.0, 300.0), (510.0, 320.0));
        assert_eq!(e.objects()[0].shape, Shape::Pixelate(Rect::new(310, 220, 401, 221)));
        e.set_style(Style { color: COLORS[3], size: StrokeSize::L });
        assert_eq!((e.objects()[0].color, e.objects()[0].width), (COLORS[3], 28.0));
        assert_eq!(e.styles().0[Kind::Pixelate as usize].size, StrokeSize::L);
        assert_eq!(e.styles().0[Kind::Arrow as usize].size, StrokeSize::M, "each tool has its own style");
        e.delete();
        assert!(e.objects().is_empty());
        e.undo();
        assert_eq!(e.objects().len(), 1);
    }

    #[test]
    fn types_edits_and_removes_text() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Text));
        e.down(pt(800.0, 600.0), false, false, &Mono);
        e.edit_text(&Mono, |t| t.insert("مرحبا"));
        assert!(e.has_work() && e.objects().is_empty());
        assert_eq!(e.typing().unwrap().area(&Mono).right(), 800.0, "Arabic grows to the left of the click");
        e.down(pt(1500.0, 900.0), false, false, &Mono); // a click outside ends typing, nothing more
        assert!(e.typing().is_none() && e.objects().len() == 1);

        // Turning the direction keeps the text in place.
        let before = Area::new(800.0 - 60.0, 582.0, 60.0, 36.0);
        e.down(pt(780.0, 600.0), false, false, &Mono);
        e.edit_text(&Mono, |t| {
            t.select_all();
            t.insert("hello")
        });
        assert_eq!(e.typing().unwrap().area(&Mono), before);
        e.finish_typing();

        e.set_tool(Tool::Select);
        e.down(pt(780.0, 600.0), false, false, &Mono);
        e.double_click(pt(780.0, 600.0), &Mono);
        e.edit_text(&Mono, |t| {
            t.select_all();
            t.delete()
        });
        e.finish_typing();
        assert!(e.objects().is_empty());
        e.undo();
        assert_eq!(e.objects().len(), 1);
        // A new, empty text leaves no undo step.
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Text));
        e.down(pt(800.0, 600.0), false, false, &Mono);
        e.finish_typing();
        assert!(!e.can_undo());
    }

    #[test]
    fn a_click_selects_the_window_in_front() {
        let mut e = Editor::new((2400, 1440), 1.0, Styles::default());
        let (front, back) = (Rect::new(100, 100, 300, 200), Rect::new(50, 50, 900, 700));
        e.set_windows(vec![front, back]);
        assert_eq!(e.window_at(pt(150.0, 150.0)), Some(front));
        e.down(pt(500.0, 500.0), false, false, &Mono);
        e.moved(pt(501.0, 501.0), false); // a hand is never perfectly still
        e.up();
        assert_eq!(e.area(), Some(back));
        assert_eq!(e.window_at(pt(150.0, 150.0)), None, "only while there is no area");
        let mut e = Editor::new((2400, 1440), 1.0, Styles::default());
        e.set_windows(vec![front]);
        drag(&mut e, (110.0, 110.0), (150.0, 160.0));
        assert_eq!(e.area(), Some(Rect::new(110, 110, 41, 51)), "a drag still draws its own area");
        assert!(!e.choose(front));
        let mut e = Editor::new((300, 300), 1.0, Styles::default());
        assert!(!e.choose(front) && e.choose(Rect::new(0, 0, 300, 300)));
    }

    #[test]
    fn arrow_keys_move_the_object_or_the_area() {
        let mut e = editor();
        e.nudge(-1, 10);
        assert_eq!(e.area(), Some(Rect::new(199, 160, 1701, 951)));
        e.nudge(-5000, 0);
        assert_eq!(e.area().unwrap().x, 0);
        e.set_tool(Tool::Draw(Kind::Cover));
        drag(&mut e, (300.0, 200.0), (400.0, 300.0));
        e.nudge(1, 0);
        assert_eq!(e.objects()[0].shape, Shape::Cover(Rect::new(301, 200, 101, 101)));
        e.undo();
        assert_eq!(e.objects()[0].shape, Shape::Cover(Rect::new(300, 200, 101, 101)));
    }

    #[test]
    fn steps_count_up() {
        let mut e = editor();
        e.set_tool(Tool::Draw(Kind::Step));
        let click = |e: &mut Editor, x: f64| {
            e.down(pt(x, 500.0), false, false, &Mono);
            e.up();
        };
        [300.0, 400.0, 500.0].into_iter().for_each(|x| click(&mut e, x));
        let numbers = |e: &Editor| e.objects().iter().map(|o| if let Shape::Step { n, .. } = o.shape { n } else { 0 }).collect::<Vec<_>>();
        assert_eq!(numbers(&e), [1, 2, 3]);
        e.change_step(3);
        assert_eq!(numbers(&e), [1, 2, 6]);
        e.change_step(-50);
        assert_eq!(numbers(&e), [1, 2, 1], "never below one");
        e.undo();
        e.undo();
        let mut later = editor();
        later.count_from(3);
        later.set_tool(Tool::Draw(Kind::Step));
        click(&mut later, 300.0);
        assert_eq!(numbers(&later), [4], "counts on in a guide");
        let mut again = Editor::new((2400, 1440), 1.0, Styles::default());
        again.restore(Rect::new(0, 0, 900, 900), e.objects().clone());
        again.set_tool(Tool::Draw(Kind::Step));
        click(&mut again, 600.0);
        assert_eq!(numbers(&again), [1, 2, 3, 4]);
        again.undo();
        again.undo();
        assert_eq!(numbers(&again), [1, 2, 3], "a reopened capture never undoes to nothing");
        e.undo();
        drag(&mut e, (600.0, 500.0), (650.0, 520.0));
        assert_eq!(numbers(&e), [1, 2, 3], "undo gives the number back");
        assert!(matches!(e.objects()[2].shape, Shape::Step { at, .. } if at == pt(650.0, 520.0)));
        e.down(pt(700.0, 500.0), false, false, &Mono);
        assert!(e.abort());
        assert_eq!(numbers(&e).len(), 3);
    }

    #[test]
    fn styles_of_an_older_version_are_kept() {
        let old = r#"[{"color":15021099,"size":"l"},{"color":1,"size":"s"}]"#;
        let s: Styles = serde_json::from_str(old).unwrap();
        assert_eq!(s.0[0].size, StrokeSize::L);
        assert_eq!(s.0[1], Styles::default().0[1], "an unknown colour gets the default");
        assert_eq!(s.0[Kind::Cover as usize].color, COLORS[4]);
        assert_eq!(serde_json::from_str::<Styles>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn shows_the_right_cursor() {
        let mut e = editor();
        for (at, want) in [
            ((5.0, 5.0), Cursor::Cross),
            ((700.0, 500.0), Cursor::Move),
            ((201.0, 151.0), Cursor::Resize(Handle::NW)),
            ((1000.0, 148.0), Cursor::Resize(Handle::N)),
        ] {
            assert_eq!(e.cursor(p(at), &Mono), want);
        }
        e.set_tool(Tool::Draw(Kind::Text));
        assert_eq!(e.cursor(pt(700.0, 500.0), &Mono), Cursor::Text);
        assert_eq!(e.cursor(pt(5.0, 5.0), &Mono), Cursor::Arrow);
    }
}
