//! Colours, from the Blueprint's tokens (0xRRGGBB).
use snap_core::Theme;
use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: u32,
    pub surface: u32,
    pub surface_2: u32,
    pub border: u32,
    pub border_strong: u32,
    pub fg: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_strong: u32,
    pub accent_soft: u32,
    pub accent_fg: u32,
    pub danger: u32,
    pub danger_soft: u32,
    pub success: u32,
    pub success_soft: u32,
}

/// The outline around the selected area. It lies on any screenshot, so it follows no theme.
pub const ON_SCREEN: u32 = 0x7fd0a4;

const LIGHT: Palette = Palette {
    dark: false,
    bg: 0xeef0f3,
    surface: 0xffffff,
    surface_2: 0xf4f5f7,
    border: 0xdfe2e7,
    border_strong: 0xc3c8d1,
    fg: 0x171b22,
    muted: 0x5d6573,
    accent: 0x2e7d57,
    accent_hover: 0x276b4a,
    accent_strong: 0x1f5a3d,
    accent_soft: 0xe3f1e9,
    accent_fg: 0xffffff,
    danger: 0xb42318,
    danger_soft: 0xfdecea,
    success: 0x23764b,
    success_soft: 0xe3f3ea,
};
const DARK: Palette = Palette {
    dark: true,
    bg: 0x11141a,
    surface: 0x181c23,
    surface_2: 0x1f242d,
    border: 0x2a303b,
    border_strong: 0x3d4552,
    fg: 0xe6e9ef,
    muted: 0x98a1b0,
    accent: 0x6cc596,
    accent_hover: 0x84d3a9,
    accent_strong: 0xa3e0bf,
    accent_soft: 0x173226,
    accent_fg: 0x0b1d13,
    danger: 0xf2877d,
    danger_soft: 0x3a1b19,
    success: 0x79cf9e,
    success_soft: 0x15301f,
};

fn windows_is_dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let _ = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut u32 as _), Some(&mut size))
    };
    light == 0
}

pub fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Light => LIGHT,
        Theme::Dark => DARK,
        Theme::System if windows_is_dark() => DARK,
        Theme::System => LIGHT,
    }
}
