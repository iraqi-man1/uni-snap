//! Uni Snap: freeze the screen, select an area, annotate it, copy or save it. Written in Rust with
//! the drawing and text functions of Windows itself. Logic that needs no Windows is in `snap-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(unused))]

mod autostart;
mod capture;
mod draw;
mod export;
mod gfx;
mod overlay;
mod pin;
mod settings;
mod store;
mod theme;
mod tray;
mod update;
mod win;

use overlay::{Action, Look, Session};
use settings::{Facts, Settings, Wish};
use snap_core::config::key_code;
use snap_core::{strings, Config, Lang, Rect, Theme};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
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
const MENU_FADE: Duration = Duration::from_millis(250);

struct App {
    main: HWND,
    gfx: Rc<gfx::Gfx>,
    config: Config,
    session: Option<Session>,
    pins: Vec<pin::Pin>,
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
        match &self.session {
            Some(s) if s.busy => {}
            Some(_) => self.act(Action::Cancel),
            None => match Session::start(&self.gfx, self.look(), self.config.styles, self.config.last_area, again) {
                Ok(s) => self.session = Some(s),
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
        if action == Action::Cancel {
            return self.end_capture();
        }
        let Some((hwnd, frame, area, list)) = session.result() else { return };
        let selected = session.selected();
        if selected != self.config.last_area {
            self.config.last_area = selected;
            store::save(&self.config);
        }
        let image = draw::flatten(&self.gfx, &frame, area, &list);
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
            let saved = image.and_then(|image| match ask_for_file(hwnd)? {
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
            Wish::Lang(l) => self.config.lang = l,
            Wish::Theme(t) => self.config.theme = t,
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
            Wish::AutoUpdate(on) => {
                self.config.auto_update = on;
                self.plan_updates();
            }
            Wish::CheckUpdates => self.check_updates(),
            Wish::InstallUpdate => {
                if let update::State::Available(r) = std::mem::replace(&mut self.update, update::State::Downloading) {
                    update::start_install(self.main, *r);
                }
            }
        }
        store::save(&self.config);
        self.refresh_settings();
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
unsafe fn answer(dialog: &IFileDialog, owner: HWND) -> windows::core::Result<Option<PathBuf>> {
    unsafe {
        match dialog.Show(Some(owner)) {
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
        answer(&dialog, owner)
    }
}

/// Windows' own save dialog. None when the user closed it.
fn ask_for_file(owner: HWND) -> Result<Option<PathBuf>, String> {
    let name = file_name();
    let ask = || -> windows::core::Result<Option<PathBuf>> {
        unsafe {
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") }])?;
            dialog.SetDefaultExtension(w!("png"))?;
            dialog.SetFileName(&HSTRING::from(name.as_str()))?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM)?;
            answer(&dialog, owner)
        }
    };
    ask().map_err(|e| e.to_string())
}

/// Opens the tray menu. Runs outside the app's state, because the menu handles messages itself.
fn tray_menu() {
    let state = with(|a| (a.main, a.look(), matches!(a.update, update::State::Available(_)), a.config.last_area.is_some()));
    let Some((main, look, update, again)) = state else { return };
    match tray::menu(main, look.strings, look.rtl, update, again) {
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
        Some(tray::Choice::Quit) => unsafe { PostQuitMessage(0) },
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
        // Windows switched between light and dark.
        WM_SETTINGCHANGE => {
            with(|a| {
                if a.config.theme == Theme::System {
                    a.refresh_settings();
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

unsafe extern "system" fn pin_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = with(|a| {
        let i = a.pins.iter().position(|p| p.hwnd == hwnd)?;
        let (result, close) = a.pins[i].message(msg, wp, lp);
        if close {
            let p = a.pins.remove(i);
            win::later(a.main, move || p.close());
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
                let _ = PostMessageW(Some(running), WM_SHOW_SETTINGS, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        win::register(MAIN_CLASS, main_proc, WNDCLASS_STYLES(0));
        win::register(overlay::CLASS, overlay_proc, CS_DBLCLKS);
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
        APP.set(Some(app));
        if first_start || !ready {
            with(App::open_settings);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        tray::remove(main);
        APP.set(None);
    }
}
