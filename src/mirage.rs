//! Safe wrapper over the Cactus engine's C ABI (statically linked), Mirage vision only.
use crate::frame::Frame;
use crate::tiles::{dedupe, map_box, stitch, tile_rects, OVERLAP};
use crate::Line;
use std::ffi::{c_char, c_int, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

extern "C" {
    fn cactus_load(cact: *const u8, n: u64) -> c_int;
    fn cactus_models() -> c_int;
    fn cactus_last_error() -> *const c_char;
    fn cactus_set_threads(threads: c_int);
    fn cactus_describe(rgb: *const u8, width: c_int, height: c_int, options: *const c_char, language: *const c_char,
                       keywords: *const c_char, out: *mut c_char, out_capacity: c_int) -> c_int;
}

const CACTUS_VISION: c_int = 4;
pub const THREADS: i32 = 4;
static LOADED: AtomicBool = AtomicBool::new(false);

fn last_error() -> String {
    unsafe {
        let p = cactus_last_error();
        if p.is_null() { "unknown engine error".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
    }
}

/// The engine holds global state, so only one `Mirage` may exist per process.
pub struct Mirage {
    out: Vec<u8>,
}

impl Mirage {
    pub fn load(weights: &Path) -> Result<Mirage, String> {
        if LOADED.swap(true, Ordering::SeqCst) {
            return Err("Mirage is already loaded in this process".into());
        }
        let data = std::fs::read(weights).map_err(|e| {
            LOADED.store(false, Ordering::SeqCst);
            format!("cannot read {}: {e}", weights.display())
        })?;
        unsafe {
            cactus_set_threads(THREADS);
            if cactus_load(data.as_ptr(), data.len() as u64) < 0 {
                LOADED.store(false, Ordering::SeqCst);
                return Err(last_error());
            }
            if cactus_models() & CACTUS_VISION == 0 {
                LOADED.store(false, Ordering::SeqCst);
                return Err("weights are not a Mirage vision model".into());
            }
        }
        Ok(Mirage { out: vec![0; 4 << 20] })
    }

    /// Run `cactus_describe` on packed RGB and parse the JSON result.
    pub fn describe(&mut self, rgb: &[u8], w: u32, h: u32, options: &str) -> Result<serde_json::Value, String> {
        if w == 0 || h == 0 || rgb.len() != (w * h * 3) as usize {
            return Err(format!("bad image {w}x{h} with {} bytes", rgb.len()));
        }
        let opts = CString::new(options).map_err(|e| e.to_string())?;
        let code = unsafe {
            cactus_describe(rgb.as_ptr(), w as c_int, h as c_int, opts.as_ptr(), std::ptr::null(), std::ptr::null(),
                            self.out.as_mut_ptr() as *mut c_char, self.out.len() as c_int)
        };
        if code < 0 {
            return Err(last_error());
        }
        let text = CStr::from_bytes_until_nul(&self.out).map_err(|e| e.to_string())?;
        serde_json::from_slice(text.to_bytes()).map_err(|e| format!("bad engine JSON: {e}"))
    }

    /// Tiled OCR over a frame. Boxes come back in frame pixels, duplicates merged.
    pub fn ocr(&mut self, frame: &Frame, grids: &[(u32, u32)]) -> Result<Vec<Line>, String> {
        let mut lines = Vec::new();
        for tile in grids.iter().flat_map(|g| tile_rects(frame.w, frame.h, *g, OVERLAP)) {
            let (rgb, w, h) = frame.rgb_crop(tile);
            let v = self.describe(&rgb, w, h, r#"{"sections":["text"],"text_conf":0.15,"max_text_lines":400}"#)?;
            for t in v.get("text").and_then(|t| t.as_array()).into_iter().flatten() {
                let (Some(s), Some(b)) = (t.get("string").and_then(|s| s.as_str()), t.get("bbox").and_then(|b| b.as_array())) else { continue };
                if b.len() != 4 {
                    continue;
                }
                let bb = [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or(0.0) as f32);
                let score = t.get("score").and_then(|s| s.as_f64()).unwrap_or(0.0) as f32;
                lines.push(Line { text: s.to_string(), rect: map_box(bb, tile), score });
            }
        }
        Ok(stitch(dedupe(lines)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs vendor/mirage.cact; run with --ignored"]
    fn ocr_reads_spike_fixture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mirage::load(&root.join("vendor/mirage.cact")).unwrap();
        let f = Frame::from_png(&root.join("tests/fixtures/pii_18px.png")).unwrap();
        let t = std::time::Instant::now();
        let lines = m.ocr(&f, &[(2, 2)]).unwrap();
        eprintln!("{} lines in {:?}: {:?}", lines.len(), t.elapsed(), lines.iter().map(|l| &l.text).collect::<Vec<_>>());
        assert!(lines.iter().any(|l| l.text.contains("rahul.sharma@acmecorp.com")));
        let email = lines.iter().find(|l| l.text.contains("@acmecorp")).unwrap();
        // drawn at x=120, y≈80 in a 1920x1080 image
        assert!((100.0..140.0).contains(&email.rect.x) && (60.0..110.0).contains(&email.rect.y), "{:?}", email.rect);
        assert!(Mirage::load(&root.join("vendor/mirage.cact")).is_err(), "second load must fail");
    }
}
