//! Reads the screen. Every monitor is copied at its own physical resolution.
use snap_core::{Frame, Rect};
use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::Foundation::HWND;

pub struct Screens {
    /// Monitor rectangles on the virtual desktop. Coordinates can be negative.
    pub monitors: Vec<Rect>,
    /// The monitor that holds the pointer.
    pub active: usize,
}

/// Without this Windows would report scaled coordinates to this thread and stretch the capture.
fn use_physical_pixels() {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn screens() -> Result<Screens, String> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
        let (r, out) = unsafe { (*r, &mut *(out.0 as *mut Vec<Rect>)) };
        out.push(Rect::new(r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32));
        true.into()
    }
    use_physical_pixels();
    let mut monitors: Vec<Rect> = Vec::new();
    let ok = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut monitors as *mut _ as isize)) };
    if !ok.as_bool() || monitors.is_empty() {
        return Err("no monitors found".into());
    }
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    let active = snap_core::monitor_at(&monitors, p.x, p.y).unwrap_or(0);
    Ok(Screens { monitors, active })
}

/// What the user sees as windows, front first, without their invisible borders. The desktop itself
/// comes last, so a click on it selects the whole monitor.
pub fn windows() -> Vec<Rect> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<Rect>) };
        unsafe {
            let style = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || style.contains(WS_EX_TRANSPARENT) {
                return true.into();
            }
            // Windows on another virtual desktop, and sleeping store apps.
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            let mut r = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                let _ = GetWindowRect(h, &mut r);
            }
            if cloaked == 0 && r.right - r.left >= 24 && r.bottom - r.top >= 24 {
                out.push(Rect::new(r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32));
            }
        }
        true.into()
    }
    use_physical_pixels();
    let mut found: Vec<Rect> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found
}

/// Copies a virtual-desktop rectangle, pixel for pixel.
pub fn grab(r: Rect) -> Result<Frame, String> {
    use_physical_pixels();
    let len = r.w as usize * r.h as usize * 4;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: r.w as i32,
            biHeight: -(r.h as i32), // negative: the first row is the top one
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let fail = |what: &str| format!("{what}: {}", windows::core::Error::from_thread());
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(fail("GetDC"));
        }
        let mem = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let result = match CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Err(e) => Err(format!("CreateDIBSection: {e}")),
            Ok(bitmap) => {
                let old = SelectObject(mem, bitmap.into());
                let copied = BitBlt(mem, 0, 0, r.w as i32, r.h as i32, Some(screen), r.x, r.y, SRCCOPY)
                    .map_err(|e| format!("BitBlt: {e}"))
                    .map(|()| {
                        let _ = GdiFlush();
                        std::slice::from_raw_parts(bits as *const u8, len).to_vec()
                    });
                SelectObject(mem, old);
                let _ = DeleteObject(bitmap.into());
                copied
            }
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        result.and_then(|data| Frame::from_bgra(r.w, r.h, data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grabs_every_monitor_at_full_size() {
        let s = screens().unwrap();
        assert!(s.active < s.monitors.len());
        for m in s.monitors {
            let f = grab(m).unwrap();
            assert_eq!((f.width, f.height), (m.w, m.h));
            assert_eq!(f.rgba.len(), m.w as usize * m.h as usize * 4);
        }
    }
}
