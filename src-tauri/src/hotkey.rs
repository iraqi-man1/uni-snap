//! The stored settings of the native side, and the global hotkey.
use snap_core::{is_valid_hotkey, Config, Lang};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
pub struct Settings(Mutex<Config>);

impl Settings {
    pub fn lock(&self) -> MutexGuard<'_, Config> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map(|d| d.join("config.json")).map_err(|e| e.to_string())
}

/// Reads the stored settings. Returns true on the very first start.
pub fn load(app: &AppHandle) -> bool {
    let text = file(app).ok().and_then(|p| std::fs::read_to_string(p).ok());
    *app.state::<Settings>().lock() = Config::parse(text.as_deref().unwrap_or(""));
    let first = text.is_none();
    if first {
        let _ = store(app);
    }
    first
}

pub fn store(app: &AppHandle) -> Result<(), String> {
    let path = file(app)?;
    let text = app.state::<Settings>().lock().to_json();
    std::fs::create_dir_all(path.parent().ok_or("no settings folder")?).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// Fails when another program (or Windows) already owns the keys.
fn register(app: &AppHandle, keys: &str) -> Result<(), String> {
    if app.global_shortcut().is_registered(keys) {
        return Ok(());
    }
    app.global_shortcut()
        .on_shortcut(keys, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                crate::capture_soon(app, std::time::Duration::ZERO);
            }
        })
        .map_err(|_| "taken".into())
}

pub fn register_stored(app: &AppHandle) -> Result<(), String> {
    let keys = app.state::<Settings>().lock().hotkey.clone();
    register(app, &keys)
}

/// The pages keep their own copy of the language. This one is for the tray menu.
#[tauri::command]
pub async fn language_set(app: AppHandle, lang: Lang) -> Result<(), String> {
    {
        let settings = app.state::<Settings>();
        let mut settings = settings.lock();
        if settings.lang == lang {
            return Ok(());
        }
        settings.lang = lang;
    }
    store(&app)?;
    crate::tray::refresh(&app)
}

#[derive(serde::Serialize)]
pub struct HotkeyState {
    keys: String,
    /// False when another program owns the keys.
    active: bool,
}

#[tauri::command]
pub async fn hotkey_state(app: AppHandle) -> HotkeyState {
    let keys = app.state::<Settings>().lock().hotkey.clone();
    HotkeyState { active: app.global_shortcut().is_registered(keys.as_str()), keys }
}

/// While the user records new keys, the old hotkey must not fire.
#[tauri::command]
pub async fn hotkey_pause(app: AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

#[tauri::command]
pub async fn hotkey_resume(app: AppHandle) -> HotkeyState {
    let _ = register_stored(&app);
    hotkey_state(app).await
}

/// Switches to new keys. If they are taken the old hotkey stays, so there is always a way in.
#[tauri::command]
pub async fn hotkey_set(app: AppHandle, keys: String) -> Result<HotkeyState, String> {
    if !is_valid_hotkey(&keys) {
        return Err("invalid".into());
    }
    let _ = app.global_shortcut().unregister_all();
    if let Err(e) = register(&app, &keys) {
        let _ = register_stored(&app);
        return Err(e);
    }
    app.state::<Settings>().lock().hotkey = keys;
    store(&app)?;
    Ok(hotkey_state(app).await)
}
