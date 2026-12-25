//! Pixelation. Every block becomes one flat colour, so the original pixels are not in the result.
use crate::{Frame, Rect};

/// At most this many samples per side of a block: fast enough to redo while dragging on a 4K screen.
const SAMPLES: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Mosaic {
    pub cols: u32,
    pub rows: u32,
    pub block: u32,
    /// One opaque RGBA colour per block, row by row.
    pub rgba: Vec<u8>,
    /// The covered pixels. The last blocks can reach beyond it.
    pub area: Rect,
}

impl Mosaic {
    /// Every pixel of the covered area. Letting the graphics system enlarge the blocks instead can
    /// put a block's edge one pixel off.
    pub fn pixels(&self) -> Vec<u8> {
        let (w, h, block) = (self.area.w as usize, self.area.h as usize, self.block as usize);
        let mut out = Vec::with_capacity(w * h * 4);
        for (row, colors) in self.rgba.chunks_exact(self.cols as usize * 4).enumerate() {
            let line: Vec<u8> = colors.chunks_exact(4).flat_map(|c| c.repeat(block)).take(w * 4).collect();
            (0..block.min(h - row * block)).for_each(|_| out.extend_from_slice(&line));
        }
        out
    }
}

/// Average colour of each block. Blocks start at the area's corner, and the last ones may be cut
/// off. A cut-off block still averages a full block of the image: the average of a one pixel wide
/// strip would show nearly the original pixels.
pub fn mosaic(src: &Frame, r: Rect, size: f64) -> Option<Mosaic> {
    let block = (size + 0.5).floor().max(2.0) as usize;
    let (w, h) = (src.width as i32, src.height as i32);
    let (x0, y0, x1, y1) = (r.x.max(0), r.y.max(0), r.right().min(w), r.bottom().min(h));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let area = Rect::new(x0, y0, (x1 - x0) as u32, (y1 - y0) as u32);
    let (cols, rows) = ((area.w as usize).div_ceil(block), (area.h as usize).div_ceil(block));
    let step = (block / SAMPLES).max(1);
    let mut rgba = Vec::with_capacity(cols * rows * 4);
    for row in 0..rows {
        for col in 0..cols {
            let left = (x0 as usize + col * block).min(w.saturating_sub(block));
            let top = (y0 as usize + row * block).min(h.saturating_sub(block));
            let (mut sum, mut n) = ([0u32; 3], 0);
            for y in (top..(top + block).min(h)).step_by(step) {
                for x in (left..(left + block).min(w)).step_by(step) {
                    let i = (y * w + x) * 4;
                    (0..3).for_each(|c| sum[c] += src.rgba[i + c] as u32);
                    n += 1;
                }
            }
            rgba.extend(sum.map(|s| ((s + n / 2) / n) as u8));
            rgba.push(255);
        }
    }
    Some(Mosaic { cols: cols as u32, rows: rows as u32, block: block as u32, rgba, area })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src() -> Frame {
        let rgba = (0..50 * 40 * 4u32).map(|i| if i % 4 == 3 { 255 } else { (i * 7919 % 256) as u8 }).collect();
        Frame { width: 50, height: 40, rgba }
    }
    fn average(f: &Frame, x0: usize, y0: usize) -> u8 {
        let sum: u32 = (y0..y0 + 10).flat_map(|y| (x0..x0 + 10).map(move |x| (y * 50 + x) * 4)).map(|i| f.rgba[i] as u32).sum();
        ((sum + 50) / 100) as u8
    }

    #[test]
    fn covers_the_area_with_opaque_colours() {
        let m = mosaic(&src(), Rect::new(10, 5, 25, 20), 10.0).unwrap();
        assert_eq!((m.cols, m.rows, m.block, m.area), (3, 2, 10, Rect::new(10, 5, 25, 20)));
        assert!(m.rgba.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn never_shows_a_strip_of_nearly_original_pixels() {
        // The last column is one pixel wide, the last row too. Both average a whole block.
        let f = src();
        let m = mosaic(&f, Rect::new(10, 5, 21, 21), 10.0).unwrap();
        assert_eq!(m.rgba[2 * 4], average(&f, 30, 5));
        assert_eq!(m.rgba[8 * 4], average(&f, 30, 25));
        // At the image's own edge the whole block is taken from further in.
        assert_eq!(mosaic(&f, Rect::new(49, 39, 1, 1), 10.0).unwrap().rgba[0], average(&f, 40, 30));
    }

    #[test]
    fn fills_whole_blocks_up_to_the_edge() {
        let m = mosaic(&src(), Rect::new(10, 5, 21, 13), 10.0).unwrap();
        let pixels = m.pixels();
        assert_eq!(pixels.len(), 21 * 13 * 4);
        for (i, p) in pixels.chunks(4).enumerate() {
            let block = (i / 21 / 10) * 3 + i % 21 / 10;
            assert_eq!(p, &m.rgba[block * 4..block * 4 + 4]);
        }
    }

    #[test]
    fn stays_inside_the_image() {
        assert_eq!(mosaic(&src(), Rect::new(-5, 30, 20, 100), 10.0).unwrap().area, Rect::new(0, 30, 15, 10));
        assert_eq!(mosaic(&src(), Rect::new(60, 0, 5, 5), 10.0), None);
    }
}
