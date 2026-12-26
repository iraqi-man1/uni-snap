//! Where everything goes: the toolbar and size label around a selection, and the settings window.
//! Sizes are written for 100% and multiplied by the scale. Arabic mirrors left and right.
use crate::config::{Lang, Theme};
use crate::editor::{StrokeSize, Tool, COLORS, SIZES};
use crate::objects::{Area, Kind};

pub const GAP: f64 = 10.0;
pub const MARGIN: f64 = 8.0;
const PAD: f64 = 5.0;
pub const BUTTON: f64 = 34.0;
const SWATCH: f64 = 30.0;
/// The button that saves a capture and goes on has room for words.
const NEXT: f64 = 118.0;
const SPACE: f64 = 4.0;
const DIVIDER: f64 = 13.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Tool(Tool),
    Color(usize),
    Size(StrokeSize),
    Undo,
    Redo,
    /// Add to the guide.
    Guide,
    /// Read the text in the image.
    Read,
    /// Scroll and capture the whole page.
    Long,
    Copy,
    Save,
    Pin,
    Cancel,
    Divider,
}

#[derive(Clone, Debug, Default)]
pub struct Toolbar {
    pub area: Area,
    pub items: Vec<(Item, Area)>,
}

/// The drawing tools as they stand in the toolbar, each with its key.
pub const TOOLS: [(Kind, char); 7] = [
    (Kind::Arrow, 'A'),
    (Kind::Text, 'T'),
    (Kind::Rect, 'R'),
    (Kind::Highlight, 'H'),
    (Kind::Step, 'N'),
    (Kind::Pixelate, 'P'),
    (Kind::Cover, 'C'),
];
pub const SELECT_KEY: char = 'V';

pub fn tool_for_key(key: char) -> Option<Tool> {
    let drawing = TOOLS.iter().find(|(_, k)| *k == key).map(|(t, _)| Tool::Draw(*t));
    drawing.or((key == SELECT_KEY).then_some(Tool::Select))
}

fn groups() -> [Vec<Item>; 5] {
    [
        std::iter::once(Tool::Select).chain(TOOLS.map(|(k, _)| Tool::Draw(k))).map(Item::Tool).collect(),
        (0..COLORS.len()).map(Item::Color).collect(),
        SIZES.map(Item::Size).to_vec(),
        vec![Item::Undo, Item::Redo],
        vec![Item::Guide, Item::Read, Item::Long, Item::Copy, Item::Save, Item::Pin, Item::Cancel],
    ]
}

fn mirror(a: &mut Area, width: f64) {
    a.x = width - a.right();
}

/// The toolbar for a selection. Groups move to another row when the screen is too narrow.
pub fn toolbar(sel: Area, screen: (f64, f64), scale: f64, rtl: bool) -> Toolbar {
    let most = screen.0 / scale - 2.0 * MARGIN;
    let (mut items, mut x, mut y, mut width) = (Vec::new(), PAD, PAD, 0.0f64);
    for group in groups() {
        let each = |i: &Item| match i {
            Item::Color(_) => SWATCH,
            Item::Guide => NEXT,
            _ => BUTTON,
        };
        let size: f64 = group.iter().map(|i| each(i) + SPACE).sum::<f64>() - SPACE;
        if x > PAD {
            if x + DIVIDER + size + PAD > most {
                (x, y) = (PAD, y + BUTTON + SPACE);
            } else {
                items.push((Item::Divider, Area::new(x, y, DIVIDER, BUTTON)));
                x += DIVIDER;
            }
        }
        for item in group {
            items.push((item, Area::new(x, y, each(&item), BUTTON)));
            x += each(&item) + SPACE;
        }
        x -= SPACE;
        width = width.max(x + PAD);
    }
    let size = (width * scale, (y + BUTTON + PAD) * scale);
    let at = place_toolbar(sel, size, screen, scale, rtl);
    for (_, a) in &mut items {
        if rtl {
            mirror(a, width);
        }
        *a = Area::new(at.x + a.x * scale, at.y + a.y * scale, a.w * scale, a.h * scale);
    }
    Toolbar { area: at, items }
}

impl Toolbar {
    pub fn at(&self, p: crate::Point) -> Option<Item> {
        self.items.iter().find(|(i, a)| *i != Item::Divider && a.contains(p)).map(|(i, _)| *i)
    }
    pub fn find(&self, item: Item) -> Option<Area> {
        self.items.iter().find(|(i, _)| *i == item).map(|(_, a)| *a)
    }
}

fn inside(v: f64, size: f64, max: f64, scale: f64) -> f64 {
    v.min(max - size - MARGIN * scale).max(MARGIN * scale)
}

/// Below the selection, else above it, else inside at the bottom. Aligned to the end side.
fn place_toolbar(sel: Area, size: (f64, f64), screen: (f64, f64), scale: f64, rtl: bool) -> Area {
    let (w, h) = size;
    let (gap, margin) = (GAP * scale, MARGIN * scale);
    let x = inside(if rtl { sel.x } else { sel.right() - w }, w, screen.0, scale);
    let (below, above) = (sel.bottom() + gap, sel.y - gap - h);
    let y = if below + h + margin <= screen.1 {
        below
    } else if above >= margin {
        above
    } else {
        sel.bottom() - h - gap
    };
    Area::new(x, inside(y, h, screen.1, scale), w, h)
}

/// The size label: above the selection at its start side, or just inside it, out of the toolbar's way.
pub fn place_label(sel: Area, size: (f64, f64), screen: (f64, f64), scale: f64, rtl: bool, bar: Option<Area>) -> Area {
    let (w, h) = size;
    let (gap, margin) = (GAP * scale / 2.0, MARGIN * scale);
    let x = inside(if rtl { sel.right() - w } else { sel.x }, w, screen.0, scale);
    let free = |y: f64| {
        let a = Area::new(x, y, w, h);
        y >= margin && a.bottom() + margin <= screen.1 && !bar.is_some_and(|b| b.overlaps(&a))
    };
    let mut options = vec![sel.y - gap - h, sel.y + gap, sel.bottom() + gap];
    options.extend(bar.iter().flat_map(|b| [b.y - gap - h, b.bottom() + gap]));
    let y = options.iter().copied().find(|y| free(*y)).unwrap_or(inside(options[0], h, screen.1, scale));
    Area::new(x, y, w, h)
}

/// A question over the capture: the panel, its text, and the buttons for yes and no.
pub fn question(screen: (f64, f64), scale: f64, rtl: bool) -> [Area; 4] {
    let (w, h) = (400.0, 156.0);
    let (x, y) = ((screen.0 / scale - w) / 2.0, (screen.1 / scale - h) / 2.0);
    let mut all = [Area::new(0.0, 0.0, w, h), Area::new(24.0, 18.0, w - 48.0, 60.0), Area::new(24.0, 98.0, 168.0, 38.0), Area::new(208.0, 98.0, 168.0, 38.0)];
    for a in &mut all {
        if rtl {
            mirror(a, w);
        }
        *a = Area::new((x + a.x) * scale, (y + a.y) * scale, a.w * scale, a.h * scale);
    }
    all
}

/// The row of captures saved so far: newest last, with a button that opens the guide.
pub struct Strip {
    pub area: Area,
    pub shots: Vec<Area>,
    pub text: Area,
    pub button: Area,
}

/// At the top of the screen, else at the bottom, else nowhere: it never covers what is in use.
pub fn strip(screen: (f64, f64), scale: f64, rtl: bool, count: usize, in_use: &[Area]) -> Option<Strip> {
    let shown = count.min(5);
    let (shot, h) = (78.0, 64.0);
    let w = 12.0 + shown as f64 * shot + 150.0 + 130.0 + 10.0;
    let x = (screen.0 / scale - w) / 2.0;
    let y = [12.0, screen.1 / scale - h - 12.0].into_iter().find(|y| {
        let a = Area::new(x * scale, y * scale, w * scale, h * scale).grown(4.0 * scale);
        !in_use.iter().any(|u| u.overlaps(&a))
    })?;
    let place = |mut a: Area| {
        if rtl {
            mirror(&mut a, w);
        }
        Area::new((x + a.x) * scale, (y + a.y) * scale, a.w * scale, a.h * scale)
    };
    let after = 12.0 + shown as f64 * shot;
    Some(Strip {
        area: place(Area::new(0.0, 0.0, w, h)),
        shots: (0..shown).map(|i| place(Area::new(12.0 + i as f64 * shot, 10.0, 72.0, 44.0))).collect(),
        text: place(Area::new(after + 4.0, 10.0, 142.0, 44.0)),
        button: place(Area::new(after + 150.0, 13.0, 126.0, 38.0)),
    })
}

/// The magnifier: beside the pointer, on the side with room.
pub fn place_lens(p: crate::Point, size: (f64, f64), screen: (f64, f64), scale: f64) -> Area {
    let away = 22.0 * scale;
    let side = |v: f64, size: f64, max: f64| if v + away + size <= max { v + away } else { (v - away - size).max(0.0) };
    Area::new(side(p.x, size.0, screen.0), side(p.y, size.1, screen.1), size.0, size.1)
}

/// The parts of the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Card,
    HotkeyTitle,
    HotkeyBadge,
    HotkeyBody,
    HotkeyKeys,
    HotkeyButton,
    HotkeyMessage,
    GeneralTitle,
    LangLabel,
    Lang(Lang),
    ThemeLabel,
    Theme(Theme),
    AutostartLabel,
    Autostart,
    ConfirmLabel,
    Confirm,
    FolderLabel,
    Folder,
    FolderButton,
    UpdatesTitle,
    UpdateButton,
    Version,
    UpdateStatus,
    AutoUpdateLabel,
    AutoUpdate,
    Privacy,
}

impl Part {
    pub fn is_control(self) -> bool {
        use Part::*;
        matches!(self, HotkeyButton | Lang(_) | Theme(_) | Autostart | Confirm | FolderButton | UpdateButton | AutoUpdate)
    }
}

pub const SETTINGS_WIDTH: f64 = 560.0;

/// All parts in their Tab order, and the height of the window's inside.
pub fn settings(scale: f64, rtl: bool, message: bool) -> (Vec<(Part, Area)>, f64) {
    use Part::*;
    let mut parts = Vec::new();
    let mut add = |p, x, y, w, h| parts.push((p, Area::new(x, y, w, h)));
    let mut top = 20.0;

    let height = if message { 190.0 } else { 146.0 };
    add(Card, 20.0, top, 520.0, height);
    add(HotkeyTitle, 40.0, top + 14.0, 340.0, 24.0);
    add(HotkeyBadge, 430.0, top + 14.0, 90.0, 24.0);
    add(HotkeyBody, 40.0, top + 42.0, 480.0, 42.0);
    add(HotkeyKeys, 40.0, top + 94.0, 350.0, 36.0);
    add(HotkeyButton, 410.0, top + 94.0, 110.0, 36.0);
    if message {
        add(HotkeyMessage, 40.0, top + 142.0, 480.0, 34.0);
    }
    top += height + 14.0;

    add(Card, 20.0, top, 520.0, 274.0);
    add(GeneralTitle, 40.0, top + 14.0, 480.0, 24.0);
    let mut y = top + 48.0;
    add(LangLabel, 40.0, y, 170.0, 36.0);
    add(Lang(crate::Lang::Ar), 220.0, y, 150.0, 36.0);
    add(Lang(crate::Lang::En), 370.0, y, 150.0, 36.0);
    y += 44.0;
    add(ThemeLabel, 40.0, y, 170.0, 36.0);
    for (i, t) in [crate::Theme::Light, crate::Theme::Dark, crate::Theme::System].into_iter().enumerate() {
        add(Theme(t), 220.0 + 100.0 * i as f64, y, 100.0, 36.0);
    }
    y += 44.0;
    add(AutostartLabel, 40.0, y, 420.0, 36.0);
    add(Autostart, 484.0, y + 8.0, 36.0, 20.0);
    y += 44.0;
    add(ConfirmLabel, 40.0, y, 420.0, 36.0);
    add(Confirm, 484.0, y + 8.0, 36.0, 20.0);
    y += 44.0;
    add(FolderLabel, 40.0, y, 130.0, 36.0);
    add(Folder, 175.0, y, 225.0, 36.0);
    add(FolderButton, 410.0, y, 110.0, 36.0);
    top += 274.0 + 14.0;

    add(Card, 20.0, top, 520.0, 142.0);
    add(UpdatesTitle, 40.0, top + 14.0, 280.0, 24.0);
    add(UpdateButton, 340.0, top + 12.0, 180.0, 36.0);
    add(Version, 40.0, top + 46.0, 280.0, 22.0);
    add(UpdateStatus, 40.0, top + 68.0, 480.0, 22.0);
    add(AutoUpdateLabel, 40.0, top + 96.0, 420.0, 36.0);
    add(AutoUpdate, 484.0, top + 104.0, 36.0, 20.0);
    top += 142.0 + 12.0;
    add(Privacy, 24.0, top, 512.0, 42.0);
    top += 42.0 + 14.0;

    for (_, a) in &mut parts {
        if rtl {
            mirror(a, SETTINGS_WIDTH);
        }
        *a = Area::new(a.x * scale, a.y * scale, a.w * scale, a.h * scale);
    }
    (parts, top * scale)
}

/// The parts of the guide window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuidePart {
    GuideTitle,
    List,
    /// A capture in the list, by position.
    Shot(usize),
    Up,
    Down,
    Edit,
    Delete,
    /// Automatic numbers, or the user's own.
    Auto,
    Preview,
    NumberLabel,
    Number,
    TitleLabel,
    Title,
    NoteLabel,
    Note,
    UrlLabel,
    Url,
    Clear,
    Pdf,
    Html,
    Png,
}

impl GuidePart {
    pub fn is_button(self) -> bool {
        use GuidePart::*;
        matches!(self, Up | Down | Edit | Delete | Auto | Clear | Pdf | Html | Png)
    }
}

pub const GUIDE_SIZE: (f64, f64) = (1000.0, 720.0);
pub const GUIDE_LEAST: (f64, f64) = (940.0, 600.0);
pub const SHOT_STEP: f64 = 168.0;

/// How far the list can scroll, in pixels.
pub fn guide_scroll(size: (f64, f64), scale: f64, count: usize) -> f64 {
    (count as f64 * SHOT_STEP * scale - (size.1 - 144.0 * scale)).max(0.0)
}

/// `size` is the window's inside in pixels.
pub fn guide(size: (f64, f64), scale: f64, rtl: bool, count: usize, scroll: f64) -> Vec<(GuidePart, Area)> {
    use GuidePart::*;
    let (w, h) = (size.0 / scale, size.1 / scale);
    let mut parts = Vec::new();
    let mut add = |p, x, y, w, h| parts.push((p, Area::new(x, y, w, h)));
    add(GuideTitle, 20.0, 18.0, w - 40.0, 38.0);
    let foot = h - 56.0;
    add(List, 20.0, 72.0, 230.0, foot - 88.0);
    for i in 0..count {
        add(Shot(i), 20.0, 72.0 + i as f64 * SHOT_STEP - scroll / scale, 230.0, SHOT_STEP - 12.0);
    }
    let (x, right) = (270.0, w - 20.0);
    for (i, p) in [Up, Down, Edit, Delete].into_iter().enumerate() {
        add(p, x + 112.0 * i as f64, 72.0, 104.0, 34.0);
    }
    add(Auto, right - 190.0, 72.0, 190.0, 34.0);
    let fields = foot - 16.0 - 220.0;
    add(Preview, x, 118.0, right - x, fields - 130.0);
    add(NumberLabel, x, fields, 90.0, 20.0);
    add(Number, x, fields + 20.0, 90.0, 36.0);
    add(TitleLabel, x + 102.0, fields, right - x - 102.0, 20.0);
    add(Title, x + 102.0, fields + 20.0, right - x - 102.0, 36.0);
    add(NoteLabel, x, fields + 62.0, right - x, 20.0);
    add(Note, x, fields + 82.0, right - x, 74.0);
    add(UrlLabel, x, fields + 162.0, right - x, 20.0);
    add(Url, x, fields + 182.0, right - x, 36.0);
    add(Clear, 20.0, foot, 150.0, 38.0);
    for (i, p) in [Pdf, Html, Png].into_iter().enumerate() {
        add(p, right - 456.0 + 156.0 * i as f64, foot, 144.0, 38.0);
    }
    for (_, a) in &mut parts {
        if rtl {
            mirror(a, w);
        }
        *a = Area::new(a.x * scale, a.y * scale, a.w * scale, a.h * scale);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_and_label_stay_on_screen_and_apart() {
        let label = |s: f64| (90.0 * s, 24.0 * s);
        for (screen, scale) in [((1920.0, 1080.0), 1.0), ((1920.0, 1080.0), 1.5), ((1920.0, 1080.0), 2.0), ((1280.0, 800.0), 2.0), ((3840.0, 2160.0), 1.25)] {
            let ok = |a: &Area| {
                let m = MARGIN * scale - 1e-6;
                a.x >= m && a.y >= m && a.right() <= screen.0 - m && a.bottom() <= screen.1 - m
            };
            for rtl in [true, false] {
                for x in (0..screen.0 as i32).step_by(191) {
                    for y in (0..screen.1 as i32).step_by(97) {
                        for (w, h) in [(4.0, 4.0), (60.0, 400.0), (400.0, 60.0), screen] {
                            let sel = Area::new(x as f64, y as f64, f64::min(w, screen.0 - x as f64), f64::min(h, screen.1 - y as f64));
                            let bar = toolbar(sel, screen, scale, rtl);
                            let l = place_label(sel, label(scale), screen, scale, rtl, Some(bar.area));
                            assert!(ok(&bar.area) && ok(&l) && !bar.area.overlaps(&l), "{screen:?} {scale} {rtl} {sel:?} {:?} {l:?}", bar.area);
                            for (i, a) in &bar.items {
                                assert!(bar.area.contains(a.center()) && a.right() <= bar.area.right(), "{i:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn toolbar_is_mirrored_in_arabic() {
        let sel = Area::new(300.0, 100.0, 1200.0, 500.0);
        let [en, ar] = [false, true].map(|rtl| toolbar(sel, (1920.0, 1080.0), 1.0, rtl));
        let x = |b: &Toolbar, i| b.find(i).unwrap().x;
        assert!(x(&en, Item::Tool(Tool::Select)) < x(&en, Item::Cancel));
        assert!(x(&ar, Item::Tool(Tool::Select)) > x(&ar, Item::Cancel));
        assert_eq!((en.area.right(), ar.area.x), (sel.right(), sel.x));
        assert_eq!(en.items.iter().filter(|(i, _)| *i == Item::Divider).count(), 4);
        let copy = en.find(Item::Copy).unwrap().center();
        assert_eq!(en.at(copy), Some(Item::Copy));
    }

    #[test]
    fn every_tool_has_its_own_key() {
        let mut keys: Vec<char> = TOOLS.iter().map(|(_, k)| *k).chain([SELECT_KEY]).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), crate::objects::KINDS.len() + 1);
        assert_eq!(tool_for_key('A'), Some(Tool::Draw(Kind::Arrow)));
        assert_eq!((tool_for_key('V'), tool_for_key('Z')), (Some(Tool::Select), None));
    }

    #[test]
    fn the_lens_stays_on_screen_and_off_the_pointer() {
        for x in (0..1920).step_by(37) {
            for y in (0..1080).step_by(31) {
                let p = crate::pt(x as f64, y as f64);
                let a = place_lens(p, (180.0, 230.0), (1920.0, 1080.0), 1.5);
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= 1920.0 && a.bottom() <= 1080.0 && !a.contains(p), "{p:?} {a:?}");
            }
        }
    }

    #[test]
    fn a_question_lies_inside_the_screen_with_its_parts_apart() {
        for rtl in [false, true] {
            let [panel, text, yes, no] = question((1280.0, 800.0), 2.0, rtl);
            assert!(panel.x > 0.0 && panel.right() < 1280.0 && panel.y > 0.0 && panel.bottom() < 800.0);
            assert!(!text.overlaps(&yes) && !text.overlaps(&no) && !yes.overlaps(&no));
            assert_eq!(yes.x < no.x, !rtl);
        }
    }

    #[test]
    fn the_strip_makes_way() {
        let screen = (1920.0, 1080.0);
        let s = strip(screen, 1.5, true, 9, &[]).unwrap();
        assert_eq!(s.shots.len(), 5);
        assert!(s.area.x >= 0.0 && s.area.right() <= 1920.0 && s.area.y < 100.0);
        for a in s.shots.iter().chain([&s.text, &s.button]) {
            assert!(a.x >= s.area.x && a.right() <= s.area.right() && a.bottom() <= s.area.bottom());
        }
        let top = Area::new(0.0, 0.0, 1920.0, 300.0);
        assert!(strip(screen, 1.5, true, 2, &[top]).unwrap().area.y > 900.0);
        assert!(strip(screen, 1.5, true, 2, &[Area::new(0.0, 0.0, 1920.0, 1080.0)]).is_none());
    }

    #[test]
    fn guide_parts_never_overlap() {
        for (size, scale, rtl) in [(GUIDE_SIZE, 1.0, false), (GUIDE_LEAST, 1.0, true), ((1880.0, 1200.0), 2.0, true)] {
            let parts = guide(size, scale, rtl, 2, 0.0);
            let real: Vec<_> = parts.iter().filter(|(p, _)| *p != GuidePart::List).collect();
            for (i, (p, a)) in real.iter().enumerate() {
                assert!(a.w > 0.0 && a.h > 0.0 && a.x >= 0.0 && a.right() <= size.0 && a.bottom() <= size.1, "{p:?} {a:?}");
                for (q, b) in &real[i + 1..] {
                    assert!(!a.grown(-0.5).overlaps(&b.grown(-0.5)), "{p:?} {q:?}");
                }
            }
        }
        assert_eq!(guide_scroll(GUIDE_SIZE, 1.0, 2), 0.0);
        let end = guide_scroll(GUIDE_SIZE, 1.0, 10);
        let last = guide(GUIDE_SIZE, 1.0, false, 10, end);
        let find = |p| last.iter().find(|(q, _)| *q == p).unwrap().1;
        assert!(find(GuidePart::Shot(9)).bottom() <= find(GuidePart::List).bottom());
    }

    #[test]
    fn settings_parts_never_overlap() {
        for (rtl, message) in [(false, false), (true, true)] {
            let (parts, height) = settings(1.5, rtl, message);
            let real: Vec<_> = parts.iter().filter(|(p, _)| *p != Part::Card).collect();
            for (i, (p, a)) in real.iter().enumerate() {
                assert!(a.x >= 0.0 && a.right() <= SETTINGS_WIDTH * 1.5 && a.bottom() <= height, "{p:?}");
                for (q, b) in &real[i + 1..] {
                    assert!(!a.grown(-0.5).overlaps(&b.grown(-0.5)), "{p:?} {q:?}");
                }
            }
            assert_eq!(parts.iter().any(|(p, _)| *p == Part::HotkeyMessage), message);
        }
    }
}
