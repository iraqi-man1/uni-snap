//! Starting with Windows, through the current user's own "Run" list. No administrator rights.
use auto_launch::{AutoLaunch, WindowsEnableMode};

/// The uninstaller removes the entry with this name.
const NAME: &str = "UniSnap";

fn entry() -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(AutoLaunch::new(NAME, &exe.display().to_string(), WindowsEnableMode::CurrentUser, &[] as &[&str]))
}

/// What Windows will really do, so a change made in the Task Manager shows here too.
pub fn is_on() -> bool {
    entry().is_ok_and(|e| e.is_enabled().unwrap_or(false))
}

pub fn set(on: bool) -> bool {
    entry().is_ok_and(|e| if on { e.enable() } else { e.disable() }.is_ok())
}
