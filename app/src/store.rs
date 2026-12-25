//! config.json in the user's application data folder.
use snap_core::Config;
use std::path::PathBuf;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// The same folder as the earlier versions, so their hotkey and language stay.
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("iq.unitoolapp.snap")
}

/// None on the very first start.
pub fn load() -> Option<Config> {
    std::fs::read_to_string(folder().join("config.json")).ok().map(|t| Config::parse(&t))
}

pub fn save(config: &Config) {
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(folder().join("config.json"), config.to_json());
}

/// Where the quick save puts its files: the chosen folder, else one in Pictures.
pub fn quick_folder(config: &Config) -> PathBuf {
    if !config.save_folder.is_empty() {
        return PathBuf::from(&config.save_folder);
    }
    let known = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) };
    let pictures = known.map(|p| unsafe {
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        text
    });
    PathBuf::from(pictures.unwrap_or_else(|_| std::env::var("USERPROFILE").unwrap_or_default())).join("Uni Snap")
}
