//! Uni Snap backend (Windows). Pure logic lives in `snap-core`; screen reading in `capture`, the
//! frozen-screen windows in `overlay`, copy and save in `export`, the global hotkey in `hotkey`.
#[cfg(not(windows))]
compile_error!("Uni Snap runs on Windows only. On other systems test `src-tauri/core` instead.");

mod autostart;
mod capture;
mod export;
mod hotkey;
mod overlay;
mod tray;
mod updates;

use std::time::Duration;
use tauri::{
    webview::PageLoadEvent, AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const SETTINGS: &str = "settings";

/// Starts a capture on its own thread; the main thread must stay free to create windows.
fn capture_soon(app: &AppHandle, delay: Duration) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        if let Err(e) = overlay::toggle(&app) {
            app.dialog().message(format!("{}\n\n{e}", tray::labels(&app).capture_failed)).title("Uni Snap").kind(MessageDialogKind::Error).show(|_| {});
        }
    });
}

/// Opens the settings window. It exists only while open, so the tray costs nothing extra.
fn open_settings(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window(SETTINGS) {
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let _ = WebviewWindowBuilder::new(&app, SETTINGS, WebviewUrl::App("index.html?view=settings".into()))
            .title("Uni Snap")
            .inner_size(620.0, 680.0)
            .min_inner_size(480.0, 400.0)
            .decorations(false) // the Blueprint draws its own title bar
            .center()
            // Shown once drawn, so a dark theme does not start with a white flash.
            .visible(false)
            .on_page_load(|w, load| {
                if load.event() == PageLoadEvent::Finished {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            })
            .build();
    });
}

pub fn run() {
    tauri::Builder::default()
        // First, so a second start only brings up the running app.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_settings(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(overlay::Overlay::default())
        .manage(hotkey::Settings::default())
        .invoke_handler(tauri::generate_handler![
            overlay::overlay_current,
            overlay::overlay_frame,
            overlay::overlay_ready,
            overlay::overlay_cleared,
            overlay::overlay_image,
            overlay::capture_cancel,
            overlay::capture_copy,
            overlay::capture_save,
            hotkey::hotkey_state,
            hotkey::hotkey_pause,
            hotkey::hotkey_resume,
            hotkey::hotkey_set,
            hotkey::language_set,
            autostart::autostart_state,
            autostart::autostart_set,
            tray::update_waiting,
            updates::check_updates,
            updates::download_update,
            updates::install_update,
            updates::updates_folder
        ])
        .setup(|app| {
            let app = app.handle().clone();
            let first_start = hotkey::load(&app);
            autostart::apply_default(&app);
            tray::create(&app)?;
            let taken = hotkey::register_stored(&app).is_err();
            if first_start || taken {
                open_settings(&app);
            }
            std::thread::spawn(move || overlay::prepare(&app));
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                overlay::hold_in_place(window.app_handle(), window.label());
            }
            // Closing the window while it records keys must not leave the hotkey off.
            if window.label() == SETTINGS && matches!(event, WindowEvent::Destroyed) {
                let _ = hotkey::register_stored(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("error while starting Uni Snap")
        .run(|_, event| {
            // No code means the last window closed. The app lives in the tray until Quit.
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
