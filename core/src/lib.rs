//! Everything in Uni Snap that needs no Windows call. Positions are physical pixels of one monitor
//! unless a name says otherwise. `scale` is the monitor's scale: 1.0, 1.25, 1.5, 2.0 and so on.
pub mod arrow;
pub mod config;
pub mod editor;
pub mod frame;
pub mod guide;
pub mod history;
pub mod html;
pub mod layout;
pub mod name;
pub mod objects;
pub mod pdf;
pub mod pixelate;
pub mod point;
pub mod rect;
pub mod release;
pub mod selection;
pub mod spring;
pub mod stitch;
pub mod strings;
pub mod svg;
pub mod text;

pub use config::{is_valid_hotkey, Config, Lang, Theme, DEFAULT_HOTKEY};
pub use frame::Frame;
pub use point::{pt, Point};
pub use rect::{monitor_at, Rect};
