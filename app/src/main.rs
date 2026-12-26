//! Uni Snap: freeze the screen, select an area, annotate it, copy or save it. Written in Rust with
//! the drawing and text functions of Windows itself. Logic that needs no Windows is in `snap-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(unused))]

mod autostart;
mod capture;
mod draw;
mod export;
mod gfx;
mod guide;
mod ocr;
mod overlay;
mod pin;
mod scroll;
mod settings;
mod store;
mod theme;
mod toast;
mod tray;
mod update;
mod win;

use guide::{Ask, Export, GuideWindow};
use overlay::{Action, Look, Pending, Saved, Session};
use settings::{Facts, Settings, Wish};
use snap_core::config::key_code;
use snap_core::guide::{Guide, Source};
use snap_core::{strings, Config, Frame, Lang, Rect, Theme};
use toast::Click;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MAIN_CLASS: PCWSTR = w!("UniSnapMain");
const HOTKEY_ID: i32 = 1;
const UPDATE_TIMER: usize = 1;
/// A second start asks the running app to show its settings.
const WM_SHOW_SETTINGS: u32 = WM_APP + 4;
/// Time for the tray menu to fade out, so it is not part of the screenshot.
const WM_SHOW_GUIDE: u32 = WM_APP + 5;
const MENU_FADE: Duration = Duration::from_millis(250);

struct App {
    main: HWND,
    gfx: Rc<gfx::Gfx>,
    config: Config,
    session: Option<Session>,
    pins: Vec<pin::Pin>,
    guide: Guide,
    guide_window: Option<GuideWindow>,
    toast: Option<toast::Toast>,
    /// A long capture runs.
    scrolling: bool,
    settings: Option<Settings>,
    hotkey_on: bool,
    autostart: bool,
    update: update::State,
    taskbar_created: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Uses the app's state. None while it is already in use further up: Windows can send a message in
/// the middle of another one, and such a message gets the default treatment.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

impl App {
    fn look(&self) -> Look {
        Look { colors: theme::palette(self.config.theme), strings: strings::of(self.config.lang), rtl: self.config.lang == Lang::Ar }
    }

    /// Runs `f` with the settings window, if it is open.
    fn settings<R>(&mut self, f: impl FnOnce(&mut Settings, &Facts) -> R) -> Option<R> {
        let mut s = self.settings.take()?;
        let facts = Facts { config: &self.config, look: self.look(), hotkey_on: self.hotkey_on, autostart: self.autostart, update: &self.update };
        let r = f(&mut s, &facts);
        self.settings = Some(s);
        Some(r)
    }

    fn refresh_settings(&mut self) {
        self.settings(|s, facts| s.arrange(facts, false));
    }

    /// Fails when another program (or Windows) already owns the keys.
    fn register_hotkey(&mut self) -> bool {
        self.pause_hotkey();
        let keys = &self.config.hotkey;
        let mut mods = MOD_NOREPEAT;
        for (name, m) in [("Ctrl+", MOD_CONTROL), ("Alt+", MOD_ALT), ("Shift+", MOD_SHIFT)] {
            if keys.contains(name) {
                mods |= m;
            }
        }
        let code = key_code(keys).unwrap_or(0);
        self.hotkey_on = unsafe { RegisterHotKey(Some(self.main), HOTKEY_ID, mods, code as u32) }.is_ok();
        self.hotkey_on
    }

    fn pause_hotkey(&mut self) {
        let _ = unsafe { UnregisterHotKey(Some(self.main), HOTKEY_ID) };
        self.hotkey_on = false;
    }

    fn open_settings(&mut self) {
        if let Some(s) = &self.settings {
            unsafe {
                let _ = ShowWindow(s.hwnd, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(s.hwnd);
            }
            return;
        }
        self.autostart = autostart::is_on();
        let facts = Facts { config: &self.config, look: self.look(), hotkey_on: self.hotkey_on, autostart: self.autostart, update: &self.update };
        self.settings = Settings::open(&self.gfx, &facts).ok();
        self.settings(|s, facts| s.show(facts));
    }

    /// The hotkey starts a capture, or ends the one on screen.
    fn toggle_capture(&mut self) {
        self.capture(false);
    }

    /// `again` selects the last area at once.
    fn capture(&mut self, again: bool) {
        if self.scrolling {
            return;
        }
        if self.toast.is_some() {
            // The message about the last capture must not be part of this one.
            self.close_toast();
            win::later(self.main, move || {
                let _ = unsafe { DwmFlush() };
                with(|a| a.capture(again));
            });
            return;
        }
        match &mut self.session {
            Some(s) if s.busy => {}
            Some(s) => {
                if let Some(action) = s.request(0, Pending::Close) {
                    self.act(action);
                }
            }
            None => match Session::start(&self.gfx, self.look(), self.config.styles, self.config.last_area, again, self.guide.last_step()) {
                Ok(mut s) => {
                    s.confirm = self.config.confirm;
                    s.show_saved(Saved { count: self.guide.shots.len(), thumbs: self.guide.shots.iter().map(|s| s.thumb.clone()).collect() });
                    self.session = Some(s);
                }
                Err(e) => {
                    let text = format!("{}\n\n{e}", self.look().strings.capture_failed);
                    win::later(self.main, move || win::message_box(&text));
                }
            },
        }
    }

    fn act(&mut self, action: Action) {
        let Some(session) = &mut self.session else { return };
        let styles = session.styles().unwrap_or_default();
        if styles != self.config.styles {
            self.config.styles = styles;
            store::save(&self.config);
        }
        if action == Action::Cancel || action == Action::OpenGuide {
            self.end_capture();
            if action == Action::OpenGuide {
                win::later(self.main, || {
                    with(App::open_guide);
                });
            }
            return;
        }
        let Some((hwnd, frame, area, list)) = session.result() else { return };
        let selected = session.selected();
        if selected != self.config.last_area {
            self.config.last_area = selected;
            store::save(&self.config);
        }
        if action == Action::Long {
            let (Some(l), scale) = (selected, session.scale()) else { return };
            let at = Rect { x: l.monitor.x + area.x, y: l.monitor.y + area.y, ..area };
            self.end_capture();
            self.scrolling = true;
            win::later(self.main, move || {
                with(|app| {
                    app.tell(app.look().strings.long_running.into(), Click::Nothing, true);
                    scroll::start(app.main, at, scale);
                });
            });
            return;
        }
        let image = draw::flatten(&self.gfx, &frame, area, &list);
        if action == Action::Read {
            // The finished image: what is covered or pixelated is not read either.
            if let Ok(image) = image {
                ocr::start(self.main, image);
            }
            return self.end_capture();
        }
        if action == Action::Guide {
            let (editing, scale) = (session.editing, session.scale());
            let added = image.and_then(|image| {
                let source = Source { frame: frame.to_png()?, area, objects: list, scale };
                match editing.and_then(|id| self.guide.position(id)) {
                    Some(i) => {
                        let s = &mut self.guide.shots[i];
                        (s.image, s.width, s.height, s.source) = (Rc::new(image.to_png()?), image.width, image.height, source);
                        s.thumb = Rc::new(image.shrunk(snap_core::guide::THUMB));
                        self.guide.unsaved = true;
                        Ok((i + 1, self.look().strings.guide_changed))
                    }
                    None => Ok((self.guide.add(&image, source)?, self.look().strings.guide_added)),
                }
            });
            let Ok((n, text)) = added else { return self.fail_save() };
            self.end_capture();
            self.recount();
            if let Some(w) = &mut self.guide_window {
                w.select(n - 1, &self.guide);
            }
            let keys = snap_core::config::hotkey_labels(&self.config.hotkey).join("+");
            let text = text.replace("{v}", &n.to_string()).replace("{k}", &keys);
            win::later(self.main, move || {
                with(|app| {
                    // With the guide in view there is nothing to tell.
                    if app.guide_window.is_none() {
                        app.tell(text, Click::OpenGuide, false);
                    }
                });
            });
            return;
        }
        if action == Action::Copy {
            match image.and_then(export::copy) {
                Ok(()) => self.end_capture(),
                Err(_) => {
                    let text = self.look().strings.copy_failed;
                    self.session.iter_mut().for_each(|s| s.fail(text));
                }
            }
            return;
        }
        if action == Action::QuickSave {
            let folder = store::quick_folder(&self.config);
            let done = image.and_then(|image| {
                std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let name = snap_core::name::free_name(&file_name(), |n| folder.join(n).exists());
                export::save_png(&image, &folder.join(name))
            });
            match done {
                Ok(()) => self.end_capture(),
                Err(_) => self.fail_save(),
            }
            return;
        }
        if action == Action::Pin {
            let at = selected.map_or(area, |l| Rect { x: l.monitor.x + area.x, y: l.monitor.y + area.y, ..area });
            let Ok(image) = image else { return self.fail_save() };
            self.end_capture();
            // After the capture has closed: that brings the previous window to the front again.
            win::later(self.main, move || {
                with(|app| app.pins.extend(pin::Pin::open(&app.gfx, image, at).ok()));
            });
            return;
        }
        session.busy = true;
        win::later(self.main, move || {
            // The dialog handles messages while it is open, so the app's state is not in use here.
            let saved = image.and_then(|image| match ask_for_file(Some(hwnd), &file_name(), COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") }, w!("png"))? {
                Some(path) => export::save_png(&image, &path).map(|()| true),
                None => Ok(false),
            });
            with(|app| {
                let text = app.look().strings.save_failed;
                match saved {
                    Ok(true) => app.end_capture(),
                    Ok(false) => app.session.iter_mut().for_each(|s| s.busy = false),
                    Err(_) => app.session.iter_mut().for_each(|s| {
                        s.busy = false;
                        s.fail(text);
                    }),
                }
            });
        });
    }

    fn tell(&mut self, text: String, click: Click, stays: bool) {
        self.close_toast();
        self.toast = toast::Toast::open(&self.gfx, self.look(), text, click, stays).ok();
    }

    fn text_read(&mut self, r: ocr::Reading) {
        let t = self.look().strings;
        let text = r.text.trim();
        let message = if !r.any {
            t.read_missing.into()
        } else if text.is_empty() {
            t.read_none.into()
        } else if export::copy_text(text.into()).is_err() {
            t.copy_failed.into()
        } else if !r.arabic && self.config.lang == Lang::Ar {
            t.read_no_arabic.into()
        } else {
            t.read_done.replace("{v}", &text.chars().count().to_string())
        };
        self.tell(message, Click::Nothing, false);
    }

    fn scrolled(&mut self, result: Result<(Frame, bool), String>) {
        self.scrolling = false;
        let t = self.look().strings;
        let Ok((image, moved)) = result else { return self.tell(t.capture_failed.into(), Click::Nothing, false) };
        let size = format!("{} × {}", image.width, image.height);
        match export::copy(image.clone()) {
            Ok(()) if moved => self.tell(t.long_done.replace("{v}", &size), Click::Save(image), false),
            Ok(()) => self.tell(t.long_still.into(), Click::Nothing, false),
            Err(_) => self.tell(t.copy_failed.into(), Click::Save(image), false),
        }
    }

    fn close_toast(&mut self) {
        if let Some(t) = self.toast.take() {
            win::later(self.main, move || unsafe {
                let _ = DestroyWindow(t.hwnd);
            });
        }
    }

    /// Counts the step numbers of the guide again and shows the result.
    fn recount(&mut self) {
        let changed = self.guide.renumber();
        guide::redo_images(&self.gfx, &mut self.guide, &changed);
        if let Some(w) = &mut self.guide_window {
            w.arrange(&self.guide);
        }
    }

    fn open_guide(&mut self) {
        if let Some(w) = &self.guide_window {
            unsafe {
                let _ = ShowWindow(w.hwnd, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(w.hwnd);
            }
            return;
        }
        self.guide_window = GuideWindow::open(&self.gfx, self.look(), &self.guide).ok();
    }

    fn guide_ask(&mut self, ask: Ask) {
        let look = self.look();
        let Some(owner) = self.guide_window.as_ref().map(|w| w.hwnd) else { return };
        match ask {
            // The captures stay: the tray menu opens the guide again.
            Ask::Close => {
                if let Some(w) = self.guide_window.take() {
                    win::later(self.main, move || w.close());
                }
            }
            Ask::Reordered => self.recount(),
            Ask::Auto => {
                self.config.auto_number = self.guide.auto;
                store::save(&self.config);
                self.recount();
            }
            Ask::Delete(id) => {
                let ask = self.config.confirm;
                win::later(self.main, move || {
                    if ask && !win::confirm(Some(owner), look.strings.ask_shot, look.rtl) {
                        return;
                    }
                    with(|a| {
                        let Some(i) = a.guide.position(id) else { return };
                        a.guide.shots.remove(i);
                        a.guide.unsaved = !a.guide.shots.is_empty();
                        if let Some(w) = &mut a.guide_window {
                            w.arrange(&a.guide);
                            w.fill(&a.guide);
                        }
                        a.recount();
                    });
                });
            }
            Ask::Edit(id) if self.session.is_none() => {
                let Some(i) = self.guide.position(id) else { return };
                let source = self.guide.shots[i].source.clone();
                match Session::reopen(&self.gfx, look, self.config.styles, id, &source, self.guide.last_step()) {
                    Ok(Some(mut s)) => {
                        s.confirm = self.config.confirm;
                        self.session = Some(s);
                    }
                    _ => self.guide_message(look.strings.guide_no_edit),
                }
            }
            Ask::Edit(_) => {}
            Ask::Clear => win::later(self.main, move || {
                if with(|a| a.guide.unsaved) != Some(true) || win::confirm(Some(owner), look.strings.guide_lost, look.rtl) {
                    with(|a| {
                        a.guide = Guide::default();
                        a.guide.auto = a.config.auto_number;
                        if let Some(w) = &mut a.guide_window {
                            w.fill(&a.guide);
                            w.arrange(&a.guide);
                        }
                    });
                }
            }),
            Ask::Export(kind) => {
                win::set_cursor(IDC_WAIT);
                let made = guide::export(&self.gfx, &self.guide, kind, self.config.lang, look.strings);
                win::set_cursor(IDC_ARROW);
                let data = match made {
                    Ok(d) => d,
                    Err(text) => return self.guide_message(text),
                };
                let title = snap_core::name::safe_name(&self.guide.title);
                win::later(self.main, move || {
                    let (name, pattern, ending) = match kind {
                        Export::Pdf => (w!("PDF"), w!("*.pdf"), w!("pdf")),
                        Export::Html => (w!("HTML"), w!("*.html"), w!("html")),
                        Export::Png => (w!("PNG"), w!("*.png"), w!("png")),
                    };
                    let saved = match ask_for_file(Some(owner), &title, COMDLG_FILTERSPEC { pszName: name, pszSpec: pattern }, ending) {
                        Ok(Some(path)) => std::fs::write(path, data).map(|()| true).map_err(|e| e.to_string()),
                        Ok(None) => Ok(false),
                        Err(e) => Err(e),
                    };
                    with(|a| match saved {
                        Ok(done) => a.guide.unsaved &= !done,
                        Err(_) => a.guide_message(look.strings.save_failed),
                    });
                });
            }
        }
    }

    fn guide_message(&mut self, text: &'static str) {
        if let Some(w) = &mut self.guide_window {
            w.message = Some(text);
            win::redraw(w.hwnd);
        }
    }

    fn fail_save(&mut self) {
        let text = self.look().strings.save_failed;
        self.session.iter_mut().for_each(|s| s.fail(text));
    }

    fn end_capture(&mut self) {
        if let Some(s) = self.session.take() {
            win::later(self.main, move || s.close());
        }
    }

    fn wish(&mut self, wish: Wish) {
        match wish {
            Wish::Close => {
                if let Some(s) = self.settings.take() {
                    win::later(self.main, move || unsafe {
                        let _ = DestroyWindow(s.hwnd);
                    });
                }
                if !self.hotkey_on {
                    self.register_hotkey();
                }
                return;
            }
            Wish::PauseHotkey => self.pause_hotkey(),
            Wish::ResumeHotkey => {
                self.register_hotkey();
            }
            Wish::Hotkey(keys) => {
                let old = std::mem::replace(&mut self.config.hotkey, keys.clone());
                if self.register_hotkey() {
                    self.settings(|s, _| s.solved());
                } else {
                    // The old hotkey stays, so there is always a way in.
                    self.config.hotkey = old;
                    self.register_hotkey();
                    self.settings(|s, _| s.taken(&keys));
                }
            }
            Wish::Lang(l) => {
                self.config.lang = l;
                self.restyle_guide();
            }
            Wish::Theme(t) => {
                self.config.theme = t;
                self.restyle_guide();
            }
            Wish::Autostart(on) => {
                autostart::set(on);
                self.config.autostart_decided = true;
                self.autostart = autostart::is_on();
            }
            Wish::ChooseFolder => {
                let Some(owner) = self.settings.as_ref().map(|s| s.hwnd) else { return };
                win::later(self.main, move || {
                    if let Ok(Some(folder)) = ask_for_folder(owner) {
                        with(|app| {
                            app.config.save_folder = folder.display().to_string();
                            store::save(&app.config);
                            app.refresh_settings();
                        });
                    }
                });
                return;
            }
            Wish::Confirm(on) => self.config.confirm = on,
            Wish::AutoUpdate(on) => {
                self.config.auto_update = on;
                self.plan_updates();
            }
            Wish::CheckUpdates => self.check_updates(),
            Wish::InstallUpdate => {
                if self.guide.unsaved {
                    let (look, main) = (self.look(), self.main);
                    win::later(main, move || {
                        if win::confirm(None, look.strings.guide_lost, look.rtl) {
                            with(|a| {
                                a.guide.unsaved = false;
                                a.wish(Wish::InstallUpdate);
                            });
                        }
                    });
                    return;
                }
                if let update::State::Available(r) = std::mem::replace(&mut self.update, update::State::Downloading) {
                    update::start_install(self.main, *r);
                }
            }
        }
        store::save(&self.config);
        self.refresh_settings();
    }

    fn restyle_guide(&mut self) {
        let look = self.look();
        if let Some(w) = &mut self.guide_window {
            w.restyle(look, &self.guide);
        }
    }

    fn check_updates(&mut self) {
        self.update = update::State::Checking;
        self.config.update_checked = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        update::check(self.main);
    }

    /// Without the user's permission there is not even a timer.
    fn plan_updates(&mut self) {
        unsafe {
            if self.config.auto_update {
                SetTimer(Some(self.main), UPDATE_TIMER, 60 * 1000, None);
            } else {
                let _ = KillTimer(Some(self.main), UPDATE_TIMER);
            }
        }
    }

    fn update_timer(&mut self) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let idle = !matches!(self.update, update::State::Checking | update::State::Downloading | update::State::Installing);
        if idle && now.abs_diff(self.config.update_checked) >= update::SIX_HOURS {
            self.check_updates();
            store::save(&self.config);
        }
        unsafe { SetTimer(Some(self.main), UPDATE_TIMER, 60 * 60 * 1000, None) };
    }

    fn update_result(&mut self, state: update::State) {
        self.update = state;
        self.refresh_settings();
        if self.update == update::State::Installing {
            unsafe { PostQuitMessage(0) };
        }
    }
}

fn file_name() -> String {
    let t = unsafe { GetLocalTime() };
    snap_core::name::default_file_name(t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Shows a file dialog. None when the user closed it.
unsafe fn answer(dialog: &IFileDialog, owner: Option<HWND>) -> windows::core::Result<Option<PathBuf>> {
    unsafe {
        match dialog.Show(owner) {
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            other => other?,
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as _));
        Ok(Some(PathBuf::from(text?)))
    }
}

fn ask_for_folder(owner: HWND) -> windows::core::Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        answer(&dialog, Some(owner))
    }
}

/// Windows' own save dialog. None when the user closed it.
fn ask_for_file(owner: Option<HWND>, name: &str, kind: COMDLG_FILTERSPEC, ending: PCWSTR) -> Result<Option<PathBuf>, String> {
    let ask = || -> windows::core::Result<Option<PathBuf>> {
        unsafe {
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetFileTypes(&[kind])?;
            dialog.SetDefaultExtension(ending)?;
            dialog.SetFileName(&HSTRING::from(name))?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM)?;
            answer(&dialog, owner)
        }
    };
    ask().map_err(|e| e.to_string())
}

/// Opens the tray menu. Runs outside the app's state, because the menu handles messages itself.
fn tray_menu() {
    let state = with(|a| (a.main, a.look(), matches!(a.update, update::State::Available(_)), a.config.last_area.is_some(), a.guide.shots.len()));
    let Some((main, look, update, again, shots)) = state else { return };
    match tray::menu(main, look.strings, look.rtl, update, again, shots) {
        Some(tray::Choice::Capture) => {
            std::thread::sleep(MENU_FADE);
            with(App::toggle_capture);
        }
        Some(tray::Choice::Again) => {
            std::thread::sleep(MENU_FADE);
            with(|a| a.capture(true));
        }
        Some(tray::Choice::Settings) => {
            with(App::open_settings);
        }
        Some(tray::Choice::Guide) => {
            with(App::open_guide);
        }
        Some(tray::Choice::Quit) => {
            if with(|a| a.guide.unsaved) != Some(true) || win::confirm(None, look.strings.guide_lost, look.rtl) {
                unsafe { PostQuitMessage(0) }
            }
        }
        None => {}
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        win::WM_TASK => win::run_tasks(),
        WM_HOTKEY => {
            with(App::toggle_capture);
        }
        tray::WM_TRAY if [WM_RBUTTONUP, WM_LBUTTONUP].contains(&(lp.0 as u32 & 0xffff)) => win::later(hwnd, tray_menu),
        update::WM_UPDATE => {
            let state = update::received(lp);
            win::later(hwnd, move || {
                with(|a| a.update_result(state));
            });
        }
        WM_TIMER => {
            with(App::update_timer);
        }
        WM_SHOW_SETTINGS => {
            with(App::open_settings);
        }
        ocr::WM_READ => {
            let reading = ocr::received(lp);
            win::later(hwnd, move || {
                with(|a| a.text_read(reading));
            });
        }
        scroll::WM_SCROLLED => {
            let result = scroll::received(lp);
            win::later(hwnd, move || {
                with(|a| a.scrolled(result));
            });
        }
        WM_SHOW_GUIDE => {
            with(App::open_guide);
        }
        // Windows switched between light and dark.
        WM_SETTINGCHANGE => {
            with(|a| {
                if a.config.theme == Theme::System {
                    a.refresh_settings();
                    a.restyle_guide();
                }
            });
        }
        // The installer asks a running app to close.
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        WM_ENDSESSION => {}
        _ => {
            // Explorer was restarted, so the icon is gone.
            if msg >= 0xc000 && with(|a| a.taskbar_created == msg).unwrap_or(false) {
                tray::add(hwnd);
            }
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
    }
    LRESULT(0)
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        let i = a.session.as_ref()?.index(hwnd)?;
        let (result, action) = a.session.as_mut()?.message(i, msg, wp, lp);
        if let Some(action) = action {
            a.act(action);
        }
        result
    });
    match handled.flatten() {
        Some(r) => r,
        None if msg == WM_DPICHANGED => LRESULT(0), // while it opens: keep the exact place
        None => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        if a.settings.as_ref()?.hwnd != hwnd {
            return None;
        }
        let (result, wish) = a.settings(|s, facts| s.message_in(facts, msg, wp, lp))?;
        if let Some(wish) = wish {
            a.wish(wish);
        }
        result
    });
    handled.flatten().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

unsafe extern "system" fn guide_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        let w = a.guide_window.as_mut().filter(|w| w.hwnd == hwnd)?;
        let (result, ask) = w.message_in(&mut a.guide, msg, wp, lp);
        if let Some(ask) = ask {
            a.guide_ask(ask);
        }
        result
    });
    handled.flatten().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

unsafe extern "system" fn toast_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        let (result, close, open) = a.toast.as_mut().filter(|t| t.hwnd == hwnd)?.message(msg);
        let click = if open { a.toast.as_mut().and_then(|t| t.click.take()) } else { None };
        if close {
            a.close_toast();
        }
        match click {
            Some(Click::OpenGuide) => win::later(a.main, || {
                with(App::open_guide);
            }),
            Some(Click::Save(image)) => win::later(a.main, move || {
                let kind = COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") };
                if let Ok(Some(path)) = ask_for_file(None, &file_name(), kind, w!("png")) {
                    if export::save_png(&image, &path).is_err() {
                        with(|a| a.tell(a.look().strings.save_failed.into(), Click::Nothing, false));
                    }
                }
            }),
            _ => {}
        }
        result
    });
    handled.flatten().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

unsafe extern "system" fn pin_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        let i = a.pins.iter().position(|p| p.hwnd == hwnd)?;
        let (result, close) = a.pins[i].message(msg, wp, lp);
        if close {
            let (ask, look, hwnd) = (a.config.confirm, a.look(), a.pins[i].hwnd);
            win::later(a.main, move || {
                if ask && !win::confirm(Some(hwnd), look.strings.ask_pin, look.rtl) {
                    return;
                }
                let gone = with(|a| a.pins.iter().position(|p| p.hwnd == hwnd).map(|i| a.pins.remove(i)));
                if let Some(p) = gone.flatten() {
                    p.close();
                }
            });
        }
        result
    });
    handled.flatten().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Kept until the process ends: a second start finds it and only shows the settings.
        let _single = CreateMutexW(None, false, w!("UniSnap.running"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(running) = FindWindowW(MAIN_CLASS, None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                // "uni-snap.exe --guide" opens the guide of the running app.
                let guide = std::env::args().any(|a| a == "--guide");
                let _ = PostMessageW(Some(running), if guide { WM_SHOW_GUIDE } else { WM_SHOW_SETTINGS }, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        win::register(MAIN_CLASS, main_proc, WNDCLASS_STYLES(0));
        win::register(overlay::CLASS, overlay_proc, CS_DBLCLKS);
        win::register(guide::CLASS, guide_proc, CS_DBLCLKS);
        win::register(toast::CLASS, toast_proc, WNDCLASS_STYLES(0));
        win::register(pin::CLASS, pin_proc, CS_DBLCLKS);
        win::register(settings::CLASS, settings_proc, WNDCLASS_STYLES(0));

        // Never shown. It owns the tray icon and the hotkey, and hears about system changes.
        let main = win::create(MAIN_CLASS, "Uni Snap background", WS_EX_TOOLWINDOW, WS_POPUP, Default::default());
        let (main, gfx) = match (main, gfx::Gfx::new()) {
            (Ok(m), Ok(g)) => (m, g),
            (Err(e), _) | (_, Err(e)) => return win::message_box(&e.to_string()),
        };
        let stored = store::load();
        let first_start = stored.is_none();
        let mut app = App {
            main,
            gfx,
            config: stored.unwrap_or_default(),
            session: None,
            pins: vec![],
            guide: Guide::default(),
            guide_window: None,
            toast: None,
            scrolling: false,
            settings: None,
            hotkey_on: false,
            autostart: false,
            update: update::State::default(),
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        // On by default, but only once: later the user's choice counts, here or in the Task Manager.
        if !app.config.autostart_decided {
            app.config.autostart_decided = autostart::set(true);
            store::save(&app.config);
        }
        tray::add(main);
        let ready = app.register_hotkey();
        if app.config.auto_update {
            SetTimer(Some(main), UPDATE_TIMER, 4000, None);
        }
        app.guide.auto = app.config.auto_number;
        APP.set(Some(app));
        if first_start || !ready {
            with(App::open_settings);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Tab leaves a text field of the guide, which would otherwise keep it.
            if msg.message == WM_KEYDOWN && msg.wParam.0 as u16 == VK_TAB.0 {
                let moved = with(|a| match &mut a.guide_window {
                    Some(w) if w.hwnd == msg.hwnd || IsChild(w.hwnd, msg.hwnd).as_bool() => {
                        w.tab(&a.guide, win::pressed(VK_SHIFT));
                        true
                    }
                    _ => false,
                });
                if moved == Some(true) {
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        tray::remove(main);
        APP.set(None);
    }
}
