//! A virtual display via the private CGVirtualDisplay API (as used by DeskPad and BetterDisplay).
//! Removed automatically by macOS when the process exits.
use super::ffi::*;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_foundation::{NSArray, NSString};

pub struct VirtualDisplay {
    _obj: Retained<AnyObject>,
    pub id: u32,
}

fn class(name: &std::ffi::CStr) -> Result<&'static AnyClass, String> {
    AnyClass::get(name).ok_or_else(|| format!("{} is not available on this macOS", name.to_string_lossy()))
}

/// Create an extended display of `w`×`h` points at 1× scale.
pub fn create(name: &str, w: u32, h: u32) -> Result<VirtualDisplay, String> {
    unsafe {
        let desc: Retained<AnyObject> = msg_send![class(c"CGVirtualDisplayDescriptor")?, new];
        let main_q = &_dispatch_main_q as *const _ as *const AnyObject;
        let _: () = msg_send![&desc, setDispatchQueue: &*main_q];
        let _: () = msg_send![&desc, setName: &*NSString::from_str(name)];
        let _: () = msg_send![&desc, setMaxPixelsWide: w];
        let _: () = msg_send![&desc, setMaxPixelsHigh: h];
        // ~110 ppi so macOS treats 1× as a normal desktop
        let _: () = msg_send![&desc, setSizeInMillimeters: CGSize::new(w as f64 * 0.23, h as f64 * 0.23)];
        let _: () = msg_send![&desc, setVendorID: 0x5645u32];
        let _: () = msg_send![&desc, setProductID: 0x494Cu32];
        let _: () = msg_send![&desc, setSerialNum: 0x0001u32];
        let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class(c"CGVirtualDisplay")?, alloc];
        let display: Option<Retained<AnyObject>> = msg_send![alloc, initWithDescriptor: &*desc];
        let display = display.ok_or("CGVirtualDisplay init returned nil")?;
        let mode_alloc: objc2::rc::Allocated<AnyObject> = msg_send![class(c"CGVirtualDisplayMode")?, alloc];
        let mode: Retained<AnyObject> = msg_send![mode_alloc, initWithWidth: w, height: h, refreshRate: 60.0f64];
        let settings: Retained<AnyObject> = msg_send![class(c"CGVirtualDisplaySettings")?, new];
        let _: () = msg_send![&settings, setHiDPI: 0u32];
        let modes = NSArray::from_retained_slice(&[mode]);
        let _: () = msg_send![&settings, setModes: &*modes];
        let ok: bool = msg_send![&display, applySettings: &*settings];
        if !ok {
            return Err("CGVirtualDisplay rejected the display mode".into());
        }
        let id: u32 = msg_send![&display, displayID];
        if id == 0 {
            return Err("virtual display has no display ID".into());
        }
        Ok(VirtualDisplay { _obj: display, id })
    }
}

/// Put the virtual display diagonally off the top-right corner of `anchor`, so the
/// cursor rarely reaches it (the UI also warps it back).
pub fn place_off_corner(vid: u32, anchor: u32) {
    unsafe {
        let a = CGDisplayBounds(anchor);
        let v = CGDisplayBounds(vid);
        let mut cfg: Ptr = std::ptr::null_mut();
        if CGBeginDisplayConfiguration(&mut cfg) == 0 {
            CGConfigureDisplayOrigin(cfg, vid, (a.origin.x + a.size.width) as i32, (a.origin.y - v.size.height) as i32);
            CGCompleteDisplayConfiguration(cfg, kCGConfigureForSession);
        }
    }
}
