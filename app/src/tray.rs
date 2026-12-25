//! The tray icon and its menu.
use crate::win;
use snap_core::strings::Strings;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Capture = 1,
    Again,
    Settings,
    Quit,
    Guide,
}

fn data(main: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: main, uID: 1, ..Default::default() }
}

pub fn add(main: HWND) {
    let mut d = data(main);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let icon = unsafe { LoadImageW(Some(win::instance()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) };
    d.hIcon = icon.map(|h| HICON(h.0)).unwrap_or_default();
    for (to, from) in d.szTip.iter_mut().zip("Uni Snap".encode_utf16()) {
        *to = from;
    }
    let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
}

pub fn remove(main: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data(main)) };
}

/// Shows the menu at the pointer and waits for a choice. Must not run while the app's state is in use.
pub fn menu(main: HWND, t: &Strings, rtl: bool, update: bool, again: bool, shots: usize) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let side = if rtl { MENU_ITEM_FLAGS(MFT_RIGHTORDER.0 as u32) } else { MF_STRING };
        let add = |c: Choice, text: &str| AppendMenuW(menu, MF_STRING | side, c as usize, &HSTRING::from(text));
        let _ = add(Choice::Capture, t.tray_capture);
        if again {
            let _ = add(Choice::Again, t.tray_again);
        }
        let _ = add(Choice::Guide, &t.tray_guide.replace("{v}", &shots.to_string()));
        let _ = add(Choice::Settings, if update { t.tray_update } else { t.tray_settings });
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
        let _ = add(Choice::Quit, t.tray_quit);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Without this the menu stays open when the user clicks elsewhere.
        let _ = SetForegroundWindow(main);
        let layout = if rtl { TPM_LAYOUTRTL } else { TPM_LEFTALIGN };
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | layout, p.x, p.y, None, main, None);
        let _ = DestroyMenu(menu);
        [Choice::Capture, Choice::Again, Choice::Settings, Choice::Quit, Choice::Guide].into_iter().find(|c| *c as i32 == chosen.0)
    }
}
