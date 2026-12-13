//! Experimental: Apple Vision as the main screen reader, returning the same `Line`s as Mirage.
//! Not used by the app by default; selected with `veil-replay --reader vision-fast|vision-accurate`.
use super::capture::cgimage_from_frame;
use crate::tiles::{dedupe, join_wrapped, merge_overlaps, stitch, tile_rects, OVERLAP};
use crate::{frame::Frame, Line, Rect};
use objc2::rc::{autoreleasepool, Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{msg_send, Encode, Encoding};
use objc2_foundation::{NSArray, NSDictionary, NSRect, NSString};
use std::ffi::c_void;

#[repr(transparent)]
#[derive(Clone, Copy)]
struct CGImageRef(*mut c_void);
unsafe impl Encode for CGImageRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[]));
}

/// Vision-backed OCR. `accurate` picks the recognition level, `correction` toggles language
/// correction (which can mangle keys and IDs), `tiled` runs per tile of the given grids instead of the whole frame.
#[derive(Clone, Debug)]
pub struct VisionReader {
    pub accurate: bool,
    pub correction: bool,
    pub tiled: bool,
    /// Minimum text height as a fraction of the image height (0 = Vision's default).
    pub min_height: f32,
    /// Integer upscale applied to each tile before recognition (1 = off).
    pub upscale: u32,
    /// Tile overlap as a fraction of the tile (the app default is `tiles::OVERLAP`).
    pub overlap: f32,
    /// Merge sideways-overlapping reads from neighbouring tiles instead of IoU-dedupe.
    pub merge: bool,
    /// Join values that wrap onto a second row into one line (see `tiles::join_wrapped`).
    pub join: bool,
    /// Pin recognition to these languages ("en-US") instead of Vision's default list. Empty = default.
    pub languages: Vec<String>,
    /// Recognition request revision (0 = default).
    pub revision: u32,
}

impl VisionReader {
    pub fn new(accurate: bool) -> Self {
        VisionReader { accurate, correction: false, tiled: false, min_height: 0.0, upscale: 1, overlap: OVERLAP, merge: false, join: false, languages: Vec::new(), revision: 0 }
    }

    fn read_image(&self, img: CGImageRef, area: Rect) -> Result<Vec<Line>, String> {
        autoreleasepool(|_| unsafe {
            let handler_cls = AnyClass::get(c"VNImageRequestHandler").ok_or("no VNImageRequestHandler")?;
            let req_cls = AnyClass::get(c"VNRecognizeTextRequest").ok_or("no VNRecognizeTextRequest")?;
            let opts = NSDictionary::<NSString, AnyObject>::new();
            let h: Allocated<AnyObject> = msg_send![handler_cls, alloc];
            let handler: Retained<AnyObject> = msg_send![h, initWithCGImage: img, options: &*opts];
            let q: Allocated<AnyObject> = msg_send![req_cls, alloc];
            let req: Retained<AnyObject> = msg_send![q, init];
            // VNRequestTextRecognitionLevelAccurate = 0, Fast = 1
            let _: () = msg_send![&req, setRecognitionLevel: if self.accurate { 0isize } else { 1isize }];
            let _: () = msg_send![&req, setUsesLanguageCorrection: Bool::new(self.correction)];
            if self.revision > 0 {
                let _: () = msg_send![&req, setRevision: self.revision as usize];
            }
            if !self.languages.is_empty() {
                let langs: Vec<Retained<NSString>> = self.languages.iter().map(|l| NSString::from_str(l)).collect();
                let arr = NSArray::from_retained_slice(&langs);
                let _: () = msg_send![&req, setRecognitionLanguages: &*arr];
            }
            if self.min_height > 0.0 {
                let _: () = msg_send![&req, setMinimumTextHeight: self.min_height];
            }
            let reqs = NSArray::from_retained_slice(&[req.clone()]);
            let mut err: *mut AnyObject = std::ptr::null_mut();
            let ok: Bool = msg_send![&handler, performRequests: &*reqs, error: &mut err];
            if !ok.as_bool() {
                return Err("vision request failed".into());
            }
            let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&req, results];
            let mut lines = Vec::new();
            for obs in results.iter().flat_map(|r| r.iter()) {
                let cands: Retained<NSArray<AnyObject>> = msg_send![&obs, topCandidates: 1usize];
                let Some(cand) = cands.firstObject() else { continue };
                let s: Retained<NSString> = msg_send![&cand, string];
                let conf: f32 = msg_send![&cand, confidence];
                let n: NSRect = msg_send![&obs, boundingBox];
                // normalized, origin bottom-left, relative to the image
                let rect = Rect::new(
                    area.x + n.origin.x as f32 * area.w,
                    area.y + (1.0 - (n.origin.y + n.size.height) as f32) * area.h,
                    n.size.width as f32 * area.w,
                    n.size.height as f32 * area.h,
                );
                lines.push(Line { text: s.to_string(), rect, score: conf });
            }
            Ok(lines)
        })
    }

    fn read_rect(&self, frame: &Frame, area: Rect) -> Result<Vec<Line>, String> {
        let img = if area.w as u32 == frame.w && area.h as u32 == frame.h && area.x == 0.0 && area.y == 0.0 {
            cgimage_from_frame(frame)
        } else {
            let (x0, y0) = (area.x as u32, area.y as u32);
            let (cw, ch) = (area.w as u32, area.h as u32);
            let mut crop = Frame::new(cw, ch);
            for y in 0..ch {
                let src = (((y0 + y) * frame.w + x0) * 4) as usize;
                let dst = (y * cw * 4) as usize;
                crop.rgba[dst..dst + (cw * 4) as usize].copy_from_slice(&frame.rgba[src..src + (cw * 4) as usize]);
            }
            cgimage_from_frame(&crop)
        };
        let img = img.ok_or("cannot make CGImage")?;
        self.read_image(CGImageRef(img.0), area)
    }

    fn read_rect_scaled(&self, frame: &Frame, area: Rect) -> Result<Vec<Line>, String> {
        if self.upscale <= 1 {
            return self.read_rect(frame, area);
        }
        let (x0, y0, cw, ch) = (area.x as u32, area.y as u32, area.w as u32, area.h as u32);
        let mut crop = Frame::new(cw, ch);
        for y in 0..ch {
            let src = (((y0 + y) * frame.w + x0) * 4) as usize;
            let dst = (y * cw * 4) as usize;
            crop.rgba[dst..dst + (cw * 4) as usize].copy_from_slice(&frame.rgba[src..src + (cw * 4) as usize]);
        }
        let big = Frame::upscale(&crop, self.upscale);
        let img = cgimage_from_frame(&big).ok_or("cannot make CGImage")?;
        self.read_image(CGImageRef(img.0), area)
    }
}

impl crate::pipeline::Ocr for VisionReader {
    fn ocr(&mut self, frame: &Frame, grids: &[(u32, u32)]) -> Result<Vec<Line>, String> {
        if !self.tiled {
            return Ok(self.read_rect(frame, Rect::new(0.0, 0.0, frame.w as f32, frame.h as f32))?);
        }
        let mut lines = Vec::new();
        for tile in grids.iter().flat_map(|g| tile_rects(frame.w, frame.h, *g, self.overlap)) {
            lines.extend(self.read_rect_scaled(frame, tile)?);
        }
        let lines = if self.merge { stitch(merge_overlaps(lines)) } else { stitch(dedupe(lines)) };
        Ok(if self.join { join_wrapped(lines) } else { lines })
    }
}
