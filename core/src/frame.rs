use crate::Rect;

/// A frozen image of one monitor: tightly packed, opaque RGBA rows, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// From the BGRA rows Windows returns. Alpha is undefined there, so it is set to opaque.
    pub fn from_bgra(width: u32, height: u32, mut data: Vec<u8>) -> Result<Self, String> {
        if data.len() != width as usize * height as usize * 4 {
            return Err(format!("{} bytes do not fit {width}x{height}", data.len()));
        }
        for px in data.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        Ok(Self { width, height, rgba: data })
    }

    /// From RGBA rows. Alpha is set to opaque.
    pub fn from_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Result<Self, String> {
        if width == 0 || height == 0 || rgba.len() as u64 != width as u64 * height as u64 * 4 {
            return Err(format!("{} bytes do not fit {width}x{height}", rgba.len()));
        }
        rgba.chunks_exact_mut(4).for_each(|px| px[3] = 255);
        Ok(Self { width, height, rgba })
    }

    /// Reads a PNG written by `to_png`.
    pub fn from_png(data: &[u8]) -> Result<Self, String> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().map_err(|e| e.to_string())?;
        let mut rgb = vec![0; reader.output_buffer_size().ok_or("too large")?];
        let info = reader.next_frame(&mut rgb).map_err(|e| e.to_string())?;
        if (info.color_type, info.bit_depth) != (png::ColorType::Rgb, png::BitDepth::Eight) {
            return Err("not one of our images".into());
        }
        let rgba = rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        Ok(Self { width: info.width, height: info.height, rgba })
    }

    /// Images one below the other, centred on `back` (0xRRGGBB).
    pub fn stacked(parts: &[Frame], gap: u32, back: u32) -> Frame {
        let width = parts.iter().map(|p| p.width).max().unwrap_or(1) + 2 * gap;
        let height = parts.iter().map(|p| p.height + gap).sum::<u32>() + gap;
        let fill = [(back >> 16) as u8, (back >> 8) as u8, back as u8, 255];
        let mut rgba = fill.repeat(width as usize * height as usize);
        let mut top = gap as usize;
        for p in parts {
            let left = (width - p.width) as usize / 2;
            for (y, row) in p.rgba.chunks_exact(p.width as usize * 4).enumerate() {
                let at = ((top + y) * width as usize + left) * 4;
                rgba[at..at + row.len()].copy_from_slice(row);
            }
            top += (p.height + gap) as usize;
        }
        Frame { width, height, rgba }
    }

    /// Made smaller to fit, by averaging. Never made larger.
    pub fn shrunk(&self, most: (u32, u32)) -> Frame {
        let k = (most.0 as f64 / self.width as f64).min(most.1 as f64 / self.height as f64);
        if k >= 1.0 {
            return self.clone();
        }
        let (w, h) = (((self.width as f64 * k) as u32).max(1), ((self.height as f64 * k) as u32).max(1));
        let part = |i: u32, n: u32, all: u32| {
            let from = (i as u64 * all as u64 / n as u64) as usize;
            from..((i as u64 + 1) * all as u64 / n as u64).max(from as u64 + 1) as usize
        };
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut n) = ([0u32; 3], 0);
                for sy in part(y, h, self.height) {
                    for sx in part(x, w, self.width) {
                        let i = (sy * self.width as usize + sx) * 4;
                        (0..3).for_each(|c| sum[c] += self.rgba[i + c] as u32);
                        n += 1;
                    }
                }
                rgba.extend(sum.map(|s| (s / n) as u8));
                rgba.push(255);
            }
        }
        Frame { width: w, height: h, rgba }
    }

    /// An exact copy of the pixels in `r` (relative to this frame). A rectangle that leaves the
    /// frame is an error, never a silently smaller image.
    pub fn crop(&self, r: Rect) -> Result<Frame, String> {
        let inside = r.x >= 0
            && r.y >= 0
            && r.w > 0
            && r.h > 0
            && r.x as u64 + r.w as u64 <= self.width as u64
            && r.y as u64 + r.h as u64 <= self.height as u64;
        if !inside {
            return Err(format!("{r:?} is outside {}x{}", self.width, self.height));
        }
        let stride = self.width as usize * 4;
        let (x, len) = (r.x as usize * 4, r.w as usize * 4);
        let mut rgba = Vec::with_capacity(len * r.h as usize);
        for row in self.rgba.chunks_exact(stride).skip(r.y as usize).take(r.h as usize) {
            rgba.extend_from_slice(&row[x..x + len]);
        }
        Ok(Frame { width: r.w, height: r.h, rgba })
    }

    /// PNG without an alpha channel and without any metadata.
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let rgb: Vec<u8> = self.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.width, self.height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pixel holds its own coordinates, so a shift of one pixel is caught.
    fn pattern(w: u32, h: u32) -> Frame {
        let rgba = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, ((x >> 8) << 4 | (y >> 8)) as u8, 255]))
            .collect();
        Frame { width: w, height: h, rgba }
    }

    #[test]
    fn converts_bgra_and_forces_opaque() {
        let f = Frame::from_bgra(2, 1, vec![1, 2, 3, 0, 4, 5, 6, 9]).unwrap();
        assert_eq!(f.rgba, [3, 2, 1, 255, 6, 5, 4, 255]);
        assert!(Frame::from_bgra(2, 2, vec![0; 4]).is_err());
        assert_eq!(Frame::from_rgba(1, 1, vec![1, 2, 3, 0]).unwrap().rgba, [1, 2, 3, 255]);
        assert!(Frame::from_rgba(2, 1, vec![0; 4]).is_err());
        assert!(Frame::from_rgba(0, 0, vec![]).is_err());
    }

    #[test]
    fn crop_is_pixel_exact() {
        let f = pattern(700, 500);
        let r = Rect::new(301, 257, 333, 201);
        let c = f.crop(r).unwrap();
        assert_eq!((c.width, c.height), (333, 201));
        for (i, px) in c.rgba.chunks_exact(4).enumerate() {
            let (x, y) = (301 + i as u32 % 333, 257 + i as u32 / 333);
            assert_eq!(px, [x as u8, y as u8, ((x >> 8) << 4 | (y >> 8)) as u8, 255]);
        }
        assert_eq!(f.crop(Rect::new(0, 0, 700, 500)).unwrap(), f);
    }

    #[test]
    fn crop_outside_the_frame_is_an_error() {
        let f = pattern(10, 10);
        for r in [
            Rect::new(-1, 0, 5, 5),
            Rect::new(0, 0, 11, 1),
            Rect::new(5, 5, 6, 1),
            Rect::new(0, 0, 0, 5),
            Rect::new(i32::MAX, 0, u32::MAX, 1),
        ] {
            assert!(f.crop(r).is_err(), "{r:?}");
        }
    }

    #[test]
    fn shrinks_to_fit() {
        let f = pattern(400, 100);
        let s = f.shrunk((200, 200));
        assert_eq!((s.width, s.height, s.rgba.len()), (200, 50, 40000));
        assert_eq!(f.shrunk((1000, 1000)), f);
        assert_eq!((pattern(1000, 1).shrunk((10, 10)).height), 1);
    }

    #[test]
    fn stacks_images() {
        let (a, b) = (pattern(4, 2), pattern(2, 1));
        let s = Frame::stacked(&[a.clone(), b.clone()], 1, 0x102030);
        assert_eq!((s.width, s.height), (6, 6));
        assert_eq!(s.crop(Rect::new(1, 1, 4, 2)).unwrap(), a);
        assert_eq!(s.crop(Rect::new(2, 4, 2, 1)).unwrap(), b);
        assert_eq!(s.rgba[..4], [0x10, 0x20, 0x30, 255]);
    }

    #[test]
    fn png_round_trip_keeps_every_pixel() {
        let f = pattern(301, 97);
        let png = f.to_png().unwrap();
        assert_eq!(Frame::from_png(&png).unwrap(), f);
        let mut reader = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (301, 97));
        let rgba: Vec<u8> = buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        assert_eq!(rgba, f.rgba);
    }
}
