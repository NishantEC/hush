//! RGBA frame buffer and the mosaic used to redact it.
use crate::Rect;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    /// Row-major RGBA8, 4 bytes per pixel, no row padding.
    pub rgba: Vec<u8>,
}

pub const BLOCK: u32 = 12;
pub const PAUSE_BLOCK: u32 = 40;

impl Frame {
    pub fn new(w: u32, h: u32) -> Self {
        Frame { w, h, rgba: vec![0; (w * h * 4) as usize] }
    }

    fn clamp(&self, r: Rect) -> (u32, u32, u32, u32) {
        let x0 = r.x.floor().max(0.0).min(self.w as f32) as u32;
        let y0 = r.y.floor().max(0.0).min(self.h as f32) as u32;
        let x1 = r.right().ceil().max(0.0).min(self.w as f32) as u32;
        let y1 = r.bottom().ceil().max(0.0).min(self.h as f32) as u32;
        (x0, y0, x1, y1)
    }

    /// Packed RGB bytes of a sub-rectangle, for Mirage. Returns (bytes, width, height).
    pub fn rgb_crop(&self, r: Rect) -> (Vec<u8>, u32, u32) {
        let (x0, y0, x1, y1) = self.clamp(r);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for y in y0..y1 {
            let row = ((y * self.w + x0) * 4) as usize;
            for px in self.rgba[row..row + (w * 4) as usize].chunks_exact(4) {
                out.extend_from_slice(&px[..3]);
            }
        }
        (out, w, h)
    }

    /// Replace each block inside `r` with its average colour, darkened by `dim` (0..1).
    pub fn mosaic(&mut self, r: Rect, block: u32, dim: f32) {
        let (x0, y0, x1, y1) = self.clamp(r);
        let keep = 1.0 - dim;
        let mut by = y0;
        while by < y1 {
            let bh = block.min(y1 - by);
            let mut bx = x0;
            while bx < x1 {
                let bw = block.min(x1 - bx);
                let mut sum = [0u64; 3];
                for y in by..by + bh {
                    for x in bx..bx + bw {
                        let i = ((y * self.w + x) * 4) as usize;
                        for c in 0..3 {
                            sum[c] += self.rgba[i + c] as u64;
                        }
                    }
                }
                let n = (bw * bh) as u64;
                let avg: Vec<u8> = sum.iter().map(|s| ((*s / n) as f32 * keep) as u8).collect();
                for y in by..by + bh {
                    for x in bx..bx + bw {
                        let i = ((y * self.w + x) * 4) as usize;
                        self.rgba[i..i + 3].copy_from_slice(&avg);
                        self.rgba[i + 3] = 255;
                    }
                }
                bx += bw;
            }
            by += bh;
        }
    }

    /// Whole-frame heavy mosaic used when redaction is paused or stale.
    pub fn pause_all(&mut self) {
        let r = Rect::new(0.0, 0.0, self.w as f32, self.h as f32);
        self.mosaic(r, PAUSE_BLOCK, 0.45);
    }

    /// Fraction of sampled pixels that differ noticeably from `other` (1.0 if sizes differ).
    pub fn diff_fraction(&self, other: &Frame) -> f32 {
        if self.w != other.w || self.h != other.h {
            return 1.0;
        }
        let step = 4 * 7; // every 7th pixel
        let (mut n, mut diff) = (0u32, 0u32);
        let mut i = 0;
        while i + 3 < self.rgba.len() {
            n += 1;
            let d: i32 = (0..3).map(|c| (self.rgba[i + c] as i32 - other.rgba[i + c] as i32).abs()).sum();
            if d > 24 {
                diff += 1;
            }
            i += step;
        }
        if n == 0 { 0.0 } else { diff as f32 / n as f32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> Frame {
        let mut f = Frame::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                f.rgba[i..i + 4].copy_from_slice(&[(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x + y) % 256) as u8, 255]);
            }
        }
        f
    }

    #[test]
    fn mosaic_changes_only_inside_rect() {
        let orig = gradient(100, 80);
        let mut f = orig.clone();
        f.mosaic(Rect::new(20.0, 20.0, 30.0, 25.0), BLOCK, 0.15);
        for y in 0..80u32 {
            for x in 0..100u32 {
                let i = ((y * 100 + x) * 4) as usize;
                let inside = (20..50).contains(&x) && (20..45).contains(&y);
                if !inside {
                    assert_eq!(f.rgba[i..i + 4], orig.rgba[i..i + 4], "outside pixel {x},{y} changed");
                }
            }
        }
        // inside: every pixel of a block shares one colour
        let p = |x: u32, y: u32| f.rgba[((y * 100 + x) * 4) as usize..((y * 100 + x) * 4 + 3) as usize].to_vec();
        assert_eq!(p(20, 20), p(31, 31));
        assert_ne!(p(20, 20), orig.rgba[((20 * 100 + 20) * 4) as usize..((20 * 100 + 20) * 4 + 3) as usize].to_vec());
    }

    #[test]
    fn mosaic_clamps_out_of_bounds() {
        let mut f = gradient(50, 50);
        f.mosaic(Rect::new(-20.0, 40.0, 200.0, 100.0), BLOCK, 0.0);
        f.mosaic(Rect::new(500.0, 500.0, 10.0, 10.0), BLOCK, 0.0);
    }

    #[test]
    fn rgb_crop_size() {
        let f = gradient(100, 80);
        let (b, w, h) = f.rgb_crop(Rect::new(10.0, 5.0, 30.0, 20.0));
        assert_eq!((w, h, b.len()), (30, 20, 30 * 20 * 3));
        assert_eq!(&b[..3], &f.rgba[((5 * 100 + 10) * 4) as usize..((5 * 100 + 10) * 4 + 3) as usize]);
    }

    #[test]
    fn diff_fraction_detects_change() {
        let a = gradient(200, 100);
        let mut b = a.clone();
        assert_eq!(a.diff_fraction(&b), 0.0);
        b.mosaic(Rect::new(0.0, 0.0, 200.0, 50.0), 20, 0.5);
        assert!(a.diff_fraction(&b) > 0.2);
    }
}

impl Frame {
    /// Average `k`×`k` blocks into one pixel (what the app's point-size capture of a 2x screen looks like).
    pub fn downsample(src: &Frame, k: u32) -> Frame {
        let (w, h) = (src.w / k, src.h / k);
        let mut out = Frame::new(w, h);
        let n = k * k;
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 4];
                for dy in 0..k {
                    for dx in 0..k {
                        let i = (((y * k + dy) * src.w + x * k + dx) * 4) as usize;
                        for c in 0..4 { acc[c] += src.rgba[i + c] as u32; }
                    }
                }
                let o = ((y * w + x) * 4) as usize;
                for c in 0..4 { out.rgba[o + c] = ((acc[c] + n / 2) / n) as u8; }
            }
        }
        out
    }

    /// Bilinear upscale by an integer factor (small text reads better when each glyph has more pixels).
    pub fn upscale(src: &Frame, k: u32) -> Frame {
        let (w, h) = (src.w * k, src.h * k);
        let mut out = Frame::new(w, h);
        let kf = k as f32;
        for y in 0..h {
            let fy = ((y as f32 + 0.5) / kf - 0.5).clamp(0.0, (src.h - 1) as f32);
            let (y0, ty) = (fy.floor() as u32, fy - fy.floor());
            let y1 = (y0 + 1).min(src.h - 1);
            for x in 0..w {
                let fx = ((x as f32 + 0.5) / kf - 0.5).clamp(0.0, (src.w - 1) as f32);
                let (x0, tx) = (fx.floor() as u32, fx - fx.floor());
                let x1 = (x0 + 1).min(src.w - 1);
                let px = |xx: u32, yy: u32, c: usize| src.rgba[((yy * src.w + xx) * 4) as usize + c] as f32;
                let o = ((y * w + x) * 4) as usize;
                for c in 0..4 {
                    let top = px(x0, y0, c) * (1.0 - tx) + px(x1, y0, c) * tx;
                    let bot = px(x0, y1, c) * (1.0 - tx) + px(x1, y1, c) * tx;
                    out.rgba[o + c] = (top * (1.0 - ty) + bot * ty + 0.5) as u8;
                }
            }
        }
        out
    }

    /// Decode a PNG (RGB or RGBA, 8-bit) into a frame. Used by tests and the replay tool.
    pub fn from_png(path: &std::path::Path) -> Result<Frame, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut dec = png::Decoder::new(std::io::BufReader::new(file));
        dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; reader.output_buffer_size().ok_or("png too large")?];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            other => return Err(format!("unsupported png colour type {other:?}")),
        };
        Ok(Frame { w: info.width, h: info.height, rgba })
    }

    /// Encode as PNG (used to save replay output for inspection).
    pub fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), self.w, self.h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut w| w.write_image_data(&self.rgba)).map_err(|e| e.to_string())
    }
}
