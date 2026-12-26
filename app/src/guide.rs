//! The guide window: the captures in order, their texts and links, and the exports. Text fields are
//! Windows' own, so typing, input methods and screen readers work as everywhere.
use crate::gfx::{self, Align, Canvas, Face, Gfx};
use crate::overlay::Look;
use crate::{draw, win};
use snap_core::guide::{web_address, Guide};
use snap_core::layout::{self, GuidePart, GUIDE_LEAST, GUIDE_SIZE};
use snap_core::objects::Area;
use snap_core::pdf::{self, Piece};
use snap_core::strings::Strings;
use snap_core::text::{direction_of, Dir};
use snap_core::{html, Frame, Lang, Point, Rect};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETSEL};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("UniSnapGuide");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 | WS_CLIPCHILDREN.0);
/// The text fields in Tab order. Their position is their control number, counted from 1.
const FIELDS: [GuidePart; 5] = [GuidePart::GuideTitle, GuidePart::Number, GuidePart::Title, GuidePart::Note, GuidePart::Url];
const BUTTONS: [GuidePart; 9] =
    [GuidePart::Up, GuidePart::Down, GuidePart::Edit, GuidePart::Delete, GuidePart::Auto, GuidePart::Clear, GuidePart::Pdf, GuidePart::Html, GuidePart::Png];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    Pdf,
    Html,
    Png,
}

pub enum Ask {
    Close,
    Edit(u32),
    Delete(u32),
    /// Automatic numbers were turned on or off.
    Auto,
    Export(Export),
    Clear,
    /// The order changed: step numbers have to be counted again.
    Reordered,
}

pub struct GuideWindow {
    pub hwnd: HWND,
    g: Rc<Gfx>,
    target: Option<ID2D1HwndRenderTarget>,
    fields: [HWND; 5],
    font: HFONT,
    brush: HBRUSH,
    look: Look,
    scale: f64,
    selected: usize,
    scroll: f64,
    hover: Option<GuidePart>,
    pressed: Option<GuidePart>,
    /// A drawn button reached with the Tab key.
    focus: Option<GuidePart>,
    /// Images on the graphics card, by the address of their data and whether they are small.
    pictures: HashMap<(usize, bool), ID2D1Bitmap>,
    pub message: Option<&'static str>,
}

fn color(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16)
}

impl GuideWindow {
    pub fn open(g: &Rc<Gfx>, look: Look, guide: &Guide) -> Result<Self> {
        let hwnd = win::create(CLASS, look.strings.guide_window, WINDOW_EX_STYLE(0), STYLE, Rect::new(0, 0, 100, 100))?;
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let scale = dpi as f64 / 96.0;
        let work = win::work_area();
        let mut r = RECT { left: 0, top: 0, right: (GUIDE_SIZE.0 * scale) as i32, bottom: (GUIDE_SIZE.1 * scale) as i32 };
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut r, STYLE, false, WINDOW_EX_STYLE(0), dpi);
            let (w, h) = ((r.right - r.left).min(work.right - work.left), (r.bottom - r.top).min(work.bottom - work.top));
            let _ = SetWindowPos(hwnd, None, (work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2, w, h, SWP_NOZORDER);
        }
        let mut s = Self {
            hwnd,
            g: g.clone(),
            target: None,
            fields: [HWND::default(); 5],
            font: HFONT::default(),
            brush: HBRUSH::default(),
            look,
            scale,
            selected: guide.shots.len().saturating_sub(1),
            scroll: f64::MAX,
            hover: None,
            pressed: None,
            focus: None,
            pictures: HashMap::new(),
            message: None,
        };
        for i in 0..5 {
            s.fields[i] = s.field(i)?;
        }
        s.dress();
        s.fill(guide);
        s.arrange(guide);
        s.paint(guide);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(s)
    }

    fn field(&self, i: usize) -> Result<HWND> {
        let mut style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS;
        if FIELDS[i] == GuidePart::Note {
            style |= WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32) | WS_VSCROLL;
        } else {
            style |= WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        }
        // Addresses always read from left to right.
        let rtl = self.look.rtl && FIELDS[i] != GuidePart::Url;
        let ex = if rtl { WS_EX_RTLREADING | WS_EX_RIGHT | WS_EX_LEFTSCROLLBAR } else { WINDOW_EX_STYLE(0) };
        unsafe { CreateWindowExW(ex, w!("EDIT"), None, style, 0, 0, 10, 10, Some(self.hwnd), Some(HMENU((i + 1) as _)), Some(win::instance()), None) }
    }

    /// Font and colours of the text fields and the title bar.
    fn dress(&mut self) {
        let dark = BOOL::from(self.look.colors.dark);
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let old = (self.font, self.brush);
            let height = -(14.5 * self.scale).round() as i32;
            self.font = CreateFontW(height, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            self.brush = CreateSolidBrush(color(self.look.colors.surface));
            for f in self.fields {
                SendMessageW(f, WM_SETFONT, Some(WPARAM(self.font.0 as usize)), Some(LPARAM(1)));
            }
            // Shown in grey while the field is empty.
            for (i, text) in [(0, self.look.strings.guide_title), (4, "https://")] {
                let text = HSTRING::from(text);
                SendMessageW(self.fields[i], EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize)));
            }
            if !old.0.is_invalid() {
                let _ = DeleteObject(old.0.into());
                let _ = DeleteObject(old.1.into());
            }
        }
    }

    /// Language or theme changed.
    pub fn restyle(&mut self, look: Look, guide: &Guide) {
        let turned = look.rtl != self.look.rtl;
        self.look = look;
        let _ = unsafe { SetWindowTextW(self.hwnd, &HSTRING::from(look.strings.guide_window)) };
        if turned {
            for i in 0..5 {
                let old = self.fields[i];
                if let Ok(f) = self.field(i) {
                    self.fields[i] = f;
                    let _ = unsafe { DestroyWindow(old) };
                }
            }
        }
        self.dress();
        self.fill(guide);
        self.arrange(guide);
    }

    fn size(&self) -> (f64, f64) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        (r.right as f64, r.bottom as f64)
    }
    fn parts(&self, guide: &Guide) -> Vec<(GuidePart, Area)> {
        layout::guide(self.size(), self.scale, self.look.rtl, guide.shots.len(), self.scroll)
    }

    /// Puts the text fields in their places. Call after a change of size or captures.
    pub fn arrange(&mut self, guide: &Guide) {
        self.selected = self.selected.min(guide.shots.len().saturating_sub(1));
        self.scroll = self.scroll.clamp(0.0, layout::guide_scroll(self.size(), self.scale, guide.shots.len()));
        let parts = self.parts(guide);
        for (i, f) in self.fields.iter().enumerate() {
            let Some((_, a)) = parts.iter().find(|(p, _)| *p == FIELDS[i]) else { continue };
            let s = self.scale;
            let line = 21.0 * s;
            let inner = if FIELDS[i] == GuidePart::Note {
                a.grown(-7.0 * s)
            } else {
                Area::new(a.x + 10.0 * s, a.center().y - line / 2.0, a.w - 20.0 * s, line)
            };
            let show = i == 0 || !guide.shots.is_empty();
            unsafe {
                let _ = MoveWindow(*f, inner.x as i32, inner.y as i32, inner.w as i32, inner.h as i32, true);
                let _ = ShowWindow(*f, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
        win::redraw(self.hwnd);
    }

    /// Writes the texts of the selected capture into the fields.
    pub fn fill(&mut self, guide: &Guide) {
        let shot = guide.shots.get(self.selected);
        let of = |f: fn(&snap_core::guide::Shot) -> &String| shot.map(f).cloned().unwrap_or_default();
        for (f, text) in self.fields.iter().zip([guide.title.clone(), if shot.is_some() { guide.number(self.selected) } else { String::new() }, of(|s| &s.title), of(|s| &s.note), of(|s| &s.url)]) {
            let _ = unsafe { SetWindowTextW(*f, &HSTRING::from(text.replace('\n', "\r\n"))) };
        }
    }

    pub fn select(&mut self, i: usize, guide: &Guide) {
        self.selected = i;
        // Scroll it into view.
        let step = layout::SHOT_STEP * self.scale;
        let room = self.size().1 - 144.0 * self.scale;
        let top = i as f64 * step;
        self.scroll = self.scroll.min(top).max(top + step - room);
        self.fill(guide);
        self.arrange(guide);
    }

    pub fn close(self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteObject(self.font.into());
            let _ = DeleteObject(self.brush.into());
        }
    }

    // ---- Input ----

    /// Tab goes through the text fields and then the buttons.
    pub fn tab(&mut self, guide: &Guide, back: bool) {
        let stops: Vec<GuidePart> =
            FIELDS.into_iter().chain(BUTTONS).filter(|p| *p == GuidePart::GuideTitle || self.enabled(*p, guide)).collect();
        let field = unsafe { GetFocus() };
        let now = self.focus.or_else(|| self.fields.iter().position(|f| *f == field).map(|i| FIELDS[i]));
        let at = stops.iter().position(|p| Some(*p) == now);
        let n = stops.len();
        let next = stops[at.map_or(0, |i| if back { (i + n - 1) % n } else { (i + 1) % n })];
        unsafe {
            if let Some(i) = FIELDS.iter().position(|p| *p == next) {
                self.focus = None;
                let _ = SetFocus(Some(self.fields[i]));
                SendMessageW(self.fields[i], EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            } else {
                self.focus = Some(next);
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        win::redraw(self.hwnd);
    }

    fn enabled(&self, p: GuidePart, guide: &Guide) -> bool {
        match p {
            GuidePart::Up => self.selected > 0,
            GuidePart::Down => self.selected + 1 < guide.shots.len(),
            _ => !guide.shots.is_empty(),
        }
    }

    fn at(&self, p: Point, guide: &Guide) -> Option<GuidePart> {
        let parts = self.parts(guide);
        let list = parts.iter().find(|(q, _)| *q == GuidePart::List).is_some_and(|(_, a)| a.contains(p));
        let found = parts.iter().find(|(q, a)| a.contains(p) && (q.is_button() || matches!(q, GuidePart::Shot(_)) && list));
        found.map(|(q, _)| *q).filter(|q| !q.is_button() || self.enabled(*q, guide))
    }

    pub fn message_in(&mut self, guide: &mut Guide, msg: u32, wp: WPARAM, lp: LPARAM) -> (Option<LRESULT>, Option<Ask>) {
        let done = (Some(LRESULT(0)), None);
        match msg {
            WM_ERASEBKGND => return (Some(LRESULT(1)), None),
            WM_PAINT => {
                let _ = unsafe { ValidateRect(Some(self.hwnd), None) };
                self.paint(guide);
            }
            WM_SIZE => {
                self.target = None;
                self.pictures.clear();
                self.arrange(guide);
            }
            WM_GETMINMAXINFO => {
                let info = unsafe { &mut *(lp.0 as *mut MINMAXINFO) };
                info.ptMinTrackSize = POINT { x: (GUIDE_LEAST.0 * self.scale) as i32 + 16, y: (GUIDE_LEAST.1 * self.scale) as i32 + 40 };
            }
            WM_DPICHANGED => {
                self.scale = (wp.0 & 0xffff) as f64 / 96.0;
                self.dress();
                let r = unsafe { *(lp.0 as *const RECT) };
                let _ = unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
                self.target = None;
                self.pictures.clear();
                self.arrange(guide);
            }
            WM_CTLCOLOREDIT => unsafe {
                let dc = HDC(wp.0 as _);
                SetTextColor(dc, color(self.look.colors.fg));
                SetBkColor(dc, color(self.look.colors.surface));
                return (Some(LRESULT(self.brush.0 as isize)), None);
            },
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => {
                if self.typed(guide, wp.0 & 0xffff) {
                    return (Some(LRESULT(0)), Some(Ask::Auto));
                }
            }
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_SETFOCUS => {
                self.focus = None;
                win::redraw(self.hwnd);
            }
            WM_MOUSEMOVE => {
                let hover = self.at(win::point(lp), guide);
                if hover != self.hover {
                    self.hover = hover;
                    win::redraw(self.hwnd);
                }
            }
            WM_SETCURSOR if lp.0 as u32 & 0xffff == HTCLIENT && HWND(wp.0 as _) == self.hwnd => {
                win::set_cursor(if self.hover.is_some() { IDC_HAND } else { IDC_ARROW });
                return (Some(LRESULT(1)), None);
            }
            WM_MOUSEWHEEL => {
                self.scroll -= (wp.0 >> 16) as i16 as f64 / 120.0 * layout::SHOT_STEP * self.scale * 0.6;
                self.arrange(guide);
            }
            WM_LBUTTONDOWN => {
                self.pressed = self.at(win::point(lp), guide);
                self.focus = None;
                self.message = None;
                let _ = unsafe { SetFocus(Some(self.hwnd)) };
                win::redraw(self.hwnd);
            }
            WM_LBUTTONUP => {
                let p = self.at(win::point(lp), guide);
                if p.is_some() && p == self.pressed.take() {
                    return (Some(LRESULT(0)), self.activate(p.unwrap(), guide));
                }
            }
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_SPACE | VK_RETURN => return (Some(LRESULT(0)), self.focus.and_then(|p| self.activate(p, guide))),
                VK_UP if self.selected > 0 => self.select(self.selected - 1, guide),
                VK_DOWN if self.selected + 1 < guide.shots.len() => self.select(self.selected + 1, guide),
                VK_DELETE if !guide.shots.is_empty() => return (Some(LRESULT(0)), self.activate(GuidePart::Delete, guide)),
                VK_ESCAPE => return (Some(LRESULT(0)), Some(Ask::Close)),
                _ => {}
            },
            WM_CLOSE => return (Some(LRESULT(0)), Some(Ask::Close)),
            _ => return (None, None),
        }
        done
    }

    /// Returns true when this turned the automatic numbers off.
    fn typed(&mut self, guide: &mut Guide, control: usize) -> bool {
        let Some(field) = control.checked_sub(1).and_then(|i| self.fields.get(i)) else { return false };
        let mut text = vec![0u16; unsafe { GetWindowTextLengthW(*field) } as usize + 1];
        let n = unsafe { GetWindowTextW(*field, &mut text) } as usize;
        let text = String::from_utf16_lossy(&text[..n]).replace("\r\n", "\n");
        if control == 1 {
            guide.title = text;
        } else if let Some(s) = guide.shots.get_mut(self.selected) {
            match control {
                3 => s.title = text.clone(),
                4 => s.note = text.clone(),
                5 => s.url = text.clone(),
                _ => {}
            }
            if control == 2 {
                // Writing a number is how the user takes over the numbering.
                let old = guide.number(self.selected);
                if text != old {
                    guide.set_auto(false);
                    guide.shots[self.selected].number = text;
                    win::redraw(self.hwnd);
                    return true;
                }
            }
        }
        guide.unsaved = !guide.shots.is_empty();
        win::redraw(self.hwnd);
        false
    }

    fn activate(&mut self, p: GuidePart, guide: &mut Guide) -> Option<Ask> {
        if !matches!(p, GuidePart::Shot(_)) && !self.enabled(p, guide) {
            return None;
        }
        match p {
            GuidePart::Shot(i) => self.select(i, guide),
            GuidePart::Up | GuidePart::Down => {
                let to = if p == GuidePart::Up { self.selected - 1 } else { self.selected + 1 };
                guide.move_shot(self.selected, to);
                self.select(to, guide);
                return Some(Ask::Reordered);
            }
            GuidePart::Delete => return Some(Ask::Delete(guide.shots[self.selected].id)),
            GuidePart::Auto => {
                guide.set_auto(!guide.auto);
                self.fill(guide);
                return Some(Ask::Auto);
            }
            GuidePart::Edit => return Some(Ask::Edit(guide.shots[self.selected].id)),
            GuidePart::Clear => return Some(Ask::Clear),
            GuidePart::Pdf => return Some(Ask::Export(Export::Pdf)),
            GuidePart::Html => return Some(Ask::Export(Export::Html)),
            GuidePart::Png => return Some(Ask::Export(Export::Png)),
            _ => {}
        }
        None
    }

    // ---- Drawing ----

    pub fn paint(&mut self, guide: &Guide) {
        for _ in 0..2 {
            if self.target.is_none() {
                self.target = self.g.window_target(self.hwnd).ok();
                self.pictures.clear();
            }
            let Some(target) = self.target.clone() else { return };
            let g = self.g.clone();
            if gfx::frame(&g, &target, |c| self.contents(c, guide)).is_ok() {
                return;
            }
            self.target = None;
        }
    }

    /// The image of a capture, whole or small.
    fn picture(&mut self, c: &Canvas, data: &Rc<Vec<u8>>, small: bool) -> Result<ID2D1Bitmap> {
        let key = (Rc::as_ptr(data) as usize, small);
        if let Some(b) = self.pictures.get(&key) {
            return Ok(b.clone());
        }
        let frame = Frame::from_png(data).map_err(|_| windows::core::Error::from(E_FAIL))?;
        let most = if small { (230.0, 130.0) } else { (1600.0, 1000.0) };
        let frame = frame.shrunk(((most.0 * self.scale) as u32, (most.1 * self.scale) as u32));
        let b = c.image(frame.width, frame.height, &frame.rgba)?;
        self.pictures.insert(key, b.clone());
        Ok(b)
    }

    fn contents(&mut self, c: &Canvas, guide: &Guide) -> Result<()> {
        let (s, colors, t, rtl) = (self.scale, self.look.colors, self.look.strings, self.look.rtl);
        // Pictures of captures that are gone or were made again.
        let alive: Vec<usize> = guide.shots.iter().map(|s| Rc::as_ptr(&s.image) as usize).collect();
        self.pictures.retain(|(p, _), _| alive.contains(p));
        let face = |size: f64, bold: bool, align: Align| Face { size: size * s, bold, align, rtl, wrap: false };
        let fit = |w: f64, h: f64, a: Area| {
            let k = (a.w / w).min(a.h / h).min(1.0);
            Area::new(a.x + (a.w - w * k) / 2.0, a.y + (a.h - h * k) / 2.0, w * k, h * k)
        };
        c.clear(colors.bg);
        let parts = self.parts(guide);
        let find = |p: GuidePart| parts.iter().find(|(q, _)| *q == p).map(|(_, a)| *a).unwrap_or_default();
        let empty = guide.shots.is_empty();
        if empty {
            let a = find(GuidePart::Preview);
            c.text(t.guide_empty, a, Face { wrap: true, ..face(15.0, false, Align::Center) }, colors.muted)?;
        }
        let list = find(GuidePart::List);
        for (part, a) in &parts {
            let (part, a) = (*part, *a);
            match part {
                GuidePart::Shot(i) if a.bottom() > list.y && a.y < list.bottom() => {
                    let shot = &guide.shots[i];
                    let picture = self.picture(c, &shot.image, true)?;
                    c.clipped(list, || {
                        let on = i == self.selected;
                        c.round(a, 8.0 * s, if on { colors.accent_soft } else { colors.surface }, 1.0)?;
                        c.round_border(a, 8.0 * s, if on { colors.accent } else { colors.border }, if on { 2.0 * s } else { s })?;
                        let inner = Area::new(a.x + 8.0 * s, a.y + 8.0 * s, a.w - 16.0 * s, a.h - 42.0 * s);
                        c.draw_picture(&picture, fit(shot.width as f64, shot.height as f64, inner));
                        // Read in the title's own direction, but kept on the side where lists start.
                        let name = [guide.number(i), shot.title.trim().to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ");
                        let own = direction_of(&shot.title, if rtl { Dir::Rtl } else { Dir::Ltr }) == Dir::Rtl;
                        let side = if own == rtl { Align::Start } else { Align::End };
                        let line = Area::new(a.x + 10.0 * s, a.bottom() - 30.0 * s, a.w - 20.0 * s, 24.0 * s);
                        c.clipped(line, || c.text(&name, line, Face { rtl: own, ..face(13.0, true, side) }, colors.fg))
                    })?;
                }
                GuidePart::Preview if !empty => {
                    let shot = &guide.shots[self.selected];
                    let picture = self.picture(c, &shot.image, false)?;
                    let to = fit(shot.width as f64, shot.height as f64, a);
                    c.draw_picture(&picture, to);
                    c.border(to.grown(s), colors.border_strong, 1.0, s)?;
                }
                GuidePart::GuideTitle | GuidePart::Number | GuidePart::Title | GuidePart::Note | GuidePart::Url if part == GuidePart::GuideTitle || !empty => {
                    c.round(a, 6.0 * s, colors.surface, 1.0)?;
                    c.round_border(a, 6.0 * s, colors.border_strong, s)?;
                }
                GuidePart::NumberLabel | GuidePart::TitleLabel | GuidePart::NoteLabel | GuidePart::UrlLabel if !empty => {
                    let bad = part == GuidePart::UrlLabel && {
                        let url = &guide.shots[self.selected].url;
                        !url.trim().is_empty() && web_address(url).is_none()
                    };
                    let text = match part {
                        GuidePart::NumberLabel => t.guide_number,
                        GuidePart::TitleLabel => t.guide_step,
                        GuidePart::NoteLabel => t.guide_note,
                        _ if bad => t.guide_bad_url,
                        _ => t.guide_url,
                    };
                    c.text(text, a, face(12.0, bad, Align::Start), if bad { colors.danger } else { colors.muted })?;
                }
                p if p.is_button() => {
                    let (on, hot) = (self.enabled(p, guide), self.hover == Some(p));
                    let main = p == GuidePart::Pdf && on;
                    let text = match p {
                        GuidePart::Up => t.guide_up,
                        GuidePart::Down => t.guide_down,
                        GuidePart::Edit => t.guide_edit,
                        GuidePart::Delete => t.guide_delete,
                        GuidePart::Auto if guide.auto => t.guide_auto_on,
                        GuidePart::Auto => t.guide_auto_off,
                        GuidePart::Clear => t.guide_clear,
                        GuidePart::Pdf => t.guide_pdf,
                        GuidePart::Html => t.guide_html,
                        _ => t.guide_png,
                    };
                    let back = match (main, hot && on) {
                        (true, true) => colors.accent_hover,
                        (true, false) => colors.accent,
                        (false, true) => colors.surface_2,
                        _ => colors.surface,
                    };
                    c.round(a, 6.0 * s, back, 1.0)?;
                    if !main {
                        c.round_border(a, 6.0 * s, colors.border_strong, s)?;
                    }
                    let fore = match (main, on, p) {
                        (true, ..) => colors.accent_fg,
                        (_, false, _) => colors.border_strong,
                        (.., GuidePart::Delete) => colors.danger,
                        _ => colors.fg,
                    };
                    c.text(text, a, face(13.5, true, Align::Center), fore)?;
                    if self.focus == Some(p) {
                        c.round_border(a.grown(3.0 * s), 8.0 * s, colors.accent, 2.0 * s)?;
                    }
                }
                _ => {}
            }
        }
        if let Some(text) = self.message {
            let a = find(GuidePart::Preview);
            let w = c.g.text_width(text, 13.5 * s, true) + 40.0 * s;
            let a = Area::new(a.center().x - w / 2.0, a.y + 10.0 * s, w, 40.0 * s);
            c.round(a, 6.0 * s, colors.danger_soft, 1.0)?;
            c.text(text, a, face(13.5, true, Align::Center), colors.danger)?;
        }
        Ok(())
    }
}

/// Makes the images of these captures again from their sources, after their numbers changed.
pub fn redo_images(g: &Gfx, guide: &mut Guide, which: &[usize]) {
    for i in which {
        let Some(s) = guide.shots.get_mut(*i) else { continue };
        let made = Frame::from_png(&s.source.frame).and_then(|f| draw::flatten(g, &f, s.source.area, &s.source.objects)).and_then(|f| f.to_png());
        if let Ok(png) = made {
            s.image = Rc::new(png);
        }
    }
}

const INK: u32 = 0x171b22;
const LINK: u32 = 0x1f5a3d;

/// The finished file, or a message for the user.
pub fn export(g: &Gfx, guide: &Guide, kind: Export, lang: Lang, t: &'static Strings) -> std::result::Result<Vec<u8>, &'static str> {
    let failed = |_: String| t.save_failed;
    match kind {
        Export::Html => Ok(html::guide(guide, lang).into_bytes()),
        Export::Pdf => {
            // Three pixels per point: 216 dots per inch.
            const SCALE: f64 = 3.0;
            let width = ((pdf::PAGE.0 - 2.0 * pdf::MARGIN) * SCALE) as u32;
            let piece = |text: &str, points: f64, bold: bool, rgb: u32, link: Option<String>| {
                g.text_image(text, width, points * SCALE, bold, rgb, 0xffffff).map(|(image, line)| Piece::Text { image, scale: SCALE, line, link }).map_err(failed)
            };
            let mut groups = Vec::new();
            if !guide.title.trim().is_empty() {
                groups.push(vec![piece(guide.title.trim(), 22.0, true, INK, None)?, Piece::Gap(14.0)]);
            }
            for (i, s) in guide.shots.iter().enumerate() {
                let mut group = Vec::new();
                if let Some(text) = heading(guide, i, lang) {
                    group = vec![piece(&text, 14.0, true, INK, None)?, Piece::Gap(4.0)];
                }
                group.push(Piece::Shot(pdf::Image::from_png(&s.image).ok_or(t.save_failed)?));
                if !s.note.trim().is_empty() {
                    group.push(Piece::Gap(6.0));
                    group.push(piece(s.note.trim(), 11.0, false, INK, None)?);
                }
                if let Some(url) = web_address(&s.url) {
                    group.push(Piece::Gap(3.0));
                    group.push(piece(&url, 10.0, false, LINK, Some(url.clone()))?);
                }
                group.push(Piece::Gap(22.0));
                groups.push(group);
            }
            Ok(pdf::write(groups))
        }
        Export::Png => {
            let width = guide.shots.iter().map(|s| s.width).max().unwrap_or(1).max(640);
            let k = (width as f64 / 1000.0).clamp(1.0, 2.5);
            let high: u64 = guide.shots.iter().map(|s| s.height as u64 + 200).sum();
            if high * width as u64 > 120_000_000 {
                return Err(t.guide_too_long);
            }
            let text = |text: &str, size: f64, bold: bool, rgb: u32| g.text_image(text, width, size * k, bold, rgb, 0xffffff).map(|(f, _)| f).map_err(failed);
            let mut parts = Vec::new();
            if !guide.title.trim().is_empty() {
                parts.push(text(guide.title.trim(), 30.0, true, INK)?);
            }
            for (i, s) in guide.shots.iter().enumerate() {
                if let Some(head) = heading(guide, i, lang) {
                    parts.push(text(&head, 20.0, true, INK)?);
                }
                parts.push(Frame::from_png(&s.image).map_err(failed)?);
                if !s.note.trim().is_empty() {
                    parts.push(text(s.note.trim(), 17.0, false, INK)?);
                }
                if let Some(url) = web_address(&s.url) {
                    parts.push(text(&url, 15.0, false, LINK)?);
                }
            }
            Frame::stacked(&parts, (16.0 * k) as u32, 0xffffff).to_png().map_err(failed)
        }
    }
}

/// "3. Title", or what there is of it. None for a step with neither number nor title.
fn heading(guide: &Guide, i: usize, lang: Lang) -> Option<String> {
    let (number, title) = (guide.number(i), guide.shots[i].title.trim());
    match (number.is_empty(), title.is_empty(), lang) {
        (true, true, _) => None,
        (true, false, _) => Some(title.into()),
        (false, true, Lang::Ar) => Some(format!("الخطوة {number}")),
        (false, true, Lang::En) => Some(format!("Step {number}")),
        _ => Some(format!("{number}. {title}")),
    }
}
