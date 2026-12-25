//! Pure Uni Snap logic. Everything here is measured in physical pixels.
pub mod config;
pub mod frame;
pub mod rect;

pub use config::{is_valid_hotkey, Config, Lang, DEFAULT_HOTKEY};
pub use frame::Frame;
pub use rect::{monitor_at, Rect};
