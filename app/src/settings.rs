//! The settings window.
use crate::gfx::{self, Align, Canvas, Face, Gfx, Icon};
use crate::overlay::Look;
use crate::update::{self, State};
use crate::win;
use snap_core::config::{hotkey_labels, key_name};
use snap_core::layout::{self, Part, SETTINGS_WIDTH};
use snap_core::objects::Area;
use snap_core::{is_valid_hotkey, pt, Config, Lang, Point, Rect, Theme};
use std::rc::Rc;
use windows::core::{w, Result, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, ValidateRect, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("UniSnapSettings");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

/// What the window asks the app to do.
pub enum Wish {
    Close,
    /// While new keys are recorded the old hotkey must not fire.
    PauseHotkey,
    ResumeHotkey,
    Hotkey(String),
    Lang(Lang),
    Theme(Theme),
    Autostart(bool),
    ChooseFolder,
    AutoUpdate(bool),
    CheckUpdates,
    InstallUpdate,
}

/// What the window shows, from the app.
pub struct Facts<'a> {
    pub config: &'a Config,
    pub look: Look,
    pub hotkey_on: bool,
    pub autostart: bool,
    pub update: &'a State,
}

pub struct Settings {
    pub hwnd: HWND,
    g: Rc<Gfx>,
    target: Option<ID2D1HwndRenderTarget>,
    parts: Vec<(Part, Area)>,
    scale: f64,
    pub recording: bool,
    /// Keys another program owns, or the rule for valid keys.
    problem: Option<Problem>,
    hover: Option<Part>,
    pressed: Option<Part>,
    focus: Option<Part>,
}

enum Problem {
    Taken(String),
    Invalid,
}

/// The primary monitor without its taskbar.
fn work_area() -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut info) };
    info.rcWork
}

impl Settings {
    pub fn open(g: &Rc<Gfx>, facts: &Facts) -> Result<Self> {
        let hwnd = win::create(CLASS, "Uni Snap", WINDOW_EX_STYLE(0), STYLE, Rect::new(0, 0, 100, 100))?;
        let mut s = Self {
            hwnd,
            g: g.clone(),
            target: None,
            parts: vec![],
            scale: 1.0,
            recording: false,
            problem: None,
            hover: None,
            pressed: None,
            focus: None,
        };
        s.arrange(facts, true);
        Ok(s)
    }

    /// Fits the window to its contents. Call after anything that can change them.
    pub fn arrange(&mut self, facts: &Facts, center: bool) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let work = work_area();
        // A small screen with a large scale has no room for the window at full size.
        let title = unsafe { GetSystemMetricsForDpi(SM_CYCAPTION, dpi) } as f64 + 16.0;
        let full = layout::settings(1.0, false, true).1;
        self.scale = (dpi as f64 / 96.0).min(((work.bottom - work.top) as f64 - title) / full);
        let dark = BOOL::from(facts.look.colors.dark);
        let _ = unsafe { DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4) };
        let (parts, height) = layout::settings(self.scale, facts.look.rtl, self.message(facts).is_some());
        self.parts = parts;
        let mut r = RECT { left: 0, top: 0, right: (SETTINGS_WIDTH * self.scale).round() as i32, bottom: height.round() as i32 };
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut r, STYLE, false, WINDOW_EX_STYLE(0), dpi);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let (x, y) = ((work.left + work.right - w) / 2, ((work.top + work.bottom - h) / 2).max(work.top));
            let flags = if center { SWP_NOZORDER } else { SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE };
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, flags);
        }
        self.target = None;
        win::redraw(self.hwnd);
    }

    pub fn show(&mut self, facts: &Facts) {
        self.paint(facts);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn taken(&mut self, keys: &str) {
        self.problem = Some(Problem::Taken(keys.into()));
    }
    pub fn solved(&mut self) {
        self.problem = None;
    }

    fn message(&self, facts: &Facts) -> Option<String> {
        let t = facts.look.strings;
        let taken = |k: &str| t.hotkey_taken.replace("{k}", &hotkey_labels(k).join("+"));
        match &self.problem {
            Some(Problem::Taken(k)) => Some(taken(k)),
            Some(Problem::Invalid) => Some(t.hotkey_invalid.into()),
            None if !facts.hotkey_on && !self.recording => Some(taken(&facts.config.hotkey)),
            None => None,
        }
    }

    fn at(&self, p: Point) -> Option<Part> {
        // A switch is small, so its label works too.
        self.parts.iter().find(|(part, a)| a.contains(p) && (part.is_control() || matches!(part, Part::AutostartLabel | Part::AutoUpdateLabel))).map(|(p, _)| {
            match p {
                Part::AutostartLabel => Part::Autostart,
                Part::AutoUpdateLabel => Part::AutoUpdate,
                p => *p,
            }
        })
    }

    pub fn message_in(&mut self, facts: &Facts, msg: u32, wp: WPARAM, lp: LPARAM) -> (Option<LRESULT>, Option<Wish>) {
        let done = (Some(LRESULT(0)), None);
        match msg {
            WM_ERASEBKGND => return (Some(LRESULT(1)), None),
            WM_PAINT => {
                let _ = unsafe { ValidateRect(Some(self.hwnd), None) };
                self.paint(facts);
            }
            WM_SIZE => {
                self.target = None;
                win::redraw(self.hwnd);
            }
            WM_DPICHANGED => {
                let r = unsafe { *(lp.0 as *const RECT) };
                let _ = unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
                self.arrange(facts, false);
            }
            WM_MOUSEMOVE => {
                let hover = self.at(win::point(lp));
                if hover != self.hover {
                    self.hover = hover;
                    win::redraw(self.hwnd);
                }
            }
            WM_SETCURSOR if lp.0 as u32 & 0xffff == HTCLIENT => {
                win::set_cursor(if self.hover.is_some() { IDC_HAND } else { IDC_ARROW });
                return (Some(LRESULT(1)), None);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.focus = None;
                self.pressed = self.at(win::point(lp));
                win::redraw(self.hwnd);
            }
            WM_LBUTTONUP => {
                let part = self.at(win::point(lp));
                if part.is_some() && part == self.pressed.take() {
                    return (Some(LRESULT(0)), self.activate(part.unwrap(), facts));
                }
            }
            // Print Screen only reports being released.
            WM_KEYUP if self.recording && wp.0 as u16 == VK_SNAPSHOT.0 => return (Some(LRESULT(0)), self.record(facts, VK_SNAPSHOT)),
            WM_KEYDOWN | WM_SYSKEYDOWN if self.recording => {
                if lp.0 >> 30 & 1 == 0 {
                    return (Some(LRESULT(0)), self.record(facts, VIRTUAL_KEY(wp.0 as u16)));
                }
            }
            WM_KEYDOWN => {
                let controls: Vec<Part> = self.parts.iter().map(|(p, _)| *p).filter(|p| p.is_control()).collect();
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_TAB => {
                        let n = controls.len();
                        let at = controls.iter().position(|p| Some(*p) == self.focus);
                        let next = if win::pressed(VK_SHIFT) { at.map_or(n - 1, |i| (i + n - 1) % n) } else { at.map_or(0, |i| (i + 1) % n) };
                        self.focus = Some(controls[next]);
                        win::redraw(self.hwnd);
                    }
                    VK_SPACE | VK_RETURN => return (Some(LRESULT(0)), self.focus.and_then(|p| self.activate(p, facts))),
                    VK_ESCAPE => return (Some(LRESULT(0)), Some(Wish::Close)),
                    _ => {}
                }
            }
            WM_KILLFOCUS if self.recording => {
                self.recording = false;
                return (Some(LRESULT(0)), Some(Wish::ResumeHotkey));
            }
            WM_CLOSE => return (Some(LRESULT(0)), Some(Wish::Close)),
            _ => return (None, None),
        }
        done
    }

    fn record(&mut self, facts: &Facts, key: VIRTUAL_KEY) -> Option<Wish> {
        if key == VK_ESCAPE {
            self.recording = false;
            return Some(Wish::ResumeHotkey);
        }
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].contains(&key) {
            return None;
        }
        let held = [(VK_CONTROL, "Ctrl+"), (VK_MENU, "Alt+"), (VK_SHIFT, "Shift+")];
        let mods: String = held.into_iter().filter(|(k, _)| win::pressed(*k)).map(|(_, n)| n).collect();
        let keys = key_name(key.0).map(|k| mods + &k).filter(|k| is_valid_hotkey(k));
        match keys {
            // Windows keeps the Win key for itself.
            Some(keys) if !win::pressed(VK_LWIN) && !win::pressed(VK_RWIN) => {
                self.recording = false;
                Some(Wish::Hotkey(keys))
            }
            _ => {
                self.problem = Some(Problem::Invalid);
                self.arrange(facts, false);
                None
            }
        }
    }

    fn activate(&mut self, part: Part, facts: &Facts) -> Option<Wish> {
        Some(match part {
            Part::HotkeyButton => {
                self.recording = !self.recording;
                self.problem = None;
                if self.recording {
                    Wish::PauseHotkey
                } else {
                    Wish::ResumeHotkey
                }
            }
            Part::Lang(l) => Wish::Lang(l),
            Part::Theme(t) => Wish::Theme(t),
            Part::Autostart => Wish::Autostart(!facts.autostart),
            Part::FolderButton => Wish::ChooseFolder,
            Part::AutoUpdate => Wish::AutoUpdate(!facts.config.auto_update),
            Part::UpdateButton => match facts.update {
                State::Checking | State::Downloading | State::Installing => return None,
                State::Available(_) => Wish::InstallUpdate,
                _ => Wish::CheckUpdates,
            },
            _ => return None,
        })
    }

    pub fn paint(&mut self, facts: &Facts) {
        for _ in 0..2 {
            if self.target.is_none() {
                self.target = self.g.window_target(self.hwnd).ok();
            }
            let Some(target) = self.target.clone() else { return };
            let g = self.g.clone();
            if gfx::frame(&g, &target, |c| self.contents(c, facts)).is_ok() {
                return;
            }
            self.target = None;
        }
    }

    fn contents(&self, c: &Canvas, facts: &Facts) -> Result<()> {
        let (s, colors, t, rtl) = (self.scale, &facts.look.colors, facts.look.strings, facts.look.rtl);
        let config = facts.config;
        let face = |size: f64, bold: bool, align: Align| Face { size: size * s, bold, align, rtl, wrap: false };
        c.clear(colors.bg);
        let title = |a: &Area, icon: Icon, text: &str| -> Result<()> {
            let side = 16.0 * s;
            let x = if rtl { a.right() - side } else { a.x };
            c.icon(icon, pt(x + side / 2.0, a.center().y), side, colors.muted, 1.0)?;
            let shift = side + 10.0 * s;
            let rest = Area::new(if rtl { a.x } else { a.x + shift }, a.y, a.w - shift, a.h);
            c.text(text, rest, face(14.5, true, Align::Start), colors.fg)
        };
        let button = |a: &Area, part: Part, text: &str, main: bool, on: bool| -> Result<()> {
            let hot = self.hover == Some(part) && on;
            let r = 6.0 * s;
            if main {
                c.round(*a, r, if hot { colors.accent_hover } else { colors.accent }, 1.0)?;
            } else {
                c.round(*a, r, if hot { colors.surface_2 } else { colors.surface }, 1.0)?;
                c.round_border(*a, r, colors.border_strong, s)?;
            }
            c.text(text, *a, face(13.5, true, Align::Center), if main { colors.accent_fg } else if on { colors.fg } else { colors.muted })
        };
        let segment = |a: &Area, part: Part, text: &str, on: bool| -> Result<()> {
            c.fill(*a, colors.surface_2, 1.0)?;
            if on {
                c.round(a.grown(-2.0 * s), 5.0 * s, colors.surface, 1.0)?;
                c.round_border(a.grown(-2.0 * s), 5.0 * s, colors.accent, 1.5 * s)?;
            }
            let hot = self.hover == Some(part);
            c.text(text, *a, face(13.5, on, Align::Center), if on || hot { colors.fg } else { colors.muted })
        };
        let switch = |a: &Area, on: bool| -> Result<()> {
            c.round(*a, a.h / 2.0, if on { colors.accent } else { colors.border_strong }, 1.0)?;
            let r = a.h / 2.0;
            let x = if on != rtl { a.right() - r } else { a.x + r };
            c.dot(pt(x, a.center().y), r - 2.0 * s, 0xffffff)
        };

        for (part, a) in &self.parts {
            let part = *part;
            match part {
                Part::Card => {
                    c.round(*a, 8.0 * s, colors.surface, 1.0)?;
                    c.round_border(*a, 8.0 * s, colors.border, s)?;
                }
                Part::HotkeyTitle => title(a, Icon::Keyboard, t.hotkey_title)?,
                Part::GeneralTitle => title(a, Icon::General, t.general)?,
                Part::UpdatesTitle => title(a, Icon::Updates, t.updates)?,
                Part::HotkeyBadge if self.recording => {}
                Part::HotkeyBadge => {
                    let (back, fore, text) = if facts.hotkey_on {
                        (colors.success_soft, colors.success, t.hotkey_ready)
                    } else {
                        (colors.danger_soft, colors.danger, t.hotkey_off)
                    };
                    c.round(*a, a.h / 2.0, back, 1.0)?;
                    c.text(text, *a, face(11.5, true, Align::Center), fore)?;
                }
                Part::HotkeyBody => c.text(t.hotkey_body, *a, Face { wrap: true, ..face(13.0, false, Align::Start) }, colors.muted)?,
                Part::HotkeyKeys if self.recording => c.text(t.hotkey_press, *a, face(13.5, true, Align::Start), colors.accent_strong)?,
                Part::HotkeyKeys => self.keys(c, a, &config.hotkey, facts)?,
                Part::HotkeyButton => button(a, part, if self.recording { t.hotkey_stop } else { t.hotkey_change }, !self.recording, true)?,
                Part::HotkeyMessage => {
                    if let Some(text) = self.message(facts) {
                        c.round(*a, 6.0 * s, colors.danger_soft, 1.0)?;
                        c.text(&text, a.grown(-8.0 * s), face(12.5, false, Align::Start), colors.danger)?;
                    }
                }
                Part::LangLabel => c.text(t.language, *a, face(13.5, false, Align::Start), colors.fg)?,
                Part::ThemeLabel => c.text(t.theme, *a, face(13.5, false, Align::Start), colors.fg)?,
                Part::AutostartLabel => c.text(t.autostart, *a, face(13.5, false, Align::Start), colors.fg)?,
                Part::AutoUpdateLabel => c.text(t.update_auto, *a, face(13.5, false, Align::Start), colors.fg)?,
                Part::Lang(l) => segment(a, part, if l == Lang::Ar { "العربية" } else { "English" }, config.lang == l)?,
                Part::Theme(x) => {
                    let text = match x {
                        Theme::Light => t.light,
                        Theme::Dark => t.dark,
                        Theme::System => t.system,
                    };
                    segment(a, part, text, config.theme == x)?;
                }
                Part::FolderLabel => c.text(t.folder, *a, face(13.5, false, Align::Start), colors.fg)?,
                Part::Folder => {
                    // The end of a path says more than its beginning.
                    let name = std::path::Path::new(&config.save_folder).file_name().map(|n| n.to_string_lossy().into_owned());
                    let text = if config.save_folder.is_empty() { t.folder_default.into() } else { name.unwrap_or(config.save_folder.clone()) };
                    c.clipped(*a, || c.text(&text, *a, face(12.5, false, Align::End), colors.muted))?;
                }
                Part::FolderButton => button(a, part, t.folder_change, false, true)?,
                Part::Autostart => switch(a, facts.autostart)?,
                Part::AutoUpdate => switch(a, config.auto_update)?,
                Part::UpdateButton => {
                    let (text, main, on) = match facts.update {
                        State::Checking => (t.update_checking, false, false),
                        State::Downloading | State::Installing => (t.update_downloading, false, false),
                        State::Available(_) => (t.update_install, true, true),
                        _ => (t.update_check, false, true),
                    };
                    button(a, part, text, main, on)?;
                }
                Part::Version => c.text(&t.version.replace("{v}", update::VERSION), *a, face(13.5, true, Align::Start), colors.fg)?,
                Part::UpdateStatus => {
                    let (text, color) = match facts.update {
                        State::Available(r) => (t.update_available.replace("{v}", &r.version), colors.accent_strong),
                        State::Latest => (t.update_latest.into(), colors.muted),
                        State::Failed => (t.update_failed.into(), colors.danger),
                        State::Damaged => (t.update_damaged.into(), colors.danger),
                        State::Unknown => (t.update_never.into(), colors.muted),
                        _ => (String::new(), colors.muted),
                    };
                    c.text(&text, *a, face(12.5, false, Align::Start), color)?;
                }
                Part::Privacy => c.text(t.privacy, *a, Face { wrap: true, ..face(12.0, false, Align::Start) }, colors.muted)?,
            }
            if self.focus == Some(part) {
                c.round_border(a.grown(3.0 * s), 8.0 * s, colors.accent, 2.0 * s)?;
            }
        }
        Ok(())
    }

    /// Key caps. They read from left to right in both languages.
    fn keys(&self, c: &Canvas, a: &Area, keys: &str, facts: &Facts) -> Result<()> {
        let (s, colors) = (self.scale, &facts.look.colors);
        let caps: Vec<(String, f64)> = hotkey_labels(keys).into_iter().map(|k| (c.g.text_width(&k, 12.0 * s, true) + 16.0 * s, k)).map(|(w, k)| (k, w.max(26.0 * s))).collect();
        let total: f64 = caps.iter().map(|(_, w)| w + 6.0 * s).sum::<f64>() - 6.0 * s;
        let mut x = if facts.look.rtl { a.right() - total } else { a.x };
        for (label, w) in caps {
            let cap = Area::new(x, a.center().y - 13.0 * s, w, 26.0 * s);
            c.round(Area::new(cap.x, cap.y + 1.5 * s, cap.w, cap.h), 5.0 * s, colors.border_strong, 1.0)?;
            c.round(cap, 5.0 * s, colors.surface, 1.0)?;
            c.round_border(cap, 5.0 * s, colors.border_strong, s)?;
            c.text(&label, cap, Face { size: 12.0 * s, bold: true, align: Align::Center, rtl: false, wrap: false }, colors.muted)?;
            x += w + 6.0 * s;
        }
        Ok(())
    }
}
