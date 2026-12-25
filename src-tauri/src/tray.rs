//! The tray icon and its menu.
use crate::hotkey::Settings;
use snap_core::Lang;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

/// Time for the menu to fade out, so it is not part of the screenshot.
const MENU_FADE: Duration = Duration::from_millis(300);

/// The only visible text outside src/messages.ts: this menu exists before any page does.
fn labels(lang: Lang) -> [&'static str; 3] {
    match lang {
        Lang::Ar => ["التقاط الشاشة", "اختصار لوحة المفاتيح…", "إنهاء"],
        Lang::En => ["Capture screen", "Keyboard shortcut…", "Quit"],
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let [capture, shortcut, quit] = labels(app.state::<Settings>().lock().lang);
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "capture", capture, true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", shortcut, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().expect("bundled icon").clone())
        .tooltip("Uni Snap")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => crate::capture_soon(app, MENU_FADE),
            "settings" => crate::open_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
