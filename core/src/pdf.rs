//! A small PDF writer: images and clickable areas on A4 pages. Texts arrive as images, because the
//! app shapes Arabic with DirectWrite.
use crate::guide::ascii_address;
use crate::objects::Area;
use crate::Frame;

/// Points, 1/72 inch.
pub const PAGE: (f64, f64) = (595.0, 842.0);
pub const MARGIN: f64 = 40.0;
const WIDTH: f64 = PAGE.0 - 2.0 * MARGIN;
const BOTTOM: f64 = PAGE.1 - MARGIN;

/// An RGB image whose rows are compressed as in PNG, which PDF understands as well.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    data: Vec<u8>,
}

impl Image {
    /// From a PNG written by `Frame::to_png`: its data goes over unchanged.
    pub fn from_png(png: &[u8]) -> Option<Self> {
        let number = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
        let (width, height) = (number(16)?, number(20)?);
        // Eight bits, three colours, no interlacing.
        if png.get(24..29)? != [8, 2, 0, 0, 0] {
            return None;
        }
        let (mut at, mut data) = (8, Vec::new());
        while let Some(size) = number(at).map(|n| n as usize) {
            if png.get(at + 4..at + 8)? == b"IDAT" {
                data.extend_from_slice(png.get(at + 8..at + 8 + size)?);
            }
            at += size + 12;
        }
        Some(Self { width, height, data })
    }
    pub fn from_frame(f: &Frame) -> Option<Self> {
        Self::from_png(&f.to_png().ok()?)
    }
}

/// One thing on the way down the pages.
pub enum Piece {
    /// Drawn text: `scale` is its pixels per point. It can be cut between lines of `line` pixels.
    Text { image: Frame, scale: f64, line: u32, link: Option<String> },
    /// A screenshot, made smaller to fit but never larger than 96 dots per inch.
    Shot(Image),
    Gap(f64),
}

#[derive(Default)]
struct Page {
    images: Vec<(usize, Area)>,
    links: Vec<(Area, String)>,
}

/// Lays the groups out one below the other. A group (one step) starts on a new page when it does not
/// fit on the rest of this one but would fit on an empty one.
pub fn write(groups: Vec<Vec<Piece>>) -> Vec<u8> {
    let (mut pages, mut images, mut y) = (vec![Page::default()], Vec::new(), MARGIN);
    let shot_size = |i: &Image| {
        let k = 0.75f64.min(WIDTH / i.width as f64).min((BOTTOM - MARGIN - 90.0) / i.height as f64);
        (i.width as f64 * k, i.height as f64 * k)
    };
    let height = |p: &Piece| match p {
        Piece::Text { image, scale, .. } => image.height as f64 / scale,
        Piece::Shot(i) => shot_size(i).1,
        Piece::Gap(h) => *h,
    };
    for group in groups {
        let total: f64 = group.iter().map(height).sum();
        if y > MARGIN && y + total > BOTTOM && total <= BOTTOM - MARGIN || y > BOTTOM - 120.0 {
            pages.push(Page::default());
            y = MARGIN;
        }
        for piece in group {
            let tall = height(&piece);
            match piece {
                Piece::Gap(h) => y += h,
                Piece::Shot(i) => {
                    if y + tall > BOTTOM {
                        pages.push(Page::default());
                        y = MARGIN;
                    }
                    let (w, h) = shot_size(&i);
                    pages.last_mut().unwrap().images.push((images.len(), Area::new((PAGE.0 - w) / 2.0, y, w, h)));
                    images.push(i);
                    y += h;
                }
                Piece::Text { image, scale, line, link } => {
                    let mut from = 0;
                    while from < image.height {
                        let room = (((BOTTOM - y) * scale / line as f64).floor().max(0.0) as u32) * line;
                        if room == 0 {
                            pages.push(Page::default());
                            y = MARGIN;
                            continue;
                        }
                        let part = room.min(image.height - from);
                        let cut = image.crop(crate::Rect::new(0, from as i32, image.width, part)).ok().and_then(|f| Image::from_frame(&f));
                        let area = Area::new(MARGIN, y, image.width as f64 / scale, part as f64 / scale);
                        let page = pages.last_mut().unwrap();
                        if let Some(cut) = cut {
                            page.images.push((images.len(), area));
                            images.push(cut);
                        }
                        page.links.extend(link.clone().map(|l| (area, l)));
                        y += area.h;
                        from += part;
                    }
                }
            }
        }
    }
    file(&pages, &images)
}

fn file(pages: &[Page], images: &[Image]) -> Vec<u8> {
    let mut out = b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = Vec::new();
    let mut object = |body: &[u8]| {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n", places.len()).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    let stream = |head: String, data: &[u8]| {
        let mut body = format!("<<{head}/Length {}>>\nstream\n", data.len()).into_bytes();
        body.extend(data);
        body.extend(b"\nendstream");
        body
    };
    // 1 catalog, 2 page list, then the images, then two objects per page.
    let first_page = 3 + images.len();
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", first_page + 2 * i)).collect();
    object(b"<</Type/Catalog/Pages 2 0 R>>");
    object(format!("<</Type/Pages/Count {}/Kids[{}]>>", pages.len(), kids.trim_end()).as_bytes());
    for i in images {
        let head = format!(
            "/Type/XObject/Subtype/Image/Width {0}/Height {1}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/FlateDecode/DecodeParms<</Predictor 15/Colors 3/BitsPerComponent 8/Columns {0}>>",
            i.width, i.height
        );
        object(&stream(head, &i.data));
    }
    for (n, page) in pages.iter().enumerate() {
        // PDF counts from the bottom of the page.
        let up = |a: &Area| PAGE.1 - a.bottom();
        let names: String = page.images.iter().map(|(i, _)| format!("/I{i} {} 0 R", 3 + i)).collect();
        let links: String = page
            .links
            .iter()
            .map(|(a, url)| {
                let url = ascii_address(url).replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
                format!("<</Type/Annot/Subtype/Link/Border[0 0 0]/Rect[{:.2} {:.2} {:.2} {:.2}]/A<</S/URI/URI({url})>>>>", a.x, up(a), a.right(), PAGE.1 - a.y)
            })
            .collect();
        let content = first_page + 2 * n + 1;
        object(
            format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<</XObject<<{names}>>>>/Annots[{links}]/Contents {content} 0 R>>", PAGE.0, PAGE.1)
                .as_bytes(),
        );
        let draw: String = page.images.iter().map(|(i, a)| format!("q {:.2} 0 0 {:.2} {:.2} {:.2} cm /I{i} Do Q\n", a.w, a.h, a.x, up(a))).collect();
        object(&stream(String::new(), draw.as_bytes()));
    }
    let start = out.len();
    let mut end = format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1);
    end.extend(places.iter().map(|p| format!("{p:010} 00000 n \n")));
    end += &format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n", places.len() + 1);
    out.extend(end.bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(w: u32, h: u32) -> Frame {
        Frame { width: w, height: h, rgba: (0..w * h).flat_map(|i| [i as u8, 90, 200, 255]).collect() }
    }
    fn text(lines: u32, link: Option<&str>) -> Piece {
        Piece::Text { image: plain(1030, lines * 40), scale: 2.0, line: 40, link: link.map(Into::into) }
    }
    fn count(pdf: &[u8], what: &str) -> usize {
        pdf.windows(what.len()).filter(|w| *w == what.as_bytes()).count()
    }

    #[test]
    fn writes_pages_images_and_links() {
        let shot = || Piece::Shot(Image::from_frame(&plain(1600, 900)).unwrap());
        let groups = (0..4).map(|i| vec![text(1, None), shot(), text(1, (i == 0).then_some("https://a.b/(x)?ب")), Piece::Gap(20.0)]).collect();
        let pdf = write(groups);
        assert_eq!((count(&pdf, "/Type/Page/"), count(&pdf, "/Subtype/Image"), count(&pdf, "/Subtype/Link")), (2, 12, 1));
        assert_eq!(count(&pdf, "/URI(https://a.b/\\(x\\)?%D8%A8)"), 1);
        // Every place in the table points at its object.
        let table = pdf.windows(5).rposition(|w| w == b"xref\n").unwrap();
        let table = pdf[..table].windows(5).rposition(|w| w == b"xref\n").unwrap_or(table);
        let lines = String::from_utf8_lossy(&pdf[table..]).into_owned();
        for (i, l) in lines.lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
            let at: usize = l[..10].parse().unwrap();
            assert!(pdf[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "object {}", i + 1);
        }
        if let Ok(path) = std::env::var("PDF_OUT") {
            std::fs::write(path, &pdf).unwrap();
        }
    }

    #[test]
    fn long_text_continues_on_the_next_page() {
        let pdf = write(vec![vec![text(100, None)]]);
        assert_eq!(count(&pdf, "/Type/Page/"), 3, "100 lines of 20 points, 38 per page");
        assert_eq!(count(&pdf, "/Subtype/Image"), 3);
    }

    #[test]
    fn a_tall_shot_is_made_to_fit() {
        let pdf = write(vec![vec![Piece::Shot(Image::from_frame(&plain(100, 4000)).unwrap())]]);
        assert_eq!(count(&pdf, "/Type/Page/"), 1);
    }
}
