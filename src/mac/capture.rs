//! Screen capture with ScreenCaptureKit (macOS 14+), excluding Pixie's own windows,
//! scaled to the display's point size. Plus Frame ⇄ CGImage helpers.
use super::ffi::*;
use crate::frame::Frame;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::msg_send;
use objc2_foundation::{NSArray, NSError};
use std::sync::mpsc;
use std::time::Duration;

/// What to capture: one display, minus Pixie's windows. ObjC objects are only used
/// from the detector thread after creation.
pub struct ScTarget {
    filter: Retained<AnyObject>,
    config: Retained<AnyObject>,
    pub w: u32,
    pub h: u32,
}
unsafe impl Send for ScTarget {}

fn err_text(e: *mut NSError) -> String {
    if e.is_null() { "unknown error".into() } else { unsafe { (*e).localizedDescription().to_string() } }
}

/// Build the capture filter for `display_id` at `w`×`h` (points).
pub fn target(display_id: u32, w: u32, h: u32) -> Result<ScTarget, String> {
    let (tx, rx) = mpsc::channel::<Result<Retained<AnyObject>, String>>();
    let block = RcBlock::new(move |content: *mut AnyObject, error: *mut NSError| {
        let r = if content.is_null() { Err(err_text(error)) } else { Ok(unsafe { Retained::retain(content).unwrap() }) };
        let _ = tx.send(r);
    });
    unsafe {
        let cls = AnyClass::get(c"SCShareableContent").ok_or("ScreenCaptureKit unavailable")?;
        let _: () = msg_send![cls, getShareableContentExcludingDesktopWindows: Bool::NO, onScreenWindowsOnly: Bool::YES, completionHandler: &*block];
    }
    let content = rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "screen capture permission prompt or timeout".to_string())??;
    unsafe {
        let displays: Retained<NSArray<AnyObject>> = msg_send![&content, displays];
        let display = displays.iter().find(|d| { let id: u32 = msg_send![&**d, displayID]; id == display_id })
            .ok_or_else(|| format!("display {display_id} not found"))?;
        let apps: Retained<NSArray<AnyObject>> = msg_send![&content, applications];
        let me = getpid();
        let mine: Vec<Retained<AnyObject>> = apps.iter().filter(|a| { let pid: i32 = msg_send![&**a, processID]; pid == me }).collect();
        let windows: Retained<NSArray<AnyObject>> = msg_send![&content, windows];
        let my_windows: Vec<Retained<AnyObject>> = windows.iter().filter(|w| {
            let app: Option<Retained<AnyObject>> = msg_send![&**w, owningApplication];
            app.is_some_and(|a| { let pid: i32 = msg_send![&a, processID]; pid == me })
        }).collect();
        let fcls = AnyClass::get(c"SCContentFilter").unwrap();
        let alloc: objc2::rc::Allocated<AnyObject> = msg_send![fcls, alloc];
        let filter: Retained<AnyObject> = if !mine.is_empty() {
            let excl = NSArray::from_retained_slice(&mine);
            let none = NSArray::<AnyObject>::new();
            msg_send![alloc, initWithDisplay: &*display, excludingApplications: &*excl, exceptingWindows: &*none]
        } else {
            let excl = NSArray::from_retained_slice(&my_windows);
            msg_send![alloc, initWithDisplay: &*display, excludingWindows: &*excl]
        };
        let config: Retained<AnyObject> = msg_send![AnyClass::get(c"SCStreamConfiguration").unwrap(), new];
        let _: () = msg_send![&config, setWidth: w as usize];
        let _: () = msg_send![&config, setHeight: h as usize];
        let _: () = msg_send![&config, setShowsCursor: Bool::NO];
        let _: () = msg_send![&config, setScalesToFit: Bool::YES];
        Ok(ScTarget { filter, config, w, h })
    }
}

/// Draw a CGImage into a new `w`×`h` RGBA frame (scaling if needed).
pub unsafe fn frame_from_cgimage(img: Ptr, w: u32, h: u32) -> Frame {
    let mut f = Frame::new(w, h);
    let cs = CGColorSpaceCreateDeviceRGB();
    let ctx = CGBitmapContextCreate(f.rgba.as_mut_ptr().cast(), w as usize, h as usize, 8, w as usize * 4, cs, kCGImageAlphaNoneSkipLast);
    CGColorSpaceRelease(cs);
    if !ctx.is_null() {
        CGContextSetInterpolationQuality(ctx, 3); // high
        CGContextDrawImage(ctx, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64)), img);
        CGContextRelease(ctx);
    }
    f
}

/// One screenshot through ScreenCaptureKit.
pub fn capture(t: &ScTarget) -> Result<Frame, String> {
    let (tx, rx) = mpsc::channel::<Result<Frame, String>>();
    let (w, h) = (t.w, t.h);
    let block = RcBlock::new(move |img: Ptr, error: *mut NSError| {
        let r = if img.is_null() { Err(err_text(error)) } else { Ok(unsafe { frame_from_cgimage(img, w, h) }) };
        let _ = tx.send(r);
    });
    unsafe {
        let cls = AnyClass::get(c"SCScreenshotManager").ok_or("SCScreenshotManager unavailable")?;
        let _: () = msg_send![cls, captureImageWithFilter: &*t.filter, configuration: &*t.config, completionHandler: &*block];
    }
    rx.recv_timeout(Duration::from_secs(3)).map_err(|_| "capture timed out".to_string())?
}

/// A retained CGImage; released on drop.
pub struct CgImage(pub Ptr);
impl Drop for CgImage {
    fn drop(&mut self) {
        unsafe { CGImageRelease(self.0) }
    }
}
impl CgImage {
    pub fn as_object(&self) -> &AnyObject {
        unsafe { &*(self.0 as *const AnyObject) }
    }
}

/// Copy a frame into a new CGImage (the image owns its own pixels).
pub fn cgimage_from_frame(f: &Frame) -> Option<CgImage> {
    unsafe {
        let cs = CGColorSpaceCreateDeviceRGB();
        let ctx = CGBitmapContextCreate(std::ptr::null_mut(), f.w as usize, f.h as usize, 8, 0, cs, kCGImageAlphaNoneSkipLast);
        CGColorSpaceRelease(cs);
        if ctx.is_null() {
            return None;
        }
        let bpr = CGBitmapContextGetBytesPerRow(ctx);
        let dst = CGBitmapContextGetData(ctx) as *mut u8;
        let row = f.w as usize * 4;
        for y in 0..f.h as usize {
            std::ptr::copy_nonoverlapping(f.rgba.as_ptr().add(y * row), dst.add(y * bpr), row);
        }
        let img = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        (!img.is_null()).then_some(CgImage(img))
    }
}
