//! Starting with Windows, through the current user's own "Run" list. No administrator rights.
use crate::hotkey;
use auto_launch::{AutoLaunch, WindowsEnableMode};
use tauri::{AppHandle, Manager};

/// Must equal productName: the uninstaller removes the entry with that name.
const NAME: &str = "UniSnap";

fn entry() -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(AutoLaunch::new(NAME, &exe.display().to_string(), WindowsEnableMode::CurrentUser, &[] as &[&str]))
}

/// On by default, but only once: later the user's choice counts, here or in the Task Manager.
pub fn apply_default(app: &AppHandle) {
    if app.state::<hotkey::Settings>().lock().autostart_decided {
        return;
    }
    if entry().and_then(|e| e.enable().map_err(|e| e.to_string())).is_ok() {
        remember(app);
    }
}

fn remember(app: &AppHandle) {
    app.state::<hotkey::Settings>().lock().autostart_decided = true;
    let _ = hotkey::store(app);
}

/// What Windows will really do, so a change made in the Task Manager shows here too.
#[tauri::command]
pub async fn autostart_state() -> Result<bool, String> {
    entry()?.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn autostart_set(app: AppHandle, on: bool) -> Result<bool, String> {
    let entry = entry()?;
    if on { entry.enable() } else { entry.disable() }.map_err(|e| e.to_string())?;
    remember(&app);
    autostart_state().await
}
