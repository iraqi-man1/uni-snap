//! Annotations on a canvas. The screen and the export use this same code, so they always match.
use crate::gfx::{Align, Block, Canvas, Face, Gfx};
use snap_core::objects::{Annotation, Area, List, Shape};
use snap_core::pixelate::mosaic;
use snap_core::{arrow, Frame, Point, Rect};
use std::rc::Rc;
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1PathGeometry};

const HIGHLIGHT_ALPHA: f32 = 0.4;

enum Ready {
    Path(ID2D1PathGeometry),
    Text(Block),
    Blocks(ID2D1Bitmap, Rect),
}

/// Prepared shapes of the objects drawn last time, so a drag redoes only what it changes.
/// Images belong to one canvas, so each window has its own cache.
#[derive(Default)]
pub struct Cache(Vec<(Rc<Annotation>, Ready)>);

fn prepare(c: &Canvas, o: &Annotation, src: &Frame) -> Result<Option<Ready>> {
    Ok(Some(match &o.shape {
        Shape::Arrow { start, tip, .. } => {
            let middle = o.middle().unwrap_or(*start);
            Ready::Path(c.g.polygon(&arrow::outline(*start, middle, *tip, o.width).points)?)
        }
        Shape::Highlight(points) => Ready::Path(c.g.stroke(points)?),
        Shape::Text { at, text } => Ready::Text(c.g.block(text, *at, o.width)?),
        Shape::Pixelate(r) => match mosaic(src, *r, o.width) {
            Some(m) => Ready::Blocks(c.image(m.area.w, m.area.h, &m.pixels())?, m.area),
            None => return Ok(None),
        },
        Shape::Rect(_) | Shape::Cover(_) | Shape::Step { .. } => return Ok(None),
    }))
}

fn draw(c: &Canvas, o: &Annotation, ready: Option<&Ready>) -> Result<()> {
    match (&o.shape, ready) {
        (Shape::Rect(r), _) => {
            // The line lies inside the edge, on whole pixels.
            let line = o.width.round().min(r.w as f64 / 2.0).min(r.h as f64 / 2.0);
            c.border(Area::from(*r), o.color, 1.0, line)
        }
        // Whole pixels and no transparency: nothing of what is below can be left.
        (Shape::Cover(r), _) => c.clipped(Area::from(*r), || c.fill(Area::from(*r).grown(1.0), o.color, 1.0)),
        (Shape::Step { at, n }, _) => step(c, *at, *n, o),
        (Shape::Highlight(_), Some(Ready::Path(p))) => c.stroke_path(p, o.color, HIGHLIGHT_ALPHA, o.width),
        (_, Some(Ready::Path(p))) => c.fill_path(p, o.color),
        (_, Some(Ready::Text(b))) => c.block(b, o.color),
        (_, Some(Ready::Blocks(image, area))) => {
            c.draw_image(image, Area::from(*area));
            Ok(())
        }
        _ => Ok(()),
    }
}

/// A numbered circle with a light rim, so it stands out on any background.
fn step(c: &Canvas, at: Point, n: u32, o: &Annotation) -> Result<()> {
    let r = o.width / 2.0;
    c.dot(at, r, 0xffffff)?;
    c.dot(at, r * 0.9, o.color)?;
    let digits = n.to_string();
    let size = o.width * if digits.len() < 3 { 0.56 } else { 0.42 };
    let face = Face { size, bold: true, align: Align::Center, rtl: false, wrap: false };
    c.text(&digits, Area::new(at.x - r, at.y - r, o.width, o.width), face, 0xffffff)
}

/// Draws objects as they are now. A point comes with an arrow whose spring still runs.
pub fn objects(c: &Canvas, list: Vec<(Rc<Annotation>, Option<Point>)>, src: &Frame, cache: &mut Cache) -> Result<()> {
    let mut old = std::mem::take(&mut cache.0);
    for (o, moving) in list {
        if let (Shape::Arrow { start, tip, .. }, Some(m)) = (&o.shape, moving) {
            c.fill_path(&c.g.polygon(&arrow::outline(*start, m, *tip, o.width).points)?, o.color)?;
            continue;
        }
        let ready = match old.iter().position(|(k, _)| Rc::ptr_eq(k, &o)) {
            Some(i) => Some(old.swap_remove(i).1),
            None => prepare(c, &o, src)?,
        };
        draw(c, &o, ready.as_ref())?;
        if let Some(r) = ready {
            cache.0.push((o, r));
        }
    }
    Ok(())
}

/// The finished image: the frozen pixels of the area with every object in its settled shape.
pub fn flatten(g: &Gfx, src: &Frame, area: Rect, list: &List) -> std::result::Result<Frame, String> {
    let image = src.crop(area)?;
    if list.is_empty() {
        return Ok(image);
    }
    g.paint_on(&image, |c| {
        c.offset(-area.x as f64, -area.y as f64);
        objects(c, list.iter().map(|o| (o.clone(), None)).collect(), src, &mut Cache::default())
    })
    .map_err(|e| e.to_string())
}
