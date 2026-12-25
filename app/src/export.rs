//! Where a finished image goes. Nothing here runs unless the user copies or saves.
use arboard::{Clipboard, ImageData, SetExtWindows};
use snap_core::Frame;
use std::path::Path;

/// Puts the image on the clipboard. It is marked so Windows does not sync it to the cloud
/// clipboard: screenshots stay on this device.
pub fn copy(image: Frame) -> Result<(), String> {
    let data = ImageData { width: image.width as usize, height: image.height as usize, bytes: image.rgba.into() };
    Clipboard::new()
        .and_then(|mut c| c.set().exclude_from_cloud().image(data))
        .map_err(|e| e.to_string())
}

pub fn copy_text(text: String) -> Result<(), String> {
    Clipboard::new().and_then(|mut c| c.set().exclude_from_cloud().text(text)).map_err(|e| e.to_string())
}

pub fn pasted_text() -> Option<String> {
    Clipboard::new().and_then(|mut c| c.get_text()).ok()
}

pub fn save_png(image: &Frame, path: &Path) -> Result<(), String> {
    std::fs::write(path, image.to_png()?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_keeps_every_pixel() {
        let rgba: Vec<u8> = (0..37 * 23u32).flat_map(|i| [i as u8, (i >> 3) as u8, 200, 255]).collect();
        copy(Frame { width: 37, height: 23, rgba: rgba.clone() }).unwrap();
        let got = Clipboard::new().unwrap().get_image().unwrap();
        assert_eq!((got.width, got.height), (37, 23));
        assert!(got.bytes.as_ref() == rgba);
    }
}
