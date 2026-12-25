//! The tray icon and its menu.
use crate::hotkey::Settings;
use snap_core::Lang;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Wry,
};

const ID: &str = "main";
/// Time for the menu to fade out, so it is not part of the screenshot.
const MENU_FADE: Duration = Duration::from_millis(300);

static UPDATE_WAITING: AtomicBool = AtomicBool::new(false);

/// The only visible text outside src/messages.ts: it is needed before any page exists.
pub struct Labels {
    capture: &'static str,
    settings: &'static str,
    update: &'static str,
    quit: &'static str,
    pub capture_failed: &'static str,
}

pub fn labels(app: &AppHandle) -> Labels {
    match app.state::<Settings>().lock().lang {
        Lang::Ar => Labels {
            capture: "التقاط الشاشة",
            settings: "الإعدادات…",
            update: "يوجد تحديث…",
            quit: "إنهاء",
            capture_failed: "تعذّر التقاط الشاشة.",
        },
        Lang::En => Labels {
            capture: "Capture screen",
            settings: "Settings…",
            update: "Update available…",
            quit: "Quit",
            capture_failed: "The screen could not be captured.",
        },
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let l = labels(app);
    let settings = if UPDATE_WAITING.load(Ordering::Relaxed) { l.update } else { l.settings };
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "capture", l.capture, true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", settings, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", l.quit, true, None::<&str>)?,
        ],
    )
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(app.default_window_icon().expect("bundled icon").clone())
        .tooltip("Uni Snap")
        .menu(&menu(app)?)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => crate::capture_soon(app, MENU_FADE),
            "settings" => crate::open_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// Shows the menu in the current language.
pub fn refresh(app: &AppHandle) -> Result<(), String> {
    let tray = app.tray_by_id(ID).ok_or("no tray icon")?;
    menu(app).and_then(|m| tray.set_menu(Some(m))).map_err(|e| e.to_string())
}

/// The updater found a newer version, or none.
#[tauri::command]
pub async fn update_waiting(app: AppHandle, waiting: bool) -> Result<(), String> {
    if UPDATE_WAITING.swap(waiting, Ordering::Relaxed) == waiting {
        return Ok(());
    }
    refresh(&app)
}
