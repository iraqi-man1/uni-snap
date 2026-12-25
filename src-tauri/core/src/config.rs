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

/// What the native side must know before any window exists. Kept in config.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hotkey: String,
    pub lang: Lang,
    /// "Start with Windows" was set once, by default or by the user. Windows keeps the choice itself.
    pub autostart_decided: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { hotkey: DEFAULT_HOTKEY.into(), lang: Lang::default(), autostart_decided: false }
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
/// would swallow normal typing in every app. Keep in step with src/lib/hotkey.ts.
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
    fn config_survives_damage_and_missing_fields() {
        assert_eq!(Config::parse("not json"), Config::default());
        assert_eq!(Config::parse(r#"{"hotkey":"KeyS"}"#).hotkey, DEFAULT_HOTKEY);
        let c = Config::parse(r#"{"hotkey":"F9","lang":"en","later":1}"#);
        assert_eq!((c.hotkey.as_str(), c.lang), ("F9", Lang::En));
        assert_eq!(Config::parse(&c.to_json()), c);
        assert!(!c.autostart_decided, "a file from an older version gets the default once");
    }
}
