//! On-screen windows (front to back) with their owning app, for "show everything in <App>".
use super::ffi::*;
use crate::pipeline::WinInfo;
use crate::Rect;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use std::collections::HashMap;

#[derive(Default)]
pub struct AppNames(HashMap<i32, (String, String)>);

impl AppNames {
    fn get(&mut self, pid: i32) -> (String, String) {
        self.0.entry(pid).or_insert_with(|| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .map(|a| (a.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default(),
                          a.localizedName().map(|s| s.to_string()).unwrap_or_default()))
                .unwrap_or_default()
        }).clone()
    }
}

fn num(d: &NSDictionary<NSString, AnyObject>, key: &str) -> Option<f64> {
    let v = d.objectForKey(&NSString::from_str(key))?;
    let n: &NSNumber = v.downcast_ref()?;
    Some(n.doubleValue())
}

/// Normal-layer windows on screen, in coordinates relative to `display` (CG global points).
pub fn windows(display: CGRect, names: &mut AppNames) -> Vec<WinInfo> {
    let me = unsafe { getpid() };
    let list = unsafe { CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, 0) };
    if list.is_null() {
        return Vec::new();
    }
    let arr: Retained<NSArray<NSDictionary<NSString, AnyObject>>> = unsafe { Retained::retain(list as *mut _).unwrap() };
    unsafe { CFRelease(list) };
    let mut out = Vec::new();
    for d in arr.iter() {
        let layer = num(&d, "kCGWindowLayer").unwrap_or(1.0);
        let pid = num(&d, "kCGWindowOwnerPID").unwrap_or(0.0) as i32;
        if layer != 0.0 || pid == me {
            continue;
        }
        let Some(b) = d.objectForKey(&NSString::from_str("kCGWindowBounds")) else { continue };
        let b: &NSDictionary<NSString, AnyObject> = unsafe { &*(Retained::as_ptr(&b) as *const NSDictionary<NSString, AnyObject>) };
        let (Some(x), Some(y), Some(w), Some(h)) = (num(b, "X"), num(b, "Y"), num(b, "Width"), num(b, "Height")) else { continue };
        let (bundle_id, name) = names.get(pid);
        out.push(WinInfo {
            rect: Rect::new((x - display.origin.x) as f32, (y - display.origin.y) as f32, w as f32, h as f32),
            bundle_id,
            name,
        });
    }
    out
}
