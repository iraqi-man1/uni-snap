//! Reads the text in an image with the reader built into Windows. It works without the internet, for
//! the languages installed in Windows.
use snap_core::text::better_reading;
use snap_core::Frame;
use windows::core::{Result, HSTRING};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_READ: u32 = WM_APP + 6;

pub struct Reading {
    pub text: String,
    /// Windows has the Arabic reader installed.
    pub arabic: bool,
    /// Windows has any reader installed.
    pub any: bool,
}

/// Twice the size: the reader does much better with letters that are not tiny.
fn doubled(f: &Frame) -> Frame {
    let row = |r: &[u8]| r.chunks_exact(4).flat_map(|p| [p, p].concat()).collect::<Vec<u8>>();
    let rgba = f.rgba.chunks_exact(f.width as usize * 4).flat_map(|r| row(r).repeat(2)).collect();
    Frame { width: f.width * 2, height: f.height * 2, rgba }
}

fn read_with(engine: &OcrEngine, image: &SoftwareBitmap) -> Result<String> {
    let result = engine.RecognizeAsync(image)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        lines.push(line.Text()?.to_string());
    }
    Ok(lines.join("\r\n"))
}

fn read(image: &Frame) -> Result<Reading> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let most = OcrEngine::MaxImageDimension()?;
    let larger = (image.width.max(image.height) * 2 <= most).then(|| doubled(image));
    let image = larger.unwrap_or_else(|| image.shrunk((most, most)));

    let writer = DataWriter::new()?;
    let bgra: Vec<u8> = image.rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    writer.WriteBytes(&bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, image.width as i32, image.height as i32)?;

    let engine = |tag: &str| {
        let language = Language::CreateLanguage(&HSTRING::from(tag)).ok()?;
        OcrEngine::IsLanguageSupported(&language).ok()?.then(|| OcrEngine::TryCreateFromLanguage(&language).ok()).flatten()
    };
    let arabic = ["ar-SA", "ar"].iter().find_map(|t| engine(t));
    let other = ["en-US", "en-GB", "en"].iter().find_map(|t| engine(t)).or_else(|| OcrEngine::TryCreateFromUserProfileLanguages().ok());
    let read = |e: &Option<OcrEngine>| e.as_ref().and_then(|e| read_with(e, &bitmap).ok());
    Ok(Reading { text: better_reading(read(&arabic), read(&other)), arabic: arabic.is_some(), any: arabic.is_some() || other.is_some() })
}

/// Reads on its own thread and sends the result to the main window.
pub fn start(main: HWND, image: Frame) {
    let main = main.0 as isize;
    std::thread::spawn(move || {
        let reading = read(&image).unwrap_or(Reading { text: String::new(), arabic: true, any: true });
        let l = Box::into_raw(Box::new(reading));
        if unsafe { PostMessageW(Some(HWND(main as _)), WM_READ, WPARAM(0), LPARAM(l as isize)) }.is_err() {
            drop(unsafe { Box::from_raw(l) });
        }
    });
}

pub fn received(l: LPARAM) -> Reading {
    *unsafe { Box::from_raw(l.0 as *mut Reading) }
}
