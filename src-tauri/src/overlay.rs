//! One borderless window per monitor shows the frozen image. The windows are made once and kept
//! hidden, so a capture opens fast. They are transparent, and each page clears itself before its
//! window hides, so an old image never flashes on the next capture.
use crate::{capture, export};
use snap_core::{Frame, Rect};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE};

const PREFIX: &str = "overlay-";
/// If no page has drawn by then, something is broken: give the screen back.
const READY_TIMEOUT: Duration = Duration::from_secs(5);
/// Pages normally answer in two frames. A stuck page must not keep its window on screen.
const CLEAR_TIMEOUT: Duration = Duration::from_millis(500);

struct Session {
    id: u32,
    monitors: Vec<Rect>,
    frames: Vec<Arc<Frame>>,
    active: usize,
    shown: bool,
    /// The save dialog is open, so the hotkey must not end the capture.
    busy: bool,
    /// The selected area with its annotations drawn in, sent by the page just before copy or save.
    annotated: Option<Frame>,
}

#[derive(Default)]
pub struct Overlay {
    session: Mutex<Option<Session>>,
    /// Held while a capture starts, so two quick presses cannot start two.
    starting: Mutex<()>,
    next_id: AtomicU32,
}

impl Overlay {
    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn frame(&self, id: u32, index: usize) -> Result<Arc<Frame>, String> {
        let s = self.lock();
        let s = s.as_ref().filter(|s| s.id == id).ok_or("this capture has ended")?;
        s.frames.get(index).cloned().ok_or_else(|| "unknown monitor".into())
    }

    /// The image to export: the annotated one the page sent, or an exact crop of the original.
    fn image(&self, id: u32, index: usize, rect: Rect, annotated: bool) -> Result<Frame, String> {
        if !annotated {
            return self.frame(id, index)?.crop(rect);
        }
        let image = self.lock().as_mut().filter(|s| s.id == id).and_then(|s| s.annotated.take());
        image.filter(|f| (f.width, f.height) == (rect.w, rect.h)).ok_or_else(|| "the annotated image is missing".into())
    }

    fn set_busy(&self, id: u32, busy: bool) {
        if let Some(s) = self.lock().as_mut().filter(|s| s.id == id) {
            s.busy = busy;
        }
    }
}

#[derive(Clone, serde::Serialize)]
pub struct Start {
    session: u32,
    width: u32,
    height: u32,
}

fn index_of(window: &WebviewWindow) -> Result<usize, String> {
    window.label().strip_prefix(PREFIX).and_then(|n| n.parse().ok()).ok_or_else(|| "not an overlay".into())
}

fn window_for(app: &AppHandle, index: usize) -> tauri::Result<WebviewWindow> {
    let label = format!("{PREFIX}{index}");
    if let Some(w) = app.get_webview_window(&label) {
        return Ok(w);
    }
    // One page also looks for updates, if the user turned that on.
    let page = if index == 0 { "index.html?view=overlay&main" } else { "index.html?view=overlay" };
    let w = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(page.into()))
        .title("Uni Snap")
        .visible(false)
        .focused(false)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(true)
        .build()?;
    // No rounded corners and no fade: the frozen image must cover the screen exactly, at once.
    let hwnd = w.hwnd()?;
    unsafe {
        let corners = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as _, 4);
        let no_fade = windows::core::BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &no_fade as *const _ as _, 4);
    }
    Ok(w)
}

/// Covers a monitor exactly. The first call can move the window to a monitor with another scale,
/// and Windows then rescales it; the second call restores the exact size.
fn cover(w: &WebviewWindow, r: Rect) -> tauri::Result<()> {
    let hwnd = w.hwnd()?;
    for _ in 0..2 {
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), r.x, r.y, r.w as i32, r.h as i32, SWP_NOACTIVATE) };
    }
    Ok(())
}

/// Call this whenever an overlay window was moved or resized. A hidden window learns about a new
/// display scale only when it is shown, and is then moved and resized for it. During a capture
/// that would shift the frozen image, so the window goes straight back.
pub fn hold_in_place(app: &AppHandle, label: &str) {
    let Some(w) = app.get_webview_window(label) else { return };
    let Ok(index) = index_of(&w) else { return };
    let Some(want) = app.state::<Overlay>().lock().as_ref().and_then(|s| s.monitors.get(index).copied()) else { return };
    let Ok(hwnd) = w.hwnd() else { return };
    let mut r = RECT::default();
    let known = unsafe { GetWindowRect(hwnd, &mut r) }.is_ok();
    let edges = (want.x, want.y, want.x + want.w as i32, want.y + want.h as i32);
    if known && (r.left, r.top, r.right, r.bottom) != edges {
        let _ = cover(&w, want);
    }
}

/// Makes the hidden windows ahead of the first capture.
pub fn prepare(app: &AppHandle) {
    let Ok(screens) = capture::screens() else { return };
    for (i, m) in screens.monitors.iter().enumerate() {
        if let Ok(w) = window_for(app, i) {
            let _ = cover(&w, *m);
        }
    }
}

/// The hotkey: starts a capture, or ends the one on screen. Ending it is also the way out if an
/// overlay ever stops responding. Must not run on the main thread.
pub fn toggle(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Overlay>();
    let Ok(_starting) = state.starting.try_lock() else { return Ok(()) };
    let current = state.lock().as_ref().map(|s| (s.id, s.busy));
    match current {
        Some((_, true)) => Ok(()),
        Some((id, false)) => {
            end(app, id);
            Ok(())
        }
        None => start(app, &state),
    }
}

fn start(app: &AppHandle, state: &Overlay) -> Result<(), String> {
    let screens = capture::screens()?;
    let frames = screens.monitors.iter().map(|m| capture::grab(*m).map(Arc::new)).collect::<Result<Vec<_>, _>>()?;
    let id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let sizes: Vec<_> = frames.iter().map(|f| (f.width, f.height)).collect();
    *state.lock() = Some(Session { id, monitors: screens.monitors.clone(), frames, active: screens.active, shown: false, busy: false, annotated: None });

    for (i, (monitor, (width, height))) in screens.monitors.iter().zip(sizes).enumerate() {
        let opened = window_for(app, i).and_then(|w| {
            cover(&w, *monitor)?;
            // A page that is still loading misses this and asks with `overlay_current` instead.
            w.emit_to(w.label(), "capture:start", Start { session: id, width, height })
        });
        if let Err(e) = opened {
            end(app, id);
            return Err(e.to_string());
        }
    }

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(READY_TIMEOUT);
        let stuck = app.state::<Overlay>().lock().as_ref().is_some_and(|s| s.id == id && !s.shown);
        if stuck {
            end(&app, id);
        }
    });
    Ok(())
}

/// Ends a capture and drops its images.
fn end(app: &AppHandle, id: u32) {
    if app.state::<Overlay>().lock().take_if(|s| s.id == id).is_none() {
        return;
    }
    let _ = app.emit("capture:end", id);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(CLEAR_TIMEOUT);
        if app.state::<Overlay>().lock().is_none() {
            for (label, w) in app.webview_windows() {
                if label.starts_with(PREFIX) {
                    let _ = w.hide();
                }
            }
        }
    });
}

#[tauri::command]
pub async fn overlay_current(window: WebviewWindow, state: State<'_, Overlay>) -> Result<Option<Start>, String> {
    let index = index_of(&window)?;
    let s = state.lock();
    Ok(s.as_ref().and_then(|s| {
        s.frames.get(index).map(|f| Start { session: s.id, width: f.width, height: f.height })
    }))
}

/// The raw RGBA rows, sent as bytes (not JSON).
#[tauri::command]
pub async fn overlay_frame(window: WebviewWindow, state: State<'_, Overlay>, session: u32) -> Result<Response, String> {
    let frame = state.frame(session, index_of(&window)?)?;
    Ok(Response::new(frame.rgba.clone()))
}

/// The page has drawn its frozen image, so its window can appear.
#[tauri::command]
pub async fn overlay_ready(window: WebviewWindow, state: State<'_, Overlay>, session: u32) -> Result<(), String> {
    let index = index_of(&window)?;
    let focus = {
        let mut s = state.lock();
        let Some(s) = s.as_mut().filter(|s| s.id == session) else { return Ok(()) };
        s.shown = true;
        s.active == index
    };
    window.show().map_err(|e| e.to_string())?;
    hold_in_place(window.app_handle(), window.label());
    if focus {
        window.set_focus().map_err(|e| e.to_string())?;
        let view: &tauri::Webview = window.as_ref();
        view.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The page is blank again, so its window can hide.
#[tauri::command]
pub async fn overlay_cleared(window: WebviewWindow, state: State<'_, Overlay>, session: u32) -> Result<(), String> {
    let superseded = state.lock().as_ref().is_some_and(|s| s.id != session);
    if superseded {
        return Ok(());
    }
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_cancel(app: AppHandle, session: u32) {
    end(&app, session);
}

/// Receives the annotated image as raw bytes, with its size in the headers.
#[tauri::command]
pub async fn overlay_image(state: State<'_, Overlay>, request: Request<'_>) -> Result<(), String> {
    let number = |name: &str| -> Result<u32, String> {
        let value = request.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
        value.ok_or_else(|| format!("missing {name}"))
    };
    let InvokeBody::Raw(bytes) = request.body() else { return Err("expected bytes".into()) };
    let image = Frame::from_rgba(number("width")?, number("height")?, bytes.clone())?;
    let session = number("session")?;
    let mut s = state.lock();
    s.as_mut().filter(|s| s.id == session).ok_or("this capture has ended")?.annotated = Some(image);
    Ok(())
}

#[tauri::command]
pub async fn capture_copy(
    app: AppHandle, window: WebviewWindow, state: State<'_, Overlay>, session: u32, rect: Rect, annotated: bool,
) -> Result<(), String> {
    export::copy(state.image(session, index_of(&window)?, rect, annotated)?)?;
    end(&app, session);
    Ok(())
}

/// Asks where to save, then writes the PNG. Returns false if the user closed the dialog; the
/// capture then stays open.
#[tauri::command]
pub async fn capture_save(
    app: AppHandle, window: WebviewWindow, state: State<'_, Overlay>, session: u32, rect: Rect, annotated: bool, name: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let image = state.image(session, index_of(&window)?, rect, annotated)?;
    state.set_busy(session, true);
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .set_file_name(name)
        .add_filter("PNG", &["png"])
        .blocking_save_file();
    state.set_busy(session, false);
    let Some(picked) = picked else { return Ok(false) };
    export::save_png(&image, &picked.into_path().map_err(|e| e.to_string())?)?;
    end(&app, session);
    Ok(true)
}
