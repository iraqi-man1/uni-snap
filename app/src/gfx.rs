//! Drawing with Direct2D and DirectWrite. One unit is always one pixel.
use snap_core::layout::Item;
use snap_core::objects::{Area, Kind, Measure};
use snap_core::svg::{self, Seg};
use snap_core::text::{direction_of, Dir, LINE_HEIGHT};
use snap_core::editor::Tool;
use snap_core::{pt, Frame, Point};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows_numerics::{Matrix3x2, Vector2};

const REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-SemiBold.ttf");
const FAMILY: windows::core::PCWSTR = w!("IBM Plex Sans Arabic");

pub fn rect(a: Area) -> D2D_RECT_F {
    D2D_RECT_F { left: a.x as f32, top: a.y as f32, right: a.right() as f32, bottom: a.bottom() as f32 }
}
fn vec(p: Point) -> Vector2 {
    Vector2 { X: p.x as f32, Y: p.y as f32 }
}
pub fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    let c = |shift: u32| (rgb >> shift & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a: alpha }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Item(IconOf),
    Keyboard,
    General,
    Updates,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconOf {
    Select,
    Arrow,
    Text,
    Rect,
    Highlight,
    Pixelate,
    Cover,
    Step,
    Undo,
    Redo,
    Copy,
    Save,
    Pin,
    Guide,
    Read,
    Long,
    Cancel,
}

impl Icon {
    pub fn of(item: Item) -> Option<Icon> {
        Some(Icon::Item(match item {
            Item::Tool(Tool::Select) => IconOf::Select,
            Item::Tool(Tool::Draw(Kind::Arrow)) => IconOf::Arrow,
            Item::Tool(Tool::Draw(Kind::Text)) => IconOf::Text,
            Item::Tool(Tool::Draw(Kind::Rect)) => IconOf::Rect,
            Item::Tool(Tool::Draw(Kind::Highlight)) => IconOf::Highlight,
            Item::Tool(Tool::Draw(Kind::Pixelate)) => IconOf::Pixelate,
            Item::Tool(Tool::Draw(Kind::Cover)) => IconOf::Cover,
            Item::Tool(Tool::Draw(Kind::Step)) => IconOf::Step,
            Item::Undo => IconOf::Undo,
            Item::Redo => IconOf::Redo,
            Item::Copy => IconOf::Copy,
            Item::Save => IconOf::Save,
            Item::Pin => IconOf::Pin,
            Item::Guide => IconOf::Guide,
            Item::Read => IconOf::Read,
            Item::Long => IconOf::Long,
            Item::Cancel => IconOf::Cancel,
            _ => return None,
        }))
    }

    /// Lucide icons (ISC licence), drawn as lines in a 24 x 24 box.
    fn data(self) -> &'static str {
        const SQUARE: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z";
        match self {
            Icon::Item(IconOf::Select) => "M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z",
            Icon::Item(IconOf::Arrow) => "M13 5h6v6M19 5 5 19",
            Icon::Item(IconOf::Text) => "M12 4v16M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2M9 20h6",
            Icon::Item(IconOf::Rect) => SQUARE,
            Icon::Item(IconOf::Highlight) => "m9 11-6 6v3h9l3-3m7-5-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4",
            Icon::Item(IconOf::Pixelate) => "M12 3v18M3 12h18M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
            // An eye crossed out, a one in a circle, and a pin.
            Icon::Item(IconOf::Cover) => "M2.500 12C4.500 8 8 5.500 12 5.500C16 5.500 19.500 8 21.500 12C19.500 16 16 18.500 12 18.500C8 18.500 4.500 16 2.500 12zM9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0M4 20 20 4",
            Icon::Item(IconOf::Step) => "M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M10 9l2.500-2v10M10 17h5",
            Icon::Item(IconOf::Pin) => "M12 17v5M9 10.760a2 2 0 0 1-1.110 1.790l-1.780.9A2 2 0 0 0 5 15.240V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.110-1.790l-1.780-.9A2 2 0 0 1 15 10.760V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
            // Lines of text in a frame, and an arrow going far down.
            Icon::Item(IconOf::Read) => "M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M7 8h10M7 12h10M7 16h6",
            Icon::Item(IconOf::Long) => "M5 3h14M5 7h14M12 11v10M7 16l5 5 5-5",
            // Sheets with a plus.
            Icon::Item(IconOf::Guide) => "M9.500 10.500v6M6.500 13.500h6M8 3h11a2 2 0 0 1 2 2v11M5 6h9a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z",
            Icon::Item(IconOf::Undo) => "M9 14 4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11",
            Icon::Item(IconOf::Redo) => "m15 14 5-5-5-5M20 9H9.5A5.5 5.5 0 0 0 4 14.5 5.5 5.5 0 0 0 9.5 20H13",
            Icon::Item(IconOf::Copy) => "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2zM4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
            Icon::Item(IconOf::Save) => "M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7M7 3v4a1 1 0 0 0 1 1h7",
            Icon::Item(IconOf::Cancel) => "M18 6 6 18M6 6l12 12",
            Icon::Keyboard => "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            Icon::General => "M14 17H5M19 7h-9M14 17a3 3 0 1 0 6 0 3 3 0 1 0-6 0M4 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
            Icon::Updates => "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8M21 3v5h-5M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16M8 16H3v5",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
}

/// How a piece of interface text looks.
#[derive(Clone, Copy)]
pub struct Face {
    pub size: f64,
    pub bold: bool,
    pub align: Align,
    pub rtl: bool,
    pub wrap: bool,
}

/// The shared factories and the app's own font.
pub struct Gfx {
    d2d: ID2D1Factory,
    write: IDWriteFactory5,
    fonts: IDWriteFontCollection1,
    wic: IWICImagingFactory,
    round: ID2D1StrokeStyle,
    dashed: ID2D1StrokeStyle,
    icons: RefCell<HashMap<Icon, ID2D1PathGeometry>>,
}

fn properties(alpha: D2D1_ALPHA_MODE) -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    }
}

impl Gfx {
    pub fn new() -> Result<Rc<Self>> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let builder = write.CreateFontSetBuilder()?;
            for font in [REGULAR, BOLD] {
                builder.AddFontFile(&loader.CreateInMemoryFontFileReference(&write, font.as_ptr() as _, font.len() as u32, None)?)?;
            }
            let fonts = write.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)?;
            let style = |cap, dash| D2D1_STROKE_STYLE_PROPERTIES {
                startCap: cap,
                endCap: cap,
                dashCap: D2D1_CAP_STYLE_FLAT,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: dash,
                dashOffset: 0.0,
            };
            Ok(Rc::new(Self {
                round: d2d.CreateStrokeStyle(&style(D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID), None)?,
                dashed: d2d.CreateStrokeStyle(&style(D2D1_CAP_STYLE_FLAT, D2D1_DASH_STYLE_CUSTOM), Some(&[2.7, 2.0]))?,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                icons: RefCell::default(),
                d2d,
                write,
                fonts,
            }))
        }
    }

    pub fn window_target(&self, hwnd: HWND) -> Result<ID2D1HwndRenderTarget> {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut r)?;
            let size = D2D_SIZE_U { width: r.right.max(1) as u32, height: r.bottom.max(1) as u32 };
            let window = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: size, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
            self.d2d.CreateHwndRenderTarget(&properties(D2D1_ALPHA_MODE_IGNORE), &window)
        }
    }

    /// Lets `paint` draw on top of an image and returns the result. This is drawn by the processor,
    /// not the graphics card, so pixels that are not painted on keep their exact value.
    pub fn paint_on(&self, image: &Frame, paint: impl FnOnce(&Canvas) -> Result<()>) -> Result<Frame> {
        let swap = |data: &[u8]| -> Vec<u8> { data.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() };
        let (w, h) = (image.width, image.height);
        unsafe {
            let bitmap = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let target = self.d2d.CreateWicBitmapRenderTarget(&bitmap, &properties(D2D1_ALPHA_MODE_PREMULTIPLIED))?;
            target.BeginDraw();
            let canvas = Canvas::new(self, &target);
            let painted = canvas.image(w, h, &image.rgba).and_then(|original| {
                canvas.draw_image(&original, Area::new(0.0, 0.0, w as f64, h as f64));
                paint(&canvas)
            });
            target.EndDraw(None, None)?;
            painted?;
            let mut out = vec![0; w as usize * h as usize * 4];
            bitmap.CopyPixels(std::ptr::null(), w * 4, &mut out)?;
            Ok(Frame { width: w, height: h, rgba: swap(&out) })
        }
    }

    /// Text of one direction on one or more lines.
    fn layout(&self, text: &[u16], size: f64, bold: bool, rtl: bool, width: f64, height: f64) -> Result<IDWriteTextLayout> {
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        unsafe {
            let format =
                self.write.CreateTextFormat(FAMILY, &self.fonts, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size as f32, w!("ar"))?;
            format.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT })?;
            self.write.CreateTextLayout(text, &format, width as f32, height as f32)
        }
    }

    pub fn text_width(&self, text: &str, size: f64, bold: bool) -> f64 {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.unwrapped(&units, size, bold, false).map_or(0.0, |(_, w)| w)
    }

    /// One line, exactly as wide as it needs to be.
    fn unwrapped(&self, text: &[u16], size: f64, bold: bool, rtl: bool) -> Result<(IDWriteTextLayout, f64)> {
        let layout = self.layout(text, size, bold, rtl, 1e5, 1e4)?;
        unsafe {
            layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            let w = m.widthIncludingTrailingWhitespace;
            layout.SetMaxWidth(w)?;
            Ok((layout, w as f64))
        }
    }

    /// Prepares a text annotation: every line in its own direction, the block on one side.
    pub fn block(&self, text: &str, at: Point, size: f64) -> Result<Block> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let dir = direction_of(text, Dir::Ltr);
        let mut lines = Vec::new();
        let mut start = 0;
        for (i, part) in units.split(|u| *u == 10).enumerate() {
            let own = direction_of(&String::from_utf16_lossy(part), dir) == Dir::Rtl;
            let (layout, width) = self.unwrapped(part, size, true, own)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe { layout.GetMetrics(&mut m)? };
            let height = size * LINE_HEIGHT;
            lines.push(Line {
                range: start..start + part.len(),
                origin: pt(if dir == Dir::Rtl { at.x - width } else { at.x }, at.y + i as f64 * height + (height - m.height as f64) / 2.0),
                box_: Area::new(if dir == Dir::Rtl { at.x - width } else { at.x }, at.y + i as f64 * height, width, height),
                rtl: own,
                layout,
            });
            start += part.len() + 1;
        }
        Ok(Block { lines })
    }

    /// Wrapped text drawn on a plain background, for the exports of a guide. Also returns the height
    /// of one line: the image can be cut between lines.
    pub fn text_image(&self, text: &str, width: u32, size: f64, bold: bool, rgb: u32, back: u32) -> std::result::Result<(Frame, u32), String> {
        let line = (size * LINE_HEIGHT).round();
        let units: Vec<u16> = text.encode_utf16().collect();
        let rtl = direction_of(text, Dir::Ltr) == Dir::Rtl;
        let make = || -> Result<(IDWriteTextLayout, u32)> {
            let layout = self.layout(&units, size, bold, rtl, width as f64, 1e6)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line as f32, line as f32 * 0.72)?;
                layout.GetMetrics(&mut m)?;
            }
            Ok((layout, m.lineCount.max(1)))
        };
        let (layout, count) = make().map_err(|e| e.to_string())?;
        let height = count * line as u32;
        let fill = [(back >> 16) as u8, (back >> 8) as u8, back as u8, 255];
        let blank = Frame::from_rgba(width, height, fill.repeat(width as usize * height as usize))?;
        let done = self.paint_on(&blank, |c| {
            unsafe { c.target.DrawTextLayout(vec(pt(0.0, 0.0)), &layout, &c.brush(rgb, 1.0)?, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) };
            Ok(())
        });
        Ok((done.map_err(|e| e.to_string())?, line as u32))
    }

    fn path(&self, fill: bool, draw: impl FnOnce(&ID2D1GeometrySink)) -> Result<ID2D1PathGeometry> {
        unsafe {
            let path = self.d2d.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(if fill { D2D1_FILL_MODE_WINDING } else { D2D1_FILL_MODE_ALTERNATE });
            draw(&sink);
            sink.Close()?;
            Ok(path)
        }
    }

    pub fn polygon(&self, points: &[Point]) -> Result<ID2D1PathGeometry> {
        let points: Vec<_> = points.iter().map(|p| vec(*p)).collect();
        self.path(true, |s| unsafe {
            s.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            s.AddLines(&points[1..]);
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        })
    }

    /// A smooth line through the middles of the points.
    pub fn stroke(&self, points: &[Point]) -> Result<ID2D1PathGeometry> {
        self.path(false, |s| unsafe {
            s.BeginFigure(vec(points[0]), D2D1_FIGURE_BEGIN_HOLLOW);
            for p in points.windows(2).skip(1) {
                s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: vec(p[0]), point2: vec(p[0].mix(p[1], 0.5)) });
            }
            s.AddLine(vec(*points.last().unwrap()));
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        })
    }

    fn icon(&self, icon: Icon) -> Result<ID2D1PathGeometry> {
        if let Some(g) = self.icons.borrow().get(&icon) {
            return Ok(g.clone());
        }
        let segments = svg::parse(icon.data());
        let geometry = self.path(false, |s| unsafe {
            let mut open = false;
            for seg in segments {
                match seg {
                    Seg::Move(p) => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(vec(p), D2D1_FIGURE_BEGIN_HOLLOW);
                        open = true;
                    }
                    Seg::Line(p) => s.AddLine(vec(p)),
                    Seg::Cubic(a, b, c) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: vec(a), point2: vec(b), point3: vec(c) }),
                    Seg::Close => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
        })?;
        self.icons.borrow_mut().insert(icon, geometry.clone());
        Ok(geometry)
    }
}

impl Measure for Gfx {
    fn line_width(&self, line: &str, size: f64) -> f64 {
        self.text_width(line, size, true)
    }
}

pub struct Line {
    pub range: Range<usize>,
    origin: Point,
    pub box_: Area,
    pub rtl: bool,
    layout: IDWriteTextLayout,
}

/// A text annotation ready to draw, and to find the caret in.
pub struct Block {
    pub lines: Vec<Line>,
}

impl Block {
    fn line(&self, pos: usize) -> &Line {
        self.lines.iter().rfind(|l| l.range.start <= pos).unwrap_or(&self.lines[0])
    }

    /// Where the caret stands before the letter at `pos`.
    pub fn caret(&self, pos: usize) -> Area {
        let l = self.line(pos);
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { l.layout.HitTestTextPosition((pos - l.range.start) as u32, false, &mut x, &mut y, &mut m) };
        Area::new(l.origin.x + x as f64, l.box_.y, 0.0, l.box_.h)
    }

    /// The caret position nearest to a point.
    pub fn position(&self, p: Point) -> usize {
        let l = self.lines.iter().find(|l| p.y < l.box_.bottom()).unwrap_or(self.lines.last().unwrap());
        let (mut trailing, mut inside, mut m) = (false.into(), false.into(), DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { l.layout.HitTestPoint((p.x - l.origin.x) as f32, 1.0, &mut trailing, &mut inside, &mut m) };
        let in_line = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
        (l.range.start + in_line as usize).min(l.range.end)
    }

    /// The boxes behind selected text. Mixed text can need several per line.
    pub fn marks(&self, sel: Range<usize>) -> Vec<Area> {
        let mut out = Vec::new();
        for l in &self.lines {
            let (from, to) = (sel.start.max(l.range.start), sel.end.min(l.range.end));
            if from >= to {
                continue;
            }
            let mut boxes = vec![DWRITE_HIT_TEST_METRICS::default(); 32];
            let mut n = 0;
            let start = (from - l.range.start) as u32;
            if unsafe { l.layout.HitTestTextRange(start, (to - from) as u32, l.origin.x as f32, 0.0, Some(&mut boxes), &mut n) }.is_ok() {
                out.extend(boxes[..n as usize].iter().map(|b| Area::new(b.left as f64, l.box_.y, b.width as f64, l.box_.h)));
            }
        }
        out
    }
}

/// Something being drawn on: a window, or an image for export.
pub struct Canvas<'a> {
    pub g: &'a Gfx,
    pub target: &'a ID2D1RenderTarget,
}

impl<'a> Canvas<'a> {
    pub fn new(g: &'a Gfx, target: &'a ID2D1RenderTarget) -> Self {
        // Coloured text edges would look wrong in an exported image.
        unsafe { target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        Self { g, target }
    }

    fn brush(&self, rgb: u32, alpha: f32) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.target.CreateSolidColorBrush(&color(rgb, alpha), None) }
    }

    /// Moves everything drawn from now on.
    pub fn offset(&self, x: f64, y: f64) {
        unsafe { self.target.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x as f32, M32: y as f32 }) };
    }

    pub fn clipped(&self, a: Area, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe {
            self.target.PushAxisAlignedClip(&rect(a), D2D1_ANTIALIAS_MODE_ALIASED);
            let done = draw();
            self.target.PopAxisAlignedClip();
            done
        }
    }

    pub fn clear(&self, rgb: u32) {
        unsafe { self.target.Clear(Some(&color(rgb, 1.0))) };
    }
    pub fn fill(&self, a: Area, rgb: u32, alpha: f32) -> Result<()> {
        unsafe { self.target.FillRectangle(&rect(a), &self.brush(rgb, alpha)?) };
        Ok(())
    }
    pub fn border(&self, a: Area, rgb: u32, alpha: f32, line: f64) -> Result<()> {
        unsafe { self.target.DrawRectangle(&rect(a.grown(-line / 2.0)), &self.brush(rgb, alpha)?, line as f32, None) };
        Ok(())
    }
    pub fn dashed(&self, a: Area, rgb: u32, line: f64) -> Result<()> {
        unsafe { self.target.DrawRectangle(&rect(a), &self.brush(rgb, 1.0)?, line as f32, &self.g.dashed) };
        Ok(())
    }
    pub fn round(&self, a: Area, radius: f64, rgb: u32, alpha: f32) -> Result<()> {
        let r = D2D1_ROUNDED_RECT { rect: rect(a), radiusX: radius as f32, radiusY: radius as f32 };
        unsafe { self.target.FillRoundedRectangle(&r, &self.brush(rgb, alpha)?) };
        Ok(())
    }
    pub fn round_border(&self, a: Area, radius: f64, rgb: u32, line: f64) -> Result<()> {
        let r = D2D1_ROUNDED_RECT { rect: rect(a.grown(-line / 2.0)), radiusX: radius as f32, radiusY: radius as f32 };
        unsafe { self.target.DrawRoundedRectangle(&r, &self.brush(rgb, 1.0)?, line as f32, None) };
        Ok(())
    }
    /// A soft shadow made of a few faint layers.
    pub fn shadow(&self, a: Area, radius: f64, scale: f64) -> Result<()> {
        for i in 1..=6 {
            let grow = i as f64 * scale;
            let b = Area::new(a.x, a.y + 2.0 * scale, a.w, a.h).grown(grow);
            self.round(b, radius + grow, 0, 0.035)?;
        }
        Ok(())
    }
    pub fn dot(&self, c: Point, r: f64, rgb: u32) -> Result<()> {
        let e = D2D1_ELLIPSE { point: vec(c), radiusX: r as f32, radiusY: r as f32 };
        unsafe { self.target.FillEllipse(&e, &self.brush(rgb, 1.0)?) };
        Ok(())
    }
    pub fn ring(&self, c: Point, r: f64, rgb: u32, line: f64) -> Result<()> {
        let e = D2D1_ELLIPSE { point: vec(c), radiusX: r as f32, radiusY: r as f32 };
        unsafe { self.target.DrawEllipse(&e, &self.brush(rgb, 1.0)?, line as f32, None) };
        Ok(())
    }
    pub fn fill_path(&self, path: &ID2D1PathGeometry, rgb: u32) -> Result<()> {
        unsafe { self.target.FillGeometry(path, &self.brush(rgb, 1.0)?, None) };
        Ok(())
    }
    /// One stroke with round ends. Where it crosses itself it does not get darker.
    pub fn stroke_path(&self, path: &ID2D1PathGeometry, rgb: u32, alpha: f32, line: f64) -> Result<()> {
        unsafe { self.target.DrawGeometry(path, &self.brush(rgb, alpha)?, line as f32, &self.g.round) };
        Ok(())
    }

    /// `size` is the side of the icon's box.
    pub fn icon(&self, icon: Icon, center: Point, size: f64, rgb: u32, alpha: f32) -> Result<()> {
        let k = (size / 24.0) as f32;
        let path = self.g.icon(icon)?;
        unsafe {
            let mut before = Matrix3x2::default();
            self.target.GetTransform(&mut before);
            let at = center - pt(size / 2.0, size / 2.0);
            self.target.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x as f32 + before.M31, M32: at.y as f32 + before.M32 });
            let done = self.stroke_path(&path, rgb, alpha, 2.0);
            self.target.SetTransform(&before);
            done
        }
    }

    /// Interface text inside a box, centred from top to bottom.
    pub fn text(&self, text: &str, a: Area, face: Face, rgb: u32) -> Result<()> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = self.g.layout(&units, face.size, face.bold, face.rtl, a.w, a.h)?;
        unsafe {
            layout.SetTextAlignment(match face.align {
                Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if !face.wrap {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            self.target.DrawTextLayout(vec(pt(a.x, a.y)), &layout, &self.brush(rgb, 1.0)?, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }

    pub fn block(&self, block: &Block, rgb: u32) -> Result<()> {
        let brush = self.brush(rgb, 1.0)?;
        for l in &block.lines {
            unsafe { self.target.DrawTextLayout(vec(l.origin), &l.layout, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) };
        }
        Ok(())
    }

    /// `rgba` rows of opaque pixels, as an image this canvas can draw.
    pub fn image(&self, width: u32, height: u32, rgba: &[u8]) -> Result<ID2D1Bitmap> {
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        unsafe { self.target.CreateBitmap(D2D_SIZE_U { width, height }, Some(bgra.as_ptr() as _), width * 4, &props) }
    }
    /// Without smoothing: blocks stay blocks, and pixels stay pixels.
    pub fn draw_image(&self, image: &ID2D1Bitmap, to: Area) {
        unsafe { self.target.DrawBitmap(image, Some(&rect(to)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None) };
    }
}

impl Canvas<'_> {
    /// An image at any size, smoothed.
    pub fn draw_picture(&self, image: &ID2D1Bitmap, to: Area) {
        unsafe { self.target.DrawBitmap(image, Some(&rect(to)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
    }
    /// Part of an image, enlarged without smoothing.
    pub fn draw_part(&self, image: &ID2D1Bitmap, from: Area, to: Area) {
        unsafe { self.target.DrawBitmap(image, Some(&rect(to)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&rect(from))) };
    }
}

/// Runs one frame on a window. Err means the target is lost (for example after a driver restart)
/// and must be made again.
pub fn frame(g: &Gfx, target: &ID2D1HwndRenderTarget, paint: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> {
    let base: ID2D1RenderTarget = target.cast()?;
    unsafe {
        base.BeginDraw();
        base.SetTransform(&Matrix3x2::identity());
        let painted = paint(&Canvas::new(g, &base));
        base.EndDraw(None, None)?;
        painted
    }
}
