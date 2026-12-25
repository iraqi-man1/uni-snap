//! A finished image kept on screen, on top of all windows. Drag it to move it; Esc, a double click
//! or its cross closes it.
use crate::gfx::{self, Canvas, Gfx, Icon, IconOf};
use crate::theme::ON_SCREEN;
use crate::win;
use snap_core::objects::Area;
use snap_core::{Frame, Point, Rect};
use std::rc::Rc;
use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("UniSnapPin");

pub struct Pin {
    pub hwnd: HWND,
    g: Rc<Gfx>,
    image: Frame,
    target: Option<(ID2D1HwndRenderTarget, ID2D1Bitmap)>,
    hover: bool,
    /// Where the mouse holds the image while it is dragged.
    held: Option<Point>,
}

impl Pin {
    /// `at` is where the image was on the screen.
    pub fn open(g: &Rc<Gfx>, image: Frame, at: Rect) -> Result<Self> {
        let hwnd = win::create(CLASS, "Uni Snap", WS_EX_TOPMOST | WS_EX_TOOLWINDOW, WS_POPUP, at)?;
        let mut p = Self { hwnd, g: g.clone(), image, target: None, hover: false, held: None };
        p.paint();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Ok(p)
    }

    pub fn close(self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }

    fn scale(&self) -> f64 {
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f64 / 96.0
    }
    fn size(&self) -> Area {
        Area::new(0.0, 0.0, self.image.width as f64, self.image.height as f64)
    }
    fn cross(&self) -> Area {
        let side = (24.0 * self.scale()).min(self.size().w).min(self.size().h);
        Area::new(self.size().w - side, 0.0, side, side)
    }

    /// The second value asks to close the pin.
    pub fn message(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> (Option<LRESULT>, bool) {
        let done = (Some(LRESULT(0)), false);
        match msg {
            WM_ERASEBKGND => return (Some(LRESULT(1)), false),
            WM_DPICHANGED => return done, // an image keeps its pixels on every monitor
            WM_PAINT => {
                let _ = unsafe { ValidateRect(Some(self.hwnd), None) };
                self.paint();
            }
            WM_SETCURSOR => win::set_cursor(IDC_SIZEALL),
            WM_MOUSEMOVE if !self.hover => {
                self.hover = true;
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut track) };
                win::redraw(self.hwnd);
            }
            WM_MOUSELEAVE => {
                self.hover = false;
                win::redraw(self.hwnd);
            }
            WM_LBUTTONDOWN if self.cross().contains(win::point(lp)) => return (Some(LRESULT(0)), true),
            WM_LBUTTONDOWN => {
                self.held = Some(win::point(lp));
                unsafe {
                    SetCapture(self.hwnd);
                    let _ = SetForegroundWindow(self.hwnd);
                    let _ = SetFocus(Some(self.hwnd));
                }
            }
            WM_MOUSEMOVE if self.held.is_some() => {
                let (mut at, grip) = (POINT::default(), self.held.unwrap_or_default());
                unsafe {
                    let _ = GetCursorPos(&mut at);
                    let (x, y) = (at.x - grip.x as i32, at.y - grip.y as i32);
                    let _ = SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            WM_LBUTTONUP => {
                self.held = None;
                let _ = unsafe { ReleaseCapture() };
            }
            WM_LBUTTONDBLCLK | WM_CLOSE => return (Some(LRESULT(0)), true),
            WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => return (Some(LRESULT(0)), true),
            _ => return (None, false),
        }
        done
    }

    fn paint(&mut self) {
        for _ in 0..2 {
            if self.try_paint().is_ok() {
                return;
            }
            self.target = None;
        }
    }

    fn try_paint(&mut self) -> Result<()> {
        let g = self.g.clone();
        if self.target.is_none() {
            let target = g.window_target(self.hwnd)?;
            let base = target.cast()?;
            let image = Canvas::new(&g, &base).image(self.image.width, self.image.height, &self.image.rgba)?;
            self.target = Some((target, image));
        }
        let (target, image) = self.target.clone().expect("made above");
        let s = self.scale();
        gfx::frame(&g, &target, |c| {
            c.draw_image(&image, self.size());
            if self.hover {
                c.border(self.size(), ON_SCREEN, 1.0, s.round())?;
                c.fill(self.cross(), 0, 0.7)?;
                c.icon(Icon::Item(IconOf::Cancel), self.cross().center(), 16.0 * s, 0xffffff, 1.0)?;
            }
            Ok(())
        })
    }
}
