//! Small helpers around the Windows API.
use snap_core::{pt, Point, Rect};
use std::cell::RefCell;
use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, HBRUSH, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY};
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None) }.map(Into::into).unwrap_or_default()
}

pub fn register(class: PCWSTR, proc: Proc, style: WNDCLASS_STYLES) {
    let icon = unsafe { LoadIconW(Some(instance()), PCWSTR(1 as _)) }.unwrap_or_default();
    let class = WNDCLASSW { style, lpfnWndProc: Some(proc), hInstance: instance(), hIcon: icon, hbrBackground: HBRUSH::default(), lpszClassName: class, ..Default::default() };
    unsafe { RegisterClassW(&class) };
}

pub fn create(class: PCWSTR, title: &str, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, r: Rect) -> Result<HWND> {
    unsafe { CreateWindowExW(ex, class, &HSTRING::from(title), style, r.x, r.y, r.w as i32, r.h as i32, None, None, Some(instance()), None) }
}

/// The pointer position in a mouse message. It can be negative while the mouse is captured.
pub fn point(l: LPARAM) -> Point {
    pt((l.0 & 0xffff) as i16 as f64, (l.0 >> 16 & 0xffff) as i16 as f64)
}
pub fn pressed(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}
pub fn redraw(hwnd: HWND) {
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false) };
}
pub fn set_cursor(name: PCWSTR) {
    unsafe { SetCursor(LoadCursorW(None, name).ok()) };
}
pub fn reduce_motion() -> bool {
    let mut on = TRUE;
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()) };
    !on.as_bool()
}
pub fn message_box(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), windows::core::w!("Uni Snap"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
}

/// The primary monitor without its taskbar.
pub fn work_area() -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut info) };
    info.rcWork
}

/// Asks before something is lost. Must not run while the app's state is in use.
pub fn confirm(owner: Option<HWND>, text: &str, rtl: bool) -> bool {
    let side = if rtl { MB_RTLREADING | MB_RIGHT } else { MB_OK };
    unsafe { MessageBoxW(owner, &HSTRING::from(text), windows::core::w!("Uni Snap"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND | side) == IDYES }
}

type Task = Box<dyn FnOnce()>;
thread_local! {
    static TASKS: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
}
pub const WM_TASK: u32 = WM_APP + 1;

/// Runs something after the current message. Everything that opens a menu or dialog, or destroys
/// windows, goes through here: those calls handle further messages before they return, and by then
/// the app's state must not be in use.
pub fn later(main: HWND, task: impl FnOnce() + 'static) {
    TASKS.with_borrow_mut(|t| t.push(Box::new(task)));
    let _ = unsafe { PostMessageW(Some(main), WM_TASK, WPARAM(0), LPARAM(0)) };
}
pub fn run_tasks() {
    for task in TASKS.take() {
        task();
    }
}
