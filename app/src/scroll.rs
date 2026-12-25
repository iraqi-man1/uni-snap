//! The long capture: turns the mouse wheel over the selected area and joins what comes into view.
use crate::capture;
use snap_core::stitch::{Step, Stitcher};
use snap_core::{Frame, Rect};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_SCROLLED: u32 = WM_APP + 7;
/// Rows. Longer images cause trouble in most programs.
const MOST: u32 = 30_000;

fn wheel(turns: i32) {
    let mi = MOUSEINPUT { mouseData: (turns * WHEEL_DELTA as i32) as u32, dwFlags: MOUSEEVENTF_WHEEL, ..Default::default() };
    unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32) };
}

/// The area once it no longer changes: many programs scroll with an animation.
fn settled(area: Rect) -> Result<Frame, String> {
    let start = Instant::now();
    sleep(Duration::from_millis(90));
    let mut last = capture::grab(area)?;
    loop {
        sleep(Duration::from_millis(70));
        let now = capture::grab(area)?;
        if now == last || start.elapsed() > Duration::from_millis(1500) {
            return Ok(now);
        }
        last = now;
    }
}

fn run(area: Rect, scale: f64) -> Result<(Frame, bool), String> {
    let stop = || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0;
    stop(); // forget an earlier press
    let _ = unsafe { SetCursorPos(area.x + area.w as i32 / 2, area.y + area.h as i32 / 2) };
    sleep(Duration::from_millis(200));
    let first = settled(area)?;
    let mut page = Stitcher::new(first, (24.0 * scale).min(area.w as f64 / 4.0) as u32);
    let (mut turns, mut moved, mut still) = (2, false, 0);
    while page.height() < MOST && !stop() {
        wheel(-turns);
        match page.add(&settled(area)?) {
            Step::Moved(_) => (moved, still) = (true, 0),
            // Some pages load more when their end is reached.
            Step::Same if still < 1 => {
                still += 1;
                sleep(Duration::from_millis(400));
            }
            Step::Same => break,
            // Too far at once: back, and on in smaller steps.
            Step::Lost if turns > 1 => {
                wheel(turns);
                settled(area)?;
                turns = 1;
            }
            Step::Lost => break,
        }
    }
    Ok((page.finish(), moved))
}

/// Works on its own thread. The result is the image and whether the page moved at all.
pub fn start(main: HWND, area: Rect, scale: f64) {
    let main = main.0 as isize;
    std::thread::spawn(move || {
        let l = Box::into_raw(Box::new(run(area, scale)));
        if unsafe { PostMessageW(Some(HWND(main as _)), WM_SCROLLED, WPARAM(0), LPARAM(l as isize)) }.is_err() {
            drop(unsafe { Box::from_raw(l) });
        }
    });
}

pub fn received(l: LPARAM) -> Result<(Frame, bool), String> {
    *unsafe { Box::from_raw(l.0 as *mut Result<(Frame, bool), String>) }
}
