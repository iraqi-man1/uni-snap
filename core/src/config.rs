use crate::editor::Styles;
use crate::Rect;
use serde::{Deserialize, Serialize};

/// Ctrl+Shift and Alt+Shift switch the keyboard language or direction on Arabic Windows, so the
/// default avoids both.
pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+KeyS";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ar,
    En,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastArea {
    pub monitor: Rect,
    /// Relative to the monitor.
    pub area: Rect,
}

/// Everything the app remembers. Kept in config.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hotkey: String,
    pub lang: Lang,
    /// "Start with Windows" was set once, by default or by the user. Windows keeps the choice itself.
    pub autostart_decided: bool,
    pub theme: Theme,
    /// The last used colour and size of each tool.
    pub styles: Styles,
    /// The last captured area and the monitor it was on.
    pub last_area: Option<LastArea>,
    /// Where Ctrl+Shift+S saves. Empty: a folder in Pictures.
    pub save_folder: String,
    /// Ask before closing a capture or deleting something.
    pub confirm: bool,
    /// Steps of a guide number themselves.
    pub auto_number: bool,
    /// Look for updates by itself. Off until the user turns it on: it is the only network use.
    pub auto_update: bool,
    /// When GitHub was last asked, in seconds since 1970.
    pub update_checked: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.into(),
            lang: Lang::default(),
            autostart_decided: false,
            theme: Theme::default(),
            styles: Styles::default(),
            last_area: None,
            save_folder: String::new(),
            confirm: true,
            auto_number: true,
            auto_update: false,
            update_checked: 0,
        }
    }
}

impl Config {
    /// A damaged file falls back to the defaults: the app must always start.
    pub fn parse(text: &str) -> Self {
        let mut c: Config = serde_json::from_str(text).unwrap_or_default();
        if !is_valid_hotkey(&c.hotkey) {
            c.hotkey = DEFAULT_HOTKEY.into();
        }
        c
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data")
    }
}

/// Modifiers first, then one key. A key that types text needs Ctrl or Alt; otherwise the hotkey
/// would swallow normal typing in every app.
pub fn is_valid_hotkey(accel: &str) -> bool {
    let mut parts: Vec<&str> = accel.split('+').collect();
    let Some(key) = parts.pop() else { return false };
    let distinct = parts.iter().enumerate().all(|(i, p)| !parts[..i].contains(p));
    if !distinct || !parts.iter().all(|p| ["Ctrl", "Alt", "Shift"].contains(p)) {
        return false;
    }
    let one = |prefix: &str, ok: fn(char) -> bool| {
        key.strip_prefix(prefix).is_some_and(|s| s.len() == 1 && s.chars().all(ok))
    };
    let function = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n) && key == format!("F{n}"));
    if function || key == "PrintScreen" {
        return true;
    }
    let plain = one("Key", |c| c.is_ascii_uppercase())
        || one("Digit", |c| c.is_ascii_digit())
        || ["Space", "Insert", "Home", "End", "PageUp", "PageDown"].contains(&key);
    plain && (parts.contains(&"Ctrl") || parts.contains(&"Alt"))
}

/// "Ctrl+Alt+KeyS" becomes ["Ctrl", "Alt", "S"].
pub fn hotkey_labels(accel: &str) -> Vec<String> {
    let label = |k: &str| match k {
        "PrintScreen" => "Print Screen".to_string(),
        "PageUp" => "Page Up".into(),
        "PageDown" => "Page Down".into(),
        _ => k.trim_start_matches("Key").trim_start_matches("Digit").into(),
    };
    accel.split('+').map(label).collect()
}

/// The name of a key from its Windows virtual key code, if a hotkey may use it.
pub fn key_name(vk: u16) -> Option<String> {
    Some(match vk {
        0x41..=0x5a => format!("Key{}", vk as u8 as char),
        0x30..=0x39 => format!("Digit{}", vk as u8 as char),
        0x70..=0x87 => format!("F{}", vk - 0x6f),
        0x2c => "PrintScreen".into(),
        0x20 => "Space".into(),
        0x2d => "Insert".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        _ => return None,
    })
}

/// The virtual key code of a valid hotkey's last key.
pub fn key_code(accel: &str) -> Option<u16> {
    let key = accel.rsplit('+').next()?;
    (0x20..=0x87).find(|vk| key_name(*vk).as_deref() == Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_rules() {
        for ok in ["Ctrl+Alt+KeyS", "PrintScreen", "Shift+PrintScreen", "F9", "Alt+Digit1", "Ctrl+Shift+Space"] {
            assert!(is_valid_hotkey(ok), "{ok}");
        }
        for bad in ["", "KeyS", "Shift+KeyS", "Ctrl", "Ctrl+", "Ctrl+Ctrl+KeyS", "F25", "F09", "KeyS+Ctrl", "Ctrl+Escape", "Ctrl+Keys"] {
            assert!(!is_valid_hotkey(bad), "{bad}");
        }
    }

    #[test]
    fn keys_have_names_and_codes() {
        for (keys, vk) in [("Ctrl+Alt+KeyS", 0x53), ("PrintScreen", 0x2c), ("F12", 0x7b), ("Alt+Digit1", 0x31), ("Ctrl+PageUp", 0x21)] {
            assert!(is_valid_hotkey(keys));
            assert_eq!(key_code(keys), Some(vk), "{keys}");
        }
        assert_eq!(key_name(0x1b), None);
        assert_eq!(hotkey_labels("Ctrl+Shift+PrintScreen"), ["Ctrl", "Shift", "Print Screen"]);
        assert_eq!(hotkey_labels("Alt+Digit1"), ["Alt", "1"]);
    }

    #[test]
    fn config_survives_damage_and_missing_fields() {
        assert_eq!(Config::parse("not json"), Config::default());
        assert_eq!(Config::parse(r#"{"hotkey":"KeyS"}"#).hotkey, DEFAULT_HOTKEY);
        let c = Config::parse(r#"{"hotkey":"F9","lang":"en","later":1}"#);
        assert_eq!((c.hotkey.as_str(), c.lang), ("F9", Lang::En));
        assert_eq!(Config::parse(&c.to_json()), c);
        assert!(c.confirm && c.auto_number);
        assert!(!c.autostart_decided, "a file from an older version gets the default once");
    }
}
