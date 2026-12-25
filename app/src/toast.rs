//! A short message at the bottom of the screen that goes away by itself. A click can do something.
use crate::gfx::{self, Align, Face, Gfx};
use crate::overlay::Look;
use crate::win;
use snap_core::objects::Area;
use snap_core::{Frame, Rect};
use std::rc::Rc;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("UniSnapToast");
const TIME: u32 = 3500;

/// What a click does.
pub enum Click {
    Nothing,
    OpenGuide,
    Save(Frame),
}

pub struct Toast {
    pub hwnd: HWND,
    g: Rc<Gfx>,
    target: ID2D1HwndRenderTarget,
    text: String,
    look: Look,
    size: Area,
    scale: f64,
    pub click: Option<Click>,
}

impl Toast {
    pub fn open(g: &Rc<Gfx>, look: Look, text: String, click: Click, stays: bool) -> Result<Self> {
        let scale = unsafe { GetDpiForSystem() }.max(96) as f64 / 96.0;
        let work = win::work_area();
        let (w, h) = ((g.text_width(&text, 13.5 * scale, true) + 44.0 * scale).ceil(), (44.0 * scale).ceil());
        let at = Rect::new((work.left + work.right - w as i32) / 2, work.bottom - h as i32 - (24.0 * scale) as i32, w as u32, h as u32);
        let hwnd = win::create(CLASS, "Uni Snap", WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP, at)?;
        let t = Self { hwnd, g: g.clone(), target: g.window_target(hwnd)?, text, look, size: Area::new(0.0, 0.0, w, h), scale, click: Some(click) };
        t.paint();
        unsafe {
            // It must not get into the long capture that runs below it.
            let hidden = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok();
            if hidden || !stays {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            if !stays {
                SetTimer(Some(hwnd), 1, TIME, None);
            }
        }
        Ok(t)
    }

    /// Second: close. Third: it was clicked.
    pub fn message(&mut self, msg: u32) -> (Option<LRESULT>, bool, bool) {
        let done = Some(LRESULT(0));
        match msg {
            WM_PAINT => {
                let _ = unsafe { ValidateRect(Some(self.hwnd), None) };
                self.paint();
                (done, false, false)
            }
            WM_SETCURSOR => {
                win::set_cursor(IDC_HAND);
                (Some(LRESULT(1)), false, false)
            }
            WM_ERASEBKGND => (Some(LRESULT(1)), false, false),
            WM_TIMER => (done, true, false),
            WM_LBUTTONUP => (done, true, true),
            _ => (None, false, false),
        }
    }

    fn paint(&self) {
        let _ = gfx::frame(&self.g, &self.target, |c| {
            c.clear(self.look.colors.accent);
            let face = Face { size: 13.5 * self.scale, bold: true, align: Align::Center, rtl: self.look.rtl, wrap: false };
            c.text(&self.text, self.size, face, self.look.colors.accent_fg)
        });
    }
}
