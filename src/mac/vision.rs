//! Apple Vision text reading. Used only to place private values inside a line Mirage already
//! flagged: Mirage says which lines hold private info, Vision says where each character sits.
use super::capture::cgimage_from_frame;
use crate::pii::{self, Kinds};
use crate::{frame::Frame, Rect};
use objc2::rc::{autoreleasepool, Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{msg_send, Encode, Encoding};
use objc2_foundation::{NSArray, NSDictionary, NSRange, NSRect, NSString};
use std::ffi::c_void;

#[link(name = "Vision", kind = "framework")]
extern "C" {}

#[repr(transparent)]
#[derive(Clone, Copy)]
struct CGImageRef(*mut c_void);
unsafe impl Encode for CGImageRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[]));
}

/// What Vision read inside one line box.
pub struct Read {
    /// Frame-space boxes of every private value Vision found.
    pub boxes: Vec<Rect>,
    /// Kinds of private info in Vision's text (see `pii::detect`).
    pub kinds: Vec<&'static str>,
    /// Number of private values.
    pub spans: usize,
}

fn utf16_range(s: &str, r: &std::ops::Range<usize>) -> NSRange {
    let start = s[..r.start].encode_utf16().count();
    let len = s[r.clone()].encode_utf16().count();
    NSRange::new(start, len)
}

/// Read the text inside `r` with Vision and box its private values. None if Vision fails or reads nothing.
pub fn read(f: &Frame, r: Rect, kinds: &Kinds) -> Option<Read> {
    let c = r.pad(4.0);
    let x0 = c.x.floor().max(0.0) as u32;
    let y0 = c.y.floor().max(0.0) as u32;
    let x1 = (c.right().ceil().max(0.0) as u32).min(f.w);
    let y1 = (c.bottom().ceil().max(0.0) as u32).min(f.h);
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return None;
    }
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut crop = Frame::new(cw, ch);
    for y in 0..ch {
        let src = (((y0 + y) * f.w + x0) * 4) as usize;
        let dst = (y * cw * 4) as usize;
        crop.rgba[dst..dst + (cw * 4) as usize].copy_from_slice(&f.rgba[src..src + (cw * 4) as usize]);
    }
    let img = cgimage_from_frame(&crop)?;
    autoreleasepool(|_| unsafe {
        let handler_cls = AnyClass::get(c"VNImageRequestHandler")?;
        let req_cls = AnyClass::get(c"VNRecognizeTextRequest")?;
        let opts = NSDictionary::<NSString, AnyObject>::new();
        let h: Allocated<AnyObject> = msg_send![handler_cls, alloc];
        let handler: Retained<AnyObject> = msg_send![h, initWithCGImage: CGImageRef(img.0), options: &*opts];
        let q: Allocated<AnyObject> = msg_send![req_cls, alloc];
        let req: Retained<AnyObject> = msg_send![q, init];
        let _: () = msg_send![&req, setRecognitionLevel: 0isize]; // accurate
        let _: () = msg_send![&req, setUsesLanguageCorrection: Bool::NO];
        let reqs = NSArray::from_retained_slice(&[req.clone()]);
        let mut err: *mut AnyObject = std::ptr::null_mut();
        let ok: Bool = msg_send![&handler, performRequests: &*reqs, error: &mut err];
        if !ok.as_bool() {
            return None;
        }
        let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&req, results];
        let results = results?;
        if results.is_empty() {
            return None;
        }
        let mut out = Read { boxes: Vec::new(), kinds: Vec::new(), spans: 0 };
        for obs in results.iter() {
            let cands: Retained<NSArray<AnyObject>> = msg_send![&obs, topCandidates: 1usize];
            let Some(cand) = cands.firstObject() else { continue };
            let s: Retained<NSString> = msg_send![&cand, string];
            let text = s.to_string();
            for k in pii::detect_with(&text, kinds) {
                if !out.kinds.contains(&k) {
                    out.kinds.push(k);
                }
            }
            for span in pii::spans_with(&text, kinds) {
                out.spans += 1;
                let mut e: *mut AnyObject = std::ptr::null_mut();
                let bb: Option<Retained<AnyObject>> = msg_send![&cand, boundingBoxForRange: utf16_range(&text, &span), error: &mut e];
                let Some(bb) = bb else { return None };
                let n: NSRect = msg_send![&bb, boundingBox];
                // normalized, origin bottom-left, relative to the crop
                let bx = x0 as f32 + n.origin.x as f32 * cw as f32;
                let by = y0 as f32 + (1.0 - (n.origin.y + n.size.height) as f32) * ch as f32;
                out.boxes.push(Rect::new(bx, by, n.size.width as f32 * cw as f32, n.size.height as f32 * ch as f32));
            }
        }
        Some(out)
    })
}
