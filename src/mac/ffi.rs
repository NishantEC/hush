//! Raw system calls (CoreGraphics, Carbon hotkeys, CoreFoundation, libdispatch).
#![allow(non_snake_case, non_upper_case_globals, dead_code)]
use std::ffi::c_void;
pub use objc2_foundation::{NSPoint as CGPoint, NSRect as CGRect, NSSize as CGSize};

pub type Ptr = *mut c_void;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub fn CGMainDisplayID() -> u32;
    pub fn CGDisplayBounds(display: u32) -> CGRect;
    pub fn CGGetActiveDisplayList(max: u32, list: *mut u32, count: *mut u32) -> i32;
    pub fn CGWarpMouseCursorPosition(p: CGPoint) -> i32;
    pub fn CGBeginDisplayConfiguration(cfg: *mut Ptr) -> i32;
    pub fn CGConfigureDisplayOrigin(cfg: Ptr, display: u32, x: i32, y: i32) -> i32;
    pub fn CGCompleteDisplayConfiguration(cfg: Ptr, option: u32) -> i32;
    pub fn CGPreflightScreenCaptureAccess() -> bool;
    pub fn CGRequestScreenCaptureAccess() -> bool;
    pub fn CGColorSpaceCreateDeviceRGB() -> Ptr;
    pub fn CGColorSpaceRelease(cs: Ptr);
    pub fn CGBitmapContextCreate(data: Ptr, w: usize, h: usize, bpc: usize, bpr: usize, cs: Ptr, info: u32) -> Ptr;
    pub fn CGBitmapContextGetData(ctx: Ptr) -> Ptr;
    pub fn CGBitmapContextGetBytesPerRow(ctx: Ptr) -> usize;
    pub fn CGBitmapContextCreateImage(ctx: Ptr) -> Ptr;
    pub fn CGContextRelease(ctx: Ptr);
    pub fn CGContextDrawImage(ctx: Ptr, r: CGRect, img: Ptr);
    pub fn CGContextSetInterpolationQuality(ctx: Ptr, q: i32);
    pub fn CGImageRelease(img: Ptr);
    pub fn CGImageGetWidth(img: Ptr) -> usize;
    pub fn CGImageGetHeight(img: Ptr) -> usize;
    pub fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> Ptr;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub fn CFRelease(p: *const c_void);
}

extern "C" {
    pub static _dispatch_main_q: c_void;
    pub fn getpid() -> i32;
}

pub const kCGConfigureForSession: u32 = 1;
/// RGB + ignored alpha byte, R first in memory: matches `Frame::rgba`.
pub const kCGImageAlphaNoneSkipLast: u32 = 5;
pub const kCGWindowListOptionOnScreenOnly: u32 = 1;
pub const kCGWindowListExcludeDesktopElements: u32 = 16;

// Carbon global hotkeys (no Accessibility permission needed).
#[repr(C)]
pub struct EventTypeSpec {
    pub event_class: u32,
    pub event_kind: u32,
}
#[repr(C)]
pub struct EventHotKeyID {
    pub signature: u32,
    pub id: u32,
}
pub type EventHandler = extern "C" fn(next: Ptr, event: Ptr, user: Ptr) -> i32;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    pub fn GetApplicationEventTarget() -> Ptr;
    pub fn InstallEventHandler(target: Ptr, handler: EventHandler, n: u32, list: *const EventTypeSpec, user: Ptr, out: *mut Ptr) -> i32;
    pub fn RegisterEventHotKey(code: u32, mods: u32, id: EventHotKeyID, target: Ptr, options: u32, out: *mut Ptr) -> i32;
    pub fn UnregisterEventHotKey(r: Ptr) -> i32;
}
pub const kEventClassKeyboard: u32 = u32::from_be_bytes(*b"keyb");
pub const kEventHotKeyPressed: u32 = 5;

#[link(name = "ScreenCaptureKit", kind = "framework")]
extern "C" {}
#[link(name = "ServiceManagement", kind = "framework")]
extern "C" {}
