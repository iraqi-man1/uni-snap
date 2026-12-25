//! config.json in the user's application data folder.
use snap_core::Config;
use std::path::PathBuf;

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
