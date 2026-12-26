//! A capture: one window per monitor shows its frozen image, and is edited in place. The windows
//! exist only while the capture lasts, so nothing is left running in the tray.
use crate::draw::{self, Cache};
use crate::gfx::{self, Align, Canvas, Face, Gfx, Icon};
use crate::theme::{Palette, ON_SCREEN};
use crate::{capture, win};
use snap_core::config::LastArea;
use snap_core::editor::{Cursor, Down, Editor, Style, Styles, Tool, COLORS};
use snap_core::guide::Source;
use snap_core::layout::{self, Item, Strip, Toolbar};
use snap_core::objects::{Area, Grip, List, Shape};
use snap_core::selection::{Handle, HANDLES};
use snap_core::strings::Strings;
use snap_core::text::TextEdit;
use snap_core::{pt, Frame, Point, Rect};
use std::rc::Rc;
use std::time::Instant;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("UniSnapOverlay");
const CARET_TIMER: usize = 1;
const TIP_TIMER: usize = 2;
const TIP_DELAY: u32 = 420;

/// What the capture asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Cancel,
    Copy,
    Save,
    /// Straight into the chosen folder.
    QuickSave,
    /// Keep the image on screen, on top of all windows.
    Pin,
    Guide,
    Read,
    Long,
    OpenGuide,
}

/// What waits for the user's yes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Close,
    Delete,
    /// Closes the capture and shows the guide.
    OpenGuide,
}

/// The captures of the guide so far, for the row on screen.
#[derive(Clone, Default)]
pub struct Saved {
    pub count: usize,
    pub thumbs: Vec<Rc<Frame>>,
}

/// A question on screen. The safe answer, going back, has the keyboard at first.
struct Question {
    about: Pending,
    yes: bool,
    hover: Option<bool>,
}

/// Everything about the look that is the same on all monitors.
#[derive(Clone, Copy)]
pub struct Look {
    pub colors: Palette,
    pub strings: &'static Strings,
    pub rtl: bool,
}

pub struct Overlay {
    pub hwnd: HWND,
    pub frame: Rc<Frame>,
    monitor: Rect,
    pub editor: Editor,
    scale: f64,
    g: Rc<Gfx>,
    target: Option<(ID2D1HwndRenderTarget, ID2D1Bitmap)>,
    cache: Cache,
    bar: Option<Toolbar>,
    pressed: Option<Item>,
    hover: Option<Item>,
    /// The toolbar button reached with the Tab key.
    focus: Option<Item>,
    tip: Option<Item>,
    pointer: Point,
    selecting_text: bool,
    caret_on: bool,
    /// The first half of a letter outside the basic range, such as an emoji.
    half: Option<u16>,
    last_frame: Instant,
    pub error: Option<&'static str>,
    question: Option<Question>,
    saved: Saved,
    strip: Option<Strip>,
}

pub struct Session {
    pub overlays: Vec<Overlay>,
    pub look: Look,
    /// The save dialog is open.
    pub busy: bool,
    before: HWND,
    last: Option<LastArea>,
    /// The capture of the guide that is open for editing.
    pub editing: Option<u32>,
    /// Ask before closing or deleting.
    pub confirm: bool,
}

impl Session {
    /// `again` selects the last area at once.
    #[allow(clippy::too_many_arguments)]
    pub fn start(g: &Rc<Gfx>, look: Look, styles: Styles, last: Option<LastArea>, again: bool, steps_before: u32) -> std::result::Result<Self, String> {
        let screens = capture::screens()?;
        let windows = capture::windows();
        let frames = screens.monitors.iter().map(|m| capture::grab(*m)).collect::<std::result::Result<Vec<_>, _>>()?;
        let before = unsafe { GetForegroundWindow() };
        let mut session = Self { overlays: vec![], look, busy: false, before, last, editing: None, confirm: true };
        for (m, frame) in screens.monitors.iter().zip(frames) {
            session.overlays.push(Overlay::open(g, *m, frame, styles).map_err(|e| e.to_string())?);
        }
        for o in &mut session.overlays {
            o.editor.count_from(steps_before);
            o.editor.set_windows(windows.iter().filter_map(|w| w.within(o.monitor)).collect());
        }
        let chosen = if again { session.repeat() } else { None };
        for (i, o) in session.overlays.iter_mut().enumerate() {
            o.show(&look, i == chosen.unwrap_or(screens.active)).map_err(|e| e.to_string())?;
        }
        Ok(session)
    }

    /// Opens a capture of the guide again, on a monitor of the same size. None if there is none.
    pub fn reopen(g: &Rc<Gfx>, look: Look, styles: Styles, id: u32, source: &Source, steps_before: u32) -> std::result::Result<Option<Self>, String> {
        let frame = Frame::from_png(&source.frame)?;
        let screens = capture::screens()?;
        let Some(m) = screens.monitors.iter().find(|m| (m.w, m.h) == (frame.width, frame.height)) else { return Ok(None) };
        let mut o = Overlay::open(g, *m, frame, styles).map_err(|e| e.to_string())?;
        o.editor.count_from(steps_before);
        o.editor.restore(source.area, source.objects.clone());
        let before = unsafe { GetForegroundWindow() };
        o.show(&look, true).map_err(|e| e.to_string())?;
        Ok(Some(Self { overlays: vec![o], look, busy: false, before, last: None, editing: Some(id), confirm: true }))
    }

    /// The scale of the monitor with the area.
    pub fn scale(&self) -> f64 {
        self.overlays.iter().find(|o| o.editor.area().is_some()).map_or(1.0, |o| o.scale)
    }

    /// Selects the last area, if its monitor is still there. Returns that monitor.
    fn repeat(&mut self) -> Option<usize> {
        let last = self.last?;
        if self.overlays.iter().any(|o| o.editor.area().is_some()) {
            return None;
        }
        let i = self.overlays.iter().position(|o| o.monitor == last.monitor)?;
        self.overlays[i].editor.choose(last.area).then_some(i)
    }

    pub fn selected(&self) -> Option<LastArea> {
        self.overlays.iter().find_map(|o| Some(LastArea { monitor: o.monitor, area: o.editor.area()? }))
    }

    /// Shows what the guide holds so far. Call right after the start.
    pub fn show_saved(&mut self, saved: Saved) {
        let front = unsafe { GetForegroundWindow() };
        let i = self.index(front).unwrap_or(0);
        self.overlays[i].saved = saved;
        win::redraw(self.overlays[i].hwnd);
    }

    /// Does something that loses work, or asks first.
    pub fn request(&mut self, i: usize, about: Pending) -> Option<Action> {
        let needed = match about {
            Pending::Delete => self.overlays[i].editor.has_selected(),
            _ => self.overlays.iter().any(|o| o.editor.area().is_some()),
        };
        if !needed || !self.confirm {
            return self.perform(i, about);
        }
        // Where the work is, so the question is seen.
        let i = if about == Pending::Delete { i } else { self.overlays.iter().position(|o| o.editor.area().is_some()).unwrap_or(i) };
        let o = &mut self.overlays[i];
        o.question = Some(Question { about, yes: false, hover: None });
        o.tip = None;
        unsafe {
            let _ = SetForegroundWindow(o.hwnd);
            let _ = SetFocus(Some(o.hwnd));
        }
        o.refresh();
        None
    }

    fn perform(&mut self, i: usize, about: Pending) -> Option<Action> {
        match about {
            Pending::Close => Some(Action::Cancel),
            Pending::OpenGuide => Some(Action::OpenGuide),
            Pending::Delete => {
                self.overlays[i].editor.delete();
                self.overlays[i].refresh();
                None
            }
        }
    }

    /// While a question is on screen it takes all input. None: the message is not for it.
    fn answer(&mut self, i: usize, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<Option<Action>> {
        let asked = self.overlays.iter().position(|o| o.question.is_some())?;
        let input = (WM_KEYFIRST..=WM_KEYLAST).contains(&msg) || (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg);
        if !input {
            return None;
        }
        let o = &mut self.overlays[asked];
        let (screen, rtl) = (o.screen(), self.look.rtl);
        let [_, _, yes, no] = layout::question(screen, o.scale, rtl);
        let q = o.question.as_mut()?;
        let p = win::point(lp);
        let under = if i != asked { None } else if yes.contains(p) { Some(true) } else if no.contains(p) { Some(false) } else { None };
        let mut answer = None;
        match msg {
            WM_MOUSEMOVE if q.hover != under => {
                q.hover = under;
                win::redraw(o.hwnd);
            }
            WM_LBUTTONUP => answer = under,
            // A key that is held down, or the second press of a hasty double Esc, never says yes.
            WM_KEYDOWN if lp.0 >> 30 & 1 == 0 => match VIRTUAL_KEY(wp.0 as u16) {
                VK_ESCAPE => answer = Some(false),
                VK_RETURN | VK_SPACE => answer = Some(q.yes),
                VK_TAB | VK_LEFT | VK_RIGHT => {
                    q.yes = !q.yes;
                    win::redraw(o.hwnd);
                }
                _ => {}
            },
            _ => {}
        }
        let Some(yes) = answer else { return Some(None) };
        let about = q.about;
        o.question = None;
        o.refresh();
        Some(if yes { self.perform(asked, about) } else { None })
    }

    pub fn index(&self, hwnd: HWND) -> Option<usize> {
        self.overlays.iter().position(|o| o.hwnd == hwnd)
    }

    /// The styles last used on any monitor.
    fn share_styles(&mut self, from: usize) {
        let styles = self.overlays[from].editor.styles();
        for (i, o) in self.overlays.iter_mut().enumerate() {
            if i != from {
                o.editor.set_styles(styles);
            }
        }
    }

    /// Handles a message for one of the windows. None leaves it to Windows.
    pub fn message(&mut self, i: usize, msg: u32, wp: WPARAM, lp: LPARAM) -> (Option<LRESULT>, Option<Action>) {
        let look = self.look;
        let done = (Some(LRESULT(0)), None);
        if self.busy && (WM_KEYFIRST..=WM_KEYLAST).contains(&msg) {
            return done;
        }
        if let Some(action) = self.answer(i, msg, wp, lp) {
            return (Some(LRESULT(0)), action);
        }
        let shift = win::pressed(VK_SHIFT);
        let ctrl = win::pressed(VK_CONTROL) && !win::pressed(VK_MENU);
        let p = win::point(lp);
        match msg {
            WM_ERASEBKGND => return (Some(LRESULT(1)), None),
            // The window already has its monitor's exact place and scale.
            WM_DPICHANGED => return done,
            WM_PAINT => {
                let _ = unsafe { ValidateRect(Some(self.overlays[i].hwnd), None) };
                self.overlays[i].paint(&look);
                return done;
            }
            WM_SETCURSOR => {
                self.overlays[i].show_cursor();
                return (Some(LRESULT(1)), None);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let blocked = self.overlays.iter().enumerate().any(|(j, o)| j != i && o.editor.has_work());
                let o = &mut self.overlays[i];
                if o.strip.as_ref().is_some_and(|s| s.area.contains(p)) {
                    let open = o.strip.as_ref().is_some_and(|s| s.button.contains(p) || s.shots.iter().any(|a| a.contains(p)));
                    return (Some(LRESULT(0)), if open { self.request(i, Pending::OpenGuide) } else { None });
                }
                unsafe { SetCapture(o.hwnd) };
                if o.press(p, shift, msg == WM_LBUTTONDBLCLK, blocked) == Down::NewArea {
                    for (j, other) in self.overlays.iter_mut().enumerate() {
                        if j != i && other.editor.area().is_some() {
                            other.editor = Editor::new((other.frame.width, other.frame.height), other.scale, other.editor.styles());
                            other.refresh();
                        }
                    }
                }
            }
            WM_MOUSEMOVE => self.overlays[i].motion(p, shift),
            WM_LBUTTONUP => {
                let clicked = self.overlays[i].release(p);
                let _ = unsafe { ReleaseCapture() };
                if let Some(item) = clicked {
                    return (Some(LRESULT(0)), self.click(i, item));
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let (key, held) = (VIRTUAL_KEY(wp.0 as u16), lp.0 >> 30 & 1 == 1);
                if msg == WM_SYSKEYDOWN && key == VK_F4 {
                    return (Some(LRESULT(0)), self.request(i, Pending::Close));
                }
                if self.overlays[i].editor.typing().is_some() {
                    self.overlays[i].type_key(key, ctrl, shift);
                } else {
                    return (Some(LRESULT(0)), self.key(i, key, ctrl, shift, held));
                }
            }
            WM_KEYUP if wp.0 as u16 == VK_SHIFT.0 => {
                let o = &mut self.overlays[i];
                if o.editor.set_snap(false) {
                    o.refresh();
                }
            }
            WM_CHAR => self.overlays[i].type_unit(wp.0 as u16),
            WM_TIMER => self.overlays[i].timer(wp.0),
            WM_IME_STARTCOMPOSITION => {
                self.overlays[i].place_ime();
                return (None, None);
            }
            WM_CLOSE => return (Some(LRESULT(0)), self.request(i, Pending::Close)),
            WM_DISPLAYCHANGE => return (Some(LRESULT(0)), Some(Action::Cancel)),
            _ => return (None, None),
        }
        done
    }

    fn key(&mut self, i: usize, key: VIRTUAL_KEY, ctrl: bool, shift: bool, held: bool) -> Option<Action> {
        // Enter without an area takes the last one.
        if key == VK_RETURN && !held && !ctrl && self.repeat().is_some() {
            self.overlays.iter_mut().for_each(Overlay::refresh);
            return None;
        }
        let o = &mut self.overlays[i];
        let free = o.editor.area().is_some() && !o.editor.dragging();
        match key {
            VK_SHIFT => {
                if o.editor.set_snap(true) {
                    o.refresh();
                }
            }
            // Esc first drops a drag in progress. It ends the capture only when nothing is dragged.
            VK_ESCAPE if !held => {
                if !o.editor.abort() {
                    return self.request(i, Pending::Close);
                }
                o.refresh();
            }
            VK_RETURN if !held && !ctrl && free => return Some(Action::Copy),
            VK_S if ctrl && !held && free => return Some(if shift { Action::QuickSave } else { Action::Save }),
            VK_P if ctrl && !held && free => return Some(Action::Pin),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if free => {
                let far = if shift { 10 } else { 1 };
                match key {
                    VK_LEFT => o.editor.nudge(-far, 0),
                    VK_RIGHT => o.editor.nudge(far, 0),
                    VK_UP => o.editor.nudge(0, -far),
                    _ => o.editor.nudge(0, far),
                }
                o.refresh();
            }
            // Holding the key repeats these two.
            VK_Z if ctrl && free => return self.click(i, Item::Undo),
            VK_Y if ctrl && free => return self.click(i, Item::Redo),
            VK_DELETE if free && !held => return self.request(i, Pending::Delete),
            VK_ADD | VK_OEM_PLUS | VK_SUBTRACT | VK_OEM_MINUS if free => {
                let up = key == VK_ADD || key == VK_OEM_PLUS;
                if o.editor.change_step(if up { 1 } else { -1 }) {
                    o.refresh();
                }
            }
            VK_TAB if free => o.next_focus(shift),
            VK_SPACE if free && !held => {
                if let Some(item) = o.focus {
                    return self.click(i, item);
                }
            }
            VK_G if free && !ctrl && !shift && !held => return self.click(i, Item::Guide),
            VK_O if free && !ctrl && !shift && !held => return self.click(i, Item::Read),
            VK_L if free && !ctrl && !shift && !held => return self.click(i, Item::Long),
            _ if free && !ctrl && !shift && !held && !win::pressed(VK_MENU) => {
                if let Some(tool) = u8::try_from(key.0).ok().and_then(|k| layout::tool_for_key(k as char)) {
                    return self.click(i, Item::Tool(tool));
                }
            }
            _ => {}
        }
        None
    }

    fn click(&mut self, i: usize, item: Item) -> Option<Action> {
        let o = &mut self.overlays[i];
        let style = o.editor.style();
        match item {
            Item::Tool(t) => o.editor.set_tool(t),
            Item::Color(c) if o.editor.kind().has_color() => o.editor.set_style(Style { color: COLORS[c], ..style }),
            Item::Size(size) if o.editor.kind().has_size() => o.editor.set_style(Style { size, ..style }),
            Item::Undo | Item::Redo => {
                o.editor.finish_typing();
                if item == Item::Undo {
                    o.editor.undo()
                } else {
                    o.editor.redo()
                }
            }
            Item::Copy | Item::Save | Item::Pin | Item::Guide | Item::Read | Item::Long => {
                o.editor.finish_typing();
            }
            _ => {}
        }
        o.refresh();
        self.share_styles(i);
        match item {
            Item::Copy => Some(Action::Copy),
            Item::Save => Some(Action::Save),
            Item::Pin => Some(Action::Pin),
            Item::Guide => Some(Action::Guide),
            Item::Read => Some(Action::Read),
            Item::Long => Some(Action::Long),
            Item::Cancel => self.request(i, Pending::Close),
            _ => None,
        }
    }

    /// The monitor whose area is selected, with everything needed to export it.
    pub fn result(&self) -> Option<(HWND, Rc<Frame>, Rect, List)> {
        let o = self.overlays.iter().find(|o| o.editor.area().is_some())?;
        Some((o.hwnd, o.frame.clone(), o.editor.area()?, o.editor.objects().clone()))
    }

    pub fn styles(&self) -> Option<Styles> {
        self.overlays.first().map(|o| o.editor.styles())
    }

    pub fn fail(&mut self, text: &'static str) {
        for o in &mut self.overlays {
            if o.editor.area().is_some() {
                o.error = Some(text);
                win::redraw(o.hwnd);
            }
        }
    }

    /// Closes the windows. Must not run while the app's state is in use.
    pub fn close(self) {
        unsafe {
            // The window that was in front gets the keyboard back.
            if IsWindow(Some(self.before)).as_bool() {
                let _ = SetForegroundWindow(self.before);
            }
            for o in &self.overlays {
                let _ = DestroyWindow(o.hwnd);
            }
        }
    }
}

impl Overlay {
    fn open(g: &Rc<Gfx>, m: Rect, frame: Frame, styles: Styles) -> Result<Self> {
        let hwnd = win::create(CLASS, "Uni Snap", WS_EX_TOPMOST | WS_EX_TOOLWINDOW, WS_POPUP, m)?;
        unsafe {
            // No rounded corners and no fade: the frozen image must cover the screen exactly, at once.
            let corners = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, 4);
            let no_fade = TRUE;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &no_fade as *const _ as _, 4);
        }
        let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.0;
        let mut editor = Editor::new((frame.width, frame.height), scale, styles);
        editor.reduce_motion = win::reduce_motion();
        Ok(Self {
            hwnd,
            frame: Rc::new(frame),
            monitor: m,
            editor,
            scale,
            g: g.clone(),
            target: None,
            cache: Cache::default(),
            bar: None,
            pressed: None,
            hover: None,
            focus: None,
            tip: None,
            pointer: pt(-1.0, -1.0),
            selecting_text: false,
            caret_on: true,
            half: None,
            last_frame: Instant::now(),
            error: None,
            question: None,
            saved: Saved::default(),
            strip: None,
        })
    }

    /// Shows the window with its image already drawn: hidden from view until the first frame is there.
    fn show(&mut self, look: &Look, active: bool) -> Result<()> {
        self.cloak(true);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = ValidateRect(Some(self.hwnd), None);
        }
        self.paint(look);
        self.cloak(false);
        if active {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        Ok(())
    }

    fn cloak(&self, on: bool) {
        let on = windows::core::BOOL::from(on);
        let _ = unsafe { DwmSetWindowAttribute(self.hwnd, DWMWA_CLOAK, &on as *const _ as _, 4) };
    }

    fn screen(&self) -> (f64, f64) {
        (self.frame.width as f64, self.frame.height as f64)
    }

    /// Something changed: draw again, and let the caret start visible.
    fn refresh(&mut self) {
        self.caret_on = true;
        win::redraw(self.hwnd);
        unsafe {
            if self.editor.typing().is_some() {
                SetTimer(Some(self.hwnd), CARET_TIMER, GetCaretBlinkTime().clamp(200, 2000), None);
            } else {
                let _ = KillTimer(Some(self.hwnd), CARET_TIMER);
            }
        }
    }

    fn timer(&mut self, id: usize) {
        if id == CARET_TIMER {
            self.caret_on = !self.caret_on;
        } else {
            let _ = unsafe { KillTimer(Some(self.hwnd), TIP_TIMER) };
            self.tip = self.hover;
        }
        win::redraw(self.hwnd);
    }

    // ---- Mouse ----

    fn press(&mut self, p: Point, shift: bool, double: bool, blocked: bool) -> Down {
        self.error = None;
        self.tip = None;
        self.focus = None;
        self.pointer = p;
        if let Some(bar) = self.bar.as_ref().filter(|b| b.area.contains(p)) {
            self.pressed = bar.at(p);
            self.refresh();
            return Down::Taken;
        }
        // Inside the text being typed the mouse moves the caret.
        if let Some(t) = self.editor.typing() {
            if t.area(&*self.g).grown(6.0 * self.scale).contains(p) {
                let pos = self.g.block(&t.edit.text(), t.at, t.size).map_or(0, |b| b.position(p));
                self.selecting_text = true;
                self.change_text(|t| {
                    if double {
                        let start = t.word_before(t.after(pos));
                        t.move_to(start, false);
                        t.move_to(t.word_after(start), true);
                    } else {
                        t.move_to(pos, shift)
                    }
                });
                return Down::Taken;
            }
        }
        let down = self.editor.down(p, shift, blocked, &*self.g);
        if double {
            self.editor.double_click(p, &*self.g);
        }
        self.show_cursor();
        self.refresh();
        down
    }

    fn motion(&mut self, p: Point, shift: bool) {
        if p == self.pointer {
            return;
        }
        self.pointer = p;
        if self.selecting_text {
            if let Some(t) = self.editor.typing() {
                let pos = self.g.block(&t.edit.text(), t.at, t.size).map_or(0, |b| b.position(p));
                self.change_text(|t| t.move_to(pos, true));
            }
            return;
        }
        if self.editor.moved(p, shift) {
            self.refresh();
        } else if self.editor.area().is_none() {
            win::redraw(self.hwnd); // the marked window and the magnifier follow the pointer
        }
        let hover = if self.editor.dragging() { None } else { self.bar.as_ref().and_then(|b| b.at(p)) };
        if hover != self.hover {
            self.hover = hover;
            self.tip = None;
            unsafe {
                if hover.is_some() {
                    SetTimer(Some(self.hwnd), TIP_TIMER, TIP_DELAY, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), TIP_TIMER);
                }
            }
            win::redraw(self.hwnd);
        }
    }

    /// Returns the toolbar button that was clicked.
    fn release(&mut self, p: Point) -> Option<Item> {
        self.selecting_text = false;
        self.editor.up();
        self.show_cursor();
        self.refresh();
        let pressed = self.pressed.take()?;
        self.bar.as_ref().and_then(|b| b.at(p)).filter(|i| *i == pressed)
    }

    fn show_cursor(&self) {
        let p = self.pointer;
        if self.question.is_some() || self.strip.as_ref().is_some_and(|s| s.area.contains(p)) {
            return win::set_cursor(IDC_ARROW);
        }
        let over_bar = !self.editor.dragging() && self.bar.as_ref().is_some_and(|b| b.area.contains(p));
        let over_text = self.editor.typing().is_some_and(|t| t.area(&*self.g).grown(6.0 * self.scale).contains(p));
        win::set_cursor(if over_bar {
            if self.hover.is_some() { IDC_HAND } else { IDC_ARROW }
        } else if over_text {
            IDC_IBEAM
        } else {
            match self.editor.cursor(p, &*self.g) {
                Cursor::Arrow => IDC_ARROW,
                Cursor::Cross => IDC_CROSS,
                Cursor::Text => IDC_IBEAM,
                Cursor::Move => IDC_SIZEALL,
                Cursor::Hand => IDC_HAND,
                Cursor::Resize(Handle::N | Handle::S) => IDC_SIZENS,
                Cursor::Resize(Handle::E | Handle::W) => IDC_SIZEWE,
                Cursor::Resize(Handle::NW | Handle::SE) => IDC_SIZENWSE,
                Cursor::Resize(Handle::NE | Handle::SW) => IDC_SIZENESW,
            }
        });
    }

    // ---- Keyboard ----

    fn enabled(&self, item: Item) -> bool {
        match item {
            Item::Undo => self.editor.can_undo(),
            Item::Redo => self.editor.can_redo(),
            Item::Color(_) => self.editor.kind().has_color(),
            Item::Size(_) => self.editor.kind().has_size(),
            Item::Divider => false,
            _ => true,
        }
    }

    fn next_focus(&mut self, back: bool) {
        let Some(bar) = &self.bar else { return };
        let mut items: Vec<Item> = bar.items.iter().map(|(i, _)| *i).filter(|i| self.enabled(*i)).collect();
        if back {
            items.reverse();
        }
        let at = items.iter().position(|i| Some(*i) == self.focus).map_or(0, |i| (i + 1) % items.len());
        self.focus = Some(items[at]);
        self.tip = self.focus;
        win::redraw(self.hwnd);
    }

    fn change_text(&mut self, change: impl FnOnce(&mut TextEdit)) {
        let g = self.g.clone();
        self.editor.edit_text(&*g, change);
        self.refresh();
    }

    fn type_unit(&mut self, unit: u16) {
        if self.editor.typing().is_none() {
            return;
        }
        let text = match (unit, self.half.take()) {
            (0xd800..=0xdbff, _) => {
                self.half = Some(unit);
                return;
            }
            (0xdc00..=0xdfff, Some(high)) => String::from_utf16_lossy(&[high, unit]),
            // Enter arrives here; the other control letters come from Ctrl and are handled as keys.
            (13, _) => "\n".into(),
            (0..=31 | 127, _) => return,
            _ => String::from_utf16_lossy(&[unit]),
        };
        self.change_text(|t| t.insert(&text));
    }

    /// Every key belongs to the text while it is typed. None of them starts a capture action.
    fn type_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        let Some(typing) = self.editor.typing() else { return };
        let edit = &typing.edit;
        let (caret, sel) = (edit.caret(), edit.selection());
        let block = self.g.block(&edit.text(), typing.at, typing.size);
        // Left and right follow what is seen, so they swap in a line that reads right to left.
        let line = edit.lines()[edit.line_of(caret)].clone();
        let rtl = block.as_ref().is_ok_and(|b| b.lines[edit.line_of(caret)].rtl);
        let forward = (key == VK_RIGHT) != rtl;
        let vertical = |down: bool| {
            let Ok(b) = &block else { return caret };
            let c = b.caret(caret);
            let next = edit.line_of(caret) as i32 + if down { 1 } else { -1 };
            match b.lines.get(next.max(-1) as usize) {
                Some(l) => b.position(pt(c.x, l.box_.center().y)),
                None if down => line.end,
                None => line.start,
            }
        };
        match key {
            VK_ESCAPE => {
                self.editor.finish_typing();
                self.refresh();
            }
            VK_LEFT | VK_RIGHT => {
                let to = match (forward, ctrl) {
                    _ if !sel.is_empty() && !shift && !ctrl => if forward { sel.end } else { sel.start },
                    (true, false) => edit.after(caret),
                    (false, false) => edit.before(caret),
                    (true, true) => edit.word_after(caret),
                    (false, true) => edit.word_before(caret),
                };
                self.change_text(|t| t.move_to(to, shift));
            }
            VK_UP | VK_DOWN => {
                let to = vertical(key == VK_DOWN);
                self.change_text(|t| t.move_to(to, shift));
            }
            VK_HOME => self.change_text(|t| t.move_to(if ctrl { 0 } else { line.start }, shift)),
            VK_END => self.change_text(|t| t.move_to(if ctrl { usize::MAX } else { line.end }, shift)),
            VK_BACK => self.change_text(TextEdit::backspace),
            VK_DELETE => self.change_text(TextEdit::delete),
            VK_A if ctrl => self.change_text(TextEdit::select_all),
            VK_Z if ctrl => self.change_text(TextEdit::undo),
            VK_Y if ctrl => self.change_text(TextEdit::redo),
            VK_C | VK_X if ctrl && !sel.is_empty() => {
                if crate::export::copy_text(edit.selected_text()).is_ok() && key == VK_X {
                    self.change_text(TextEdit::delete);
                }
            }
            VK_V if ctrl => {
                if let Some(text) = crate::export::pasted_text() {
                    self.change_text(|t| t.insert(&text));
                }
            }
            _ => {}
        }
    }

    /// Puts the window of an input method next to the caret.
    fn place_ime(&self) {
        let Some(t) = self.editor.typing() else { return };
        let Ok(b) = self.g.block(&t.edit.text(), t.at, t.size) else { return };
        let c = b.caret(t.edit.caret());
        unsafe {
            let context = ImmGetContext(self.hwnd);
            let form = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: c.x as i32, y: c.y as i32 }, ..Default::default() };
            let _ = ImmSetCompositionWindow(context, &form);
            let _ = ImmReleaseContext(self.hwnd, context);
        }
    }

    // ---- Drawing ----

    fn paint(&mut self, look: &Look) {
        let elapsed = self.last_frame.elapsed().as_secs_f64();
        self.last_frame = Instant::now();
        // The loop runs only while a spring moves.
        if self.editor.tick(elapsed) {
            win::redraw(self.hwnd);
        }
        // A lost graphics device is made again once.
        for _ in 0..2 {
            match self.try_paint(look) {
                Ok(()) => return,
                Err(_) => {
                    self.target = None;
                    self.cache = Cache::default();
                }
            }
        }
    }

    fn try_paint(&mut self, look: &Look) -> Result<()> {
        let g = self.g.clone();
        if self.target.is_none() {
            let target = g.window_target(self.hwnd)?;
            let base = windows::core::Interface::cast(&target)?;
            let image = Canvas::new(&g, &base).image(self.frame.width, self.frame.height, &self.frame.rgba)?;
            self.target = Some((target, image));
        }
        let (target, image) = self.target.clone().expect("made above");
        gfx::frame(&g, &target, |c| self.contents(c, &image, look))
    }

    fn contents(&mut self, c: &Canvas, image: &ID2D1Bitmap, look: &Look) -> Result<()> {
        let (w, h) = self.screen();
        let s = self.scale;
        c.draw_image(image, Area::new(0.0, 0.0, w, h));
        let Some(rect) = self.editor.area() else {
            self.bar = None;
            match self.editor.window_at(self.pointer).map(Area::from) {
                Some(window) => {
                    self.dim_around(c, window)?;
                    let line = (2.0 * s).round();
                    c.border(window, ON_SCREEN, 1.0, line)?;
                }
                None => c.fill(Area::new(0.0, 0.0, w, h), 0, 0.45)?,
            }
            self.saved_row(c, look, &[])?;
            return if self.strip.as_ref().is_some_and(|s| s.area.contains(self.pointer)) { Ok(()) } else { self.lens(c, image, look) };
        };
        let area = Area::from(rect);
        self.dim_around(c, area)?;
        let line = s.round().max(1.0);
        c.border(area.grown(2.0 * line), 0, 0.35, line)?;
        c.border(area.grown(line), ON_SCREEN, 1.0, line)?;

        let (frame, visible) = (self.frame.clone(), self.editor.visible());
        c.clipped(area, || draw::objects(c, visible, &frame, &mut self.cache))?;

        let colors = &look.colors;
        if self.editor.tool() == Tool::Select {
            for at in HANDLES.map(|h| h.on(rect)) {
                c.dot(at, 4.0 * s, 0xffffff)?;
                c.ring(at, 4.0 * s, colors.accent, s)?;
            }
        }
        self.handles(c, colors)?;
        self.typed_text(c, colors)?;

        if self.editor.dragging_area() {
            self.bar = None;
        } else {
            let bar = layout::toolbar(area, (w, h), s, look.rtl);
            self.toolbar(c, &bar, look)?;
            self.bar = Some(bar);
        }
        let size = format!("{} × {}", area.w, area.h);
        let width = c.g.text_width(&size, 12.0 * s, true) + 18.0 * s;
        let at = layout::place_label(area, (width.ceil(), (24.0 * s).ceil()), (w, h), s, look.rtl, self.bar.as_ref().map(|b| b.area));
        self.chip(c, at, &size, colors.surface, colors.fg, colors.border, false)?;
        self.tooltip(c, look)?;
        if self.editor.dragging_area() && !self.editor.moving_area() {
            self.lens(c, image, look)?;
        }
        if let Some(e) = self.error {
            let width = c.g.text_width(e, 13.0 * s, true) + 40.0 * s;
            let at = Area::new((w - width) / 2.0, 24.0 * s, width, 40.0 * s);
            self.chip(c, at, e, colors.danger_soft, colors.danger, colors.danger, look.rtl)?;
        }
        if self.editor.dragging_area() {
            self.strip = None;
        } else {
            let in_use: Vec<Area> = [Some(area), self.bar.as_ref().map(|b| b.area)].into_iter().flatten().collect();
            self.saved_row(c, look, &in_use)?;
        }
        self.ask(c, look)
    }

    fn button(&self, c: &Canvas, a: Area, text: &str, look: &Look, back: u32, fore: u32) -> Result<()> {
        c.round(a, 6.0 * self.scale, back, 1.0)?;
        c.text(text, a, Face { size: 13.5 * self.scale, bold: true, align: Align::Center, rtl: look.rtl, wrap: false }, fore)
    }

    /// The captures saved so far. Nothing without a guide.
    fn saved_row(&mut self, c: &Canvas, look: &Look, in_use: &[Area]) -> Result<()> {
        self.strip = None;
        if self.saved.count == 0 {
            return Ok(());
        }
        let Some(strip) = layout::strip(self.screen(), self.scale, look.rtl, self.saved.count, in_use) else { return Ok(()) };
        let (s, colors) = (self.scale, &look.colors);
        c.shadow(strip.area, 10.0 * s, s)?;
        c.round(strip.area, 10.0 * s, colors.surface, 1.0)?;
        c.round_border(strip.area, 10.0 * s, colors.border, s)?;
        for (thumb, a) in self.saved.thumbs.iter().rev().take(strip.shots.len()).rev().zip(&strip.shots) {
            let k = (a.w / thumb.width as f64).min(a.h / thumb.height as f64);
            let (w, h) = (thumb.width as f64 * k, thumb.height as f64 * k);
            let to = Area::new(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h);
            c.draw_picture(&c.image(thumb.width, thumb.height, &thumb.rgba)?, to);
            c.border(to.grown(s), colors.border_strong, 1.0, s)?;
        }
        let text = look.strings.strip_count.replace("{v}", &self.saved.count.to_string());
        c.text(&text, strip.text, Face { size: 13.0 * s, bold: true, align: Align::Center, rtl: look.rtl, wrap: false }, colors.fg)?;
        self.button(c, strip.button, look.strings.strip_open, look, colors.accent, colors.accent_fg)?;
        self.strip = Some(strip);
        Ok(())
    }

    fn ask(&self, c: &Canvas, look: &Look) -> Result<()> {
        let Some(q) = &self.question else { return Ok(()) };
        let (s, colors, t) = (self.scale, &look.colors, look.strings);
        let (w, h) = self.screen();
        c.fill(Area::new(0.0, 0.0, w, h), 0, 0.35)?;
        let [panel, text, yes, no] = layout::question((w, h), s, look.rtl);
        c.shadow(panel, 12.0 * s, s)?;
        c.round(panel, 12.0 * s, colors.surface, 1.0)?;
        let (question, agree) = if q.about == Pending::Delete { (t.ask_delete, t.yes_delete) } else { (t.ask_close, t.yes_close) };
        c.text(question, text, Face { size: 15.0 * s, bold: true, align: Align::Center, rtl: look.rtl, wrap: true }, colors.fg)?;
        let hot = |yes| q.hover == Some(yes);
        self.button(c, yes, agree, look, if hot(true) { colors.danger } else { colors.danger_soft }, if hot(true) { colors.surface } else { colors.danger })?;
        self.button(c, no, t.no_back, look, if hot(false) { colors.accent_hover } else { colors.accent }, colors.accent_fg)?;
        c.round_border((if q.yes { yes } else { no }).grown(3.0 * s), 9.0 * s, if q.yes { colors.danger } else { colors.accent }, 2.0 * s)
    }

    fn dim_around(&self, c: &Canvas, a: Area) -> Result<()> {
        let (w, h) = self.screen();
        for part in [
            Area::new(0.0, 0.0, w, a.y),
            Area::new(0.0, a.bottom(), w, h - a.bottom()),
            Area::new(0.0, a.y, a.x, a.h),
            Area::new(a.right(), a.y, w - a.right(), a.h),
        ] {
            c.fill(part, 0, 0.45)?;
        }
        Ok(())
    }

    /// Enlarged pixels around the pointer, with the exact place and colour of the middle one.
    fn lens(&self, c: &Canvas, image: &ID2D1Bitmap, look: &Look) -> Result<()> {
        const PIXELS: f64 = 15.0;
        let (w, h) = self.screen();
        let p = self.pointer;
        if p.x < 0.0 || p.y < 0.0 || p.x >= w || p.y >= h {
            return Ok(());
        }
        let (s, colors) = (self.scale, &look.colors);
        let zoom = (8.0 * s).round();
        let (side, info) = (PIXELS * zoom, (42.0 * s).round());
        let a = layout::place_lens(p, (side, side + info), (w, h), s);
        c.shadow(a, 4.0 * s, s)?;
        c.fill(a, colors.surface, 1.0)?;
        let (x, y) = (p.x.floor(), p.y.floor());
        let half = (PIXELS / 2.0).floor();
        let view = Area::new(a.x.round(), a.y.round(), side, side);
        c.clipped(view, || {
            c.fill(view, 0, 1.0)?; // beyond the screen's edge
            // The whole pixels that exist, each at its own place.
            let from = Area::new((x - half).max(0.0), (y - half).max(0.0), 0.0, 0.0);
            let (right, bottom) = ((x + half + 1.0).min(w), (y + half + 1.0).min(h));
            let from = Area::new(from.x, from.y, right - from.x, bottom - from.y);
            let to = Area::new(view.x + (from.x - x + half) * zoom, view.y + (from.y - y + half) * zoom, from.w * zoom, from.h * zoom);
            c.draw_part(image, from, to);
            let middle = Area::new(view.x + half * zoom, view.y + half * zoom, zoom, zoom);
            c.border(middle.grown(s), 0, 1.0, s)?;
            c.border(middle, 0xffffff, 1.0, s)
        })?;
        c.border(a.grown(s), colors.border_strong, 1.0, s)?;
        let i = (y as usize * self.frame.width as usize + x as usize) * 4;
        let rgb = &self.frame.rgba[i..i + 3];
        let hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
        let line = |i: f64| Area::new(a.x, view.bottom() + 3.0 * s + i * 18.0 * s, a.w, 18.0 * s);
        let face = |bold| Face { size: 11.5 * s, bold, align: Align::Center, rtl: false, wrap: false };
        c.text(&format!("{x}, {y}"), line(0.0), face(false), colors.muted)?;
        c.text(&hex, line(1.0), face(true), colors.fg)
    }

    #[allow(clippy::too_many_arguments)]
    fn chip(&self, c: &Canvas, a: Area, text: &str, back: u32, fore: u32, edge: u32, rtl: bool) -> Result<()> {
        let s = self.scale;
        c.round(a, 5.0 * s, back, 1.0)?;
        c.round_border(a, 5.0 * s, edge, s)?;
        c.text(text, a, Face { size: if a.h > 30.0 * s { 13.0 } else { 12.0 } * s, bold: true, align: Align::Center, rtl, wrap: false }, fore)
    }

    fn handles(&self, c: &Canvas, colors: &Palette) -> Result<()> {
        let Some((o, middle)) = self.editor.active() else { return Ok(()) };
        let s = self.scale;
        let around = match &o.shape {
            Shape::Text { at, text } => Some(snap_core::objects::text_area(*at, text, o.width, c.g).grown(4.0 * s)),
            Shape::Highlight(points) => {
                let (mut lo, mut hi) = (points[0], points[0]);
                for p in points {
                    lo = pt(lo.x.min(p.x), lo.y.min(p.y));
                    hi = pt(hi.x.max(p.x), hi.y.max(p.y));
                }
                Some(Area::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y).grown(o.width / 2.0 + 4.0 * s))
            }
            _ => None,
        };
        if let Some(a) = around {
            c.dashed(a, colors.accent, 1.5 * s)?;
        }
        for (grip, at) in o.grips(middle) {
            let (fill, edge) = if grip == Grip::Middle { (colors.accent, 0xffffff) } else { (0xffffff, colors.accent) };
            c.dot(at, 5.0 * s, fill)?;
            c.ring(at, 5.0 * s, edge, 1.5 * s)?;
        }
        Ok(())
    }

    fn typed_text(&self, c: &Canvas, colors: &Palette) -> Result<()> {
        let Some(t) = self.editor.typing() else { return Ok(()) };
        let s = self.scale;
        let block = c.g.block(&t.edit.text(), t.at, t.size)?;
        c.dashed(t.area(c.g).grown(5.0 * s), colors.accent, s)?;
        for a in block.marks(t.edit.selection()) {
            c.fill(a, colors.accent, 0.35)?;
        }
        c.block(&block, t.color)?;
        if self.caret_on {
            let a = block.caret(t.edit.caret());
            let w = (1.5 * s).round().max(1.0);
            c.fill(Area::new(a.x - w / 2.0, a.y + a.h * 0.12, w, a.h * 0.76), t.color, 1.0)?;
        }
        Ok(())
    }

    fn toolbar(&self, c: &Canvas, bar: &Toolbar, look: &Look) -> Result<()> {
        let (s, colors) = (self.scale, &look.colors);
        c.shadow(bar.area, 8.0 * s, s)?;
        c.round(bar.area, 8.0 * s, colors.surface, 1.0)?;
        c.round_border(bar.area, 8.0 * s, colors.border, s)?;
        let style = self.editor.style();
        for (item, a) in &bar.items {
            let item = *item;
            if item == Item::Divider {
                c.fill(Area::new((a.x + a.w / 2.0).round(), a.y + 6.0 * s, s.round(), a.h - 12.0 * s), colors.border, 1.0)?;
                continue;
            }
            let on = match item {
                Item::Tool(t) => t == self.editor.tool(),
                Item::Size(z) => z == style.size,
                Item::Color(i) => COLORS[i] == style.color,
                _ => false,
            };
            let hot = self.hover == Some(item) && self.enabled(item);
            let faint = if self.enabled(item) { 1.0 } else { 0.35 };
            if let Item::Color(i) = item {
                let r = 11.0 * s;
                c.dot(a.center(), r, if faint < 1.0 { colors.border_strong } else { COLORS[i] })?;
                if (on && faint == 1.0) || hot {
                    c.ring(a.center(), r + 3.0 * s, if on { COLORS[i] } else { colors.border_strong }, 2.0 * s)?;
                }
            } else {
                let main = item == Item::Copy;
                let (back, fore) = match (main, on, hot) {
                    (true, _, false) => (Some(colors.accent), colors.accent_fg),
                    (true, _, true) => (Some(colors.accent_hover), colors.accent_fg),
                    (_, _, false) if item == Item::Guide => (Some(colors.accent_soft), colors.accent_strong),
                    (_, true, _) => (Some(colors.accent_soft), colors.accent_strong),
                    (_, _, true) => (Some(colors.surface_2), colors.fg),
                    _ => (None, colors.fg),
                };
                if let Some(back) = back {
                    c.round(*a, 6.0 * s, back, 1.0)?;
                }
                if item == Item::Guide {
                    // The one button with words: it is how several captures are made in a row.
                    let side = 30.0 * s;
                    let (icon, text) = if look.rtl { (a.right() - side / 2.0 - 2.0 * s, a.x) } else { (a.x + side / 2.0 + 2.0 * s, a.x + side) };
                    c.icon(Icon::of(item).unwrap_or(Icon::General), pt(icon, a.center().y), 18.0 * s, fore, 1.0)?;
                    let face = Face { size: 12.5 * s, bold: true, align: Align::Center, rtl: look.rtl, wrap: false };
                    c.text(look.strings.next, Area::new(text, a.y, a.w - side, a.h), face, fore)?;
                }
                match (item, Icon::of(item)) {
                    (Item::Guide, _) => {}
                    (Item::Size(z), _) => c.dot(a.center(), [2.5, 4.5, 7.0][z as usize] * s, fore)?,
                    (_, Some(icon)) => c.icon(icon, a.center(), 18.0 * s, fore, faint)?,
                    _ => {}
                }
            }
            if self.focus == Some(item) {
                c.round_border(a.grown(1.5 * s), 7.0 * s, colors.accent, 2.0 * s)?;
            }
        }
        Ok(())
    }

    fn tooltip(&self, c: &Canvas, look: &Look) -> Result<()> {
        let (Some(item), Some(bar)) = (self.tip, &self.bar) else { return Ok(()) };
        let Some(a) = bar.find(item) else { return Ok(()) };
        let (s, t) = (self.scale, look.strings);
        let text = match item {
            Item::Tool(Tool::Select) => t.select,
            Item::Tool(Tool::Draw(k)) => [t.arrow, t.text, t.rect, t.highlight, t.pixelate, t.cover, t.step][k as usize],
            Item::Color(_) => t.color,
            Item::Size(z) => [t.small, t.medium, t.large][z as usize],
            Item::Undo => t.undo,
            Item::Redo => t.redo,
            Item::Copy => t.copy,
            Item::Save => t.save,
            Item::Pin => t.pin,
            Item::Guide => t.guide_add,
            Item::Read => t.read,
            Item::Long => t.long,
            Item::Cancel => t.cancel,
            Item::Divider => return Ok(()),
        };
        let (w, h) = (c.g.text_width(text, 12.0 * s, true) + 20.0 * s, 28.0 * s);
        let above = bar.area.y - h - 6.0 * s;
        let y = if above >= 4.0 * s { above } else { bar.area.bottom() + 6.0 * s };
        let x = (a.center().x - w / 2.0).min(self.screen().0 - w - 4.0 * s).max(4.0 * s);
        self.chip(c, Area::new(x, y, w, h), text, 0x0c0f14, 0xffffff, 0x2a303b, look.rtl)
    }
}
