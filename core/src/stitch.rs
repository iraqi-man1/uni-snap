//! Joins pictures of a scrolling page into one long image.
use crate::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The page moved up by so many rows, which were added.
    Moved(u32),
    /// Nothing changed: the end of the page.
    Same,
    /// The new picture does not fit the last one, and was left out.
    Lost,
}

pub struct Stitcher {
    out: Vec<u8>,
    width: u32,
    height: u32,
    rows: Vec<u64>,
    /// Columns at the right that do not count: a scroll bar moves differently from the page.
    ignore: u32,
    last_move: usize,
}

/// Rows both pictures must share.
const OVERLAP: usize = 24;
/// Part of the shared rows that must be the same. The rest allows for a blinking caret or a button
/// that lights up under the pointer.
const ALIKE: f64 = 0.9;

fn hashes(f: &Frame, ignore: u32) -> Vec<u64> {
    let (stride, used) = (f.width as usize * 4, (f.width.saturating_sub(ignore).max(1)) as usize * 4);
    let hash = |row: &[u8]| row[..used].chunks_exact(4).fold(0xcbf29ce484222325u64, |h, p| (h ^ u32::from_le_bytes([p[0], p[1], p[2], 0]) as u64).wrapping_mul(0x100000001b3).rotate_left(5));
    f.rgba.chunks_exact(stride).map(hash).collect()
}

impl Stitcher {
    pub fn new(first: Frame, ignore: u32) -> Self {
        Self { rows: hashes(&first, ignore), width: first.width, height: first.height, out: first.rgba, ignore, last_move: 0 }
    }

    pub fn height(&self) -> u32 {
        (self.out.len() / (self.width as usize * 4)) as u32
    }

    pub fn add(&mut self, new: &Frame) -> Step {
        if (new.width, new.height) != (self.width, self.height) {
            return Step::Lost;
        }
        let (old, now) = (&self.rows, hashes(new, self.ignore));
        if *old == now {
            return Step::Same;
        }
        let h = now.len();
        // Rows that stay in place: a fixed header and footer, or simply empty rows.
        let top = (0..h).take_while(|i| old[*i] == now[*i]).count();
        let bottom = (0..h - top).take_while(|i| old[h - 1 - i] == now[h - 1 - i]).count();
        let end = h - bottom;
        let mut best: Option<(f64, usize)> = None;
        for by in 1..(end - top).saturating_sub(OVERLAP) {
            let n = end - by - top;
            let same = (top..end - by).filter(|i| now[*i] == old[i + by]).count() as f64 / n as f64;
            if same < ALIKE {
                continue;
            }
            // Empty or repeating stretches fit at many places: then the last step decides.
            let far = |x: usize| x.abs_diff(self.last_move);
            if best.is_none_or(|(s, b)| same > s + 1e-9 || (same - s).abs() < 1e-9 && self.last_move > 0 && far(by) < far(b)) {
                best = Some((same, by));
            }
        }
        let Some((_, by)) = best else { return Step::Lost };
        let stride = self.width as usize * 4;
        // The footer is taken away and comes back below the new rows.
        self.out.truncate(self.out.len() - bottom * stride);
        self.out.extend_from_slice(&new.rgba[(end - by) * stride..]);
        self.rows = now;
        self.last_move = by;
        Step::Moved(by as u32)
    }

    pub fn finish(self) -> Frame {
        Frame { width: self.width, height: self.height(), rgba: self.out }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: u32 = 50;

    /// A page in which rows differ, with empty stretches between them.
    fn page(height: u32) -> Frame {
        let row = |y: u32| if y % 40 < 15 { [255, 255, 255, 255].repeat(W as usize) } else { (0..W).flat_map(|x| [(y * 7 + x) as u8, (y >> 3) as u8, (y >> 8) as u8, 255]).collect() };
        Frame { width: W, height, rgba: (0..height).flat_map(row).collect() }
    }
    /// What a window of 200 rows shows, with a header and a footer that stay.
    fn view(p: &Frame, at: u32, header: u32, footer: u32) -> Frame {
        let mut f = p.crop(crate::Rect::new(0, at as i32, W, 200)).unwrap();
        let line = W as usize * 4;
        f.rgba[..header as usize * line].fill(77);
        let n = f.rgba.len();
        f.rgba[n - footer as usize * line..].fill(99);
        f.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        f
    }

    #[test]
    fn joins_a_page_exactly() {
        let p = page(1000);
        let mut s = Stitcher::new(view(&p, 0, 0, 0), 0);
        for at in [90, 180, 300, 330, 480, 640, 800] {
            assert!(matches!(s.add(&view(&p, at, 0, 0)), Step::Moved(_)), "{at}");
        }
        assert_eq!(s.add(&view(&p, 800, 0, 0)), Step::Same);
        assert_eq!(s.finish(), p);
    }

    #[test]
    fn keeps_a_fixed_header_and_footer_once() {
        let p = page(700);
        let mut s = Stitcher::new(view(&p, 0, 20, 30), 0);
        for at in [100, 200, 290, 400, 500] {
            assert!(matches!(s.add(&view(&p, at, 20, 30)), Step::Moved(_)), "{at}");
        }
        let mut want = p.clone();
        let line = W as usize * 4;
        want.rgba[..20 * line].copy_from_slice(&view(&p, 0, 20, 30).rgba[..20 * line]);
        want.rgba[670 * line..].copy_from_slice(&view(&p, 0, 20, 30).rgba[170 * line..]);
        assert_eq!(s.finish(), want);
    }

    #[test]
    fn leaves_out_what_does_not_fit() {
        let p = page(1000);
        let mut s = Stitcher::new(view(&p, 0, 0, 0), 0);
        assert_eq!(s.add(&view(&p, 500, 0, 0)), Step::Lost);
        assert_eq!(s.height(), 200);
        assert_eq!(s.add(&view(&p, 60, 0, 0)), Step::Moved(60), "and goes on from the last good one");
    }

    #[test]
    fn a_scroll_bar_and_a_lit_button_do_not_matter() {
        let p = page(600);
        let mut a = view(&p, 0, 0, 0);
        let mut b = view(&p, 100, 0, 0);
        for (f, bar) in [(&mut a, 10), (&mut b, 60)] {
            for y in bar..bar + 30 {
                f.rgba[(y * W as usize + 49) * 4] = 1;
            }
        }
        (0..5).for_each(|y| b.rgba[((40 + y) * W as usize + 3) * 4] ^= 255);
        let mut s = Stitcher::new(a, 4);
        assert_eq!(s.add(&b), Step::Moved(100));
        assert_eq!(s.height(), 300);
    }
}
