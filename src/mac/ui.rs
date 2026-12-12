//! Main-thread UI: the viewer window on the virtual display, the edit-mode overlay on the
//! real display, the menu-bar menu, the global hotkey and the 30 Hz refresh timer.
use super::capture::cgimage_from_frame;
use super::ffi::*;
use super::vdisplay::VirtualDisplay;
use crate::frame::Frame;
use crate::pipeline::{CheckedLine, Shared};
use crate::pii::Kind;
use crate::rules::Rule;
use crate::Rect;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::{CALayer, CATextLayer, CATransaction};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

pub const VIEWER_NAME: &str = "Hush – Redacted";

pub struct App {
    mtm: MainThreadMarker,
    pub shared: Arc<Shared>,
    state_path: PathBuf,
    /// Redacted (real) display and its CG global bounds.
    display_id: u32,
    display_bounds: CGRect,
    vdisplay: Option<VirtualDisplay>,
    viewer: Retained<NSWindow>,
    image_layer: Retained<CALayer>,
    cursor_layer: Retained<CALayer>,
    label_layer: Retained<CATextLayer>,
    overlay: Retained<NSWindow>,
    overlay_view: Retained<OverlayView>,
    status_item: Retained<NSStatusItem>,
    handler: Retained<Handler>,
    edit: Cell<bool>,
    shown: Cell<(u64, bool)>,
    viewer_placed: Cell<bool>,
    snapshot: RefCell<Vec<CheckedLine>>,
    snapshot_seq: Cell<u64>,
    drag: RefCell<Option<(NSPoint, NSPoint)>>,
    prev_app: RefCell<Option<Retained<NSRunningApplication>>>,
    last_cursor_ok: Cell<CGPoint>,
    rate: Cell<(u32, Instant, f32)>,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// Run `f` with the app, without holding the thread-local borrow (callbacks re-enter).
fn with_app<R>(f: impl FnOnce(&App) -> R) -> Option<R> {
    let app = APP.with(|a| a.borrow().clone())?;
    Some(f(&app))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

fn rgba(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}

fn screen_for(display_id: u32, mtm: MainThreadMarker) -> Option<Retained<NSScreen>> {
    NSScreen::screens(mtm).iter().find(|s| screen_id(s) == display_id)
}

fn screen_id(s: &NSScreen) -> u32 {
    let d = s.deviceDescription();
    d.objectForKey(&ns("NSScreenNumber"))
        .and_then(|v| v.downcast::<NSNumber>().ok())
        .map(|n| n.unsignedIntValue())
        .unwrap_or(0)
}

fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm).firstObject().map(|s| s.frame().size.height).unwrap_or(0.0)
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s.to_string() }
}

// ---------------------------------------------------------------- ObjC classes

define_class!(
    /// Borderless window that can take keyboard focus (for Esc in edit mode).
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VeilKeyWindow"]
    pub struct KeyWindow;

    impl KeyWindow {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

define_class!(
    /// Edit-mode canvas: outlines, right-click menu, drag to hide an area.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VeilOverlayView"]
    pub struct OverlayView;

    impl OverlayView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            with_app(|a| a.draw_overlay());
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            with_app(|a| *a.drag.borrow_mut() = Some((p, p)));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            with_app(|a| {
                if let Some(d) = a.drag.borrow_mut().as_mut() {
                    d.1 = p;
                }
            });
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            with_app(|a| a.finish_click_or_drag(p));
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            if let Some(menu) = with_app(|a| a.context_menu(p)).flatten() {
                NSMenu::popUpContextMenu_withEvent_forView(&menu, e, self);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            if e.keyCode() == 53 {
                with_app(|a| a.set_edit(false));
            }
        }
    }
);

define_class!(
    /// Target for every menu item, and the status menu's delegate.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VeilHandler"]
    pub struct Handler;

    unsafe impl NSObjectProtocol for Handler {}

    unsafe impl NSMenuDelegate for Handler {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            with_app(|a| a.fill_status_menu(menu));
        }
    }

    impl Handler {
        #[unsafe(method(toggleEnabled:))]
        fn toggle_enabled(&self, _s: &AnyObject) {
            with_app(|a| a.update_state(|s| s.enabled = !s.enabled));
        }
        #[unsafe(method(toggleEdit:))]
        fn toggle_edit(&self, _s: &AnyObject) {
            with_app(|a| a.set_edit(!a.edit.get()));
        }
        #[unsafe(method(toggleThorough:))]
        fn toggle_thorough(&self, _s: &AnyObject) {
            with_app(|a| { let t = &a.shared.thorough; t.store(!t.load(Ordering::Relaxed), Ordering::Relaxed); });
        }
        #[unsafe(method(pickDisplay:))]
        fn pick_display(&self, s: &NSMenuItem) {
            let id = s.tag() as u32;
            with_app(|a| a.switch_display(id));
        }
        #[unsafe(method(toggleKind:))]
        fn toggle_kind(&self, s: &NSMenuItem) {
            let Some(k) = Kind::ALL.get(s.tag() as usize).copied() else { return };
            with_app(|a| a.update_state(|st| { let on = st.kinds.get(k); st.kinds.set(k, !on); }));
        }
        #[unsafe(method(deleteRule:))]
        fn delete_rule(&self, s: &NSMenuItem) {
            let i = s.tag() as usize;
            with_app(|a| a.update_state(|st| { if i < st.rules.len() { st.rules.remove(i); } }));
        }
        #[unsafe(method(addWord:))]
        fn add_word(&self, _s: &AnyObject) {
            with_app(|a| {
                if let Some(w) = a.ask("Hide any line containing…", "Lines on screen that contain this word or phrase are hidden from viewers. Small OCR mistakes still match.", "") {
                    a.add_rule(Rule::HidePhrase { text: w });
                }
            });
        }
        #[unsafe(method(clearRules:))]
        fn clear_rules(&self, _s: &AnyObject) {
            with_app(|a| {
                if a.confirm("Delete all rules?", "Built-in detection (emails, keys, numbers…) stays on.") {
                    a.update_state(|s| s.rules.clear());
                }
            });
        }
        #[unsafe(method(openRules:))]
        fn open_rules(&self, _s: &AnyObject) {
            with_app(|a| { let _ = std::process::Command::new("open").arg("-t").arg(&a.state_path).spawn(); });
        }
        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _s: &AnyObject) {
            login_item_toggle();
        }
        #[unsafe(method(showHelp:))]
        fn show_help(&self, _s: &AnyObject) {
            with_app(|a| a.show_help());
        }
        #[unsafe(method(showModels:))]
        fn show_models(&self, _s: &AnyObject) {
            super::models_ui::show_models();
        }
        #[unsafe(method(quit:))]
        fn quit(&self, _s: &AnyObject) {
            with_app(|a| a.shared.stop.store(true, Ordering::SeqCst));
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
        #[unsafe(method(ctxHide:))]
        fn ctx_hide(&self, s: &NSMenuItem) {
            with_app(|a| a.oneoff(s.tag() as usize, true));
        }
        #[unsafe(method(ctxShow:))]
        fn ctx_show(&self, s: &NSMenuItem) {
            with_app(|a| a.oneoff(s.tag() as usize, false));
        }
        #[unsafe(method(ctxHideLine:))]
        fn ctx_hide_line(&self, s: &NSMenuItem) {
            with_app(|a| a.line_rule(s.tag() as usize, |t| Rule::HideLine { text: t }));
        }
        #[unsafe(method(ctxShowLine:))]
        fn ctx_show_line(&self, s: &NSMenuItem) {
            with_app(|a| a.line_rule(s.tag() as usize, |t| Rule::ShowLine { text: t }));
        }
        #[unsafe(method(ctxHidePhrase:))]
        fn ctx_hide_phrase(&self, s: &NSMenuItem) {
            with_app(|a| {
                let Some(text) = a.snapshot.borrow().get(s.tag() as usize).map(|l| l.line.text.clone()) else { return };
                if let Some(p) = a.ask("Hide any line containing…", "Trim this down to the part that should always be hidden.", &text) {
                    a.add_rule(Rule::HidePhrase { text: p });
                }
            });
        }
        #[unsafe(method(ctxShowApp:))]
        fn ctx_show_app(&self, s: &NSMenuItem) {
            with_app(|a| {
                let app = a.snapshot.borrow().get(s.tag() as usize).and_then(|l| l.app.clone());
                if let Some((bundle_id, name)) = app {
                    a.add_rule(Rule::ShowApp { bundle_id, name });
                }
            });
        }
    }
);

impl Handler {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

// ---------------------------------------------------------------- menu helpers

/// What each switch is called in the menu.
pub fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Email => "Email addresses",
        Kind::Card => "Card numbers",
        Kind::Phone => "Phone numbers",
        Kind::ApiKey => "API keys and tokens",
        Kind::IdNumber => "ID numbers",
        Kind::Secret => "Passwords and secrets",
        Kind::Name => "Names",
    }
}

fn item(mtm: MainThreadMarker, title: &str, action: Option<Sel>, target: &Handler, tag: isize) -> Retained<NSMenuItem> {
    let it = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &ns(title), action, &ns("")) };
    unsafe { it.setTarget(Some(target)) };
    it.setTag(tag);
    if action.is_none() {
        it.setEnabled(false);
    }
    it
}

fn login_item_service() -> Option<Retained<AnyObject>> {
    let bundled = NSBundle::mainBundle().bundleIdentifier().is_some();
    let cls = objc2::runtime::AnyClass::get(c"SMAppService")?;
    bundled.then(|| unsafe { msg_send![cls, mainAppService] })
}

fn login_item_enabled() -> Option<bool> {
    let svc = login_item_service()?;
    let status: isize = unsafe { msg_send![&svc, status] };
    Some(status == 1)
}

fn login_item_toggle() {
    let Some(svc) = login_item_service() else { return };
    let mut err: *mut NSError = std::ptr::null_mut();
    let on = login_item_enabled().unwrap_or(false);
    let _: bool = unsafe {
        if on { msg_send![&svc, unregisterAndReturnError: &mut err] } else { msg_send![&svc, registerAndReturnError: &mut err] }
    };
}

// ---------------------------------------------------------------- hotkey

extern "C" fn hotkey_handler(_next: Ptr, _event: Ptr, _user: Ptr) -> i32 {
    with_app(|a| a.set_edit(!a.edit.get()));
    0
}

fn register_hotkey(key_code: u32, modifiers: u32) -> bool {
    unsafe {
        let spec = EventTypeSpec { event_class: kEventClassKeyboard, event_kind: kEventHotKeyPressed };
        let mut h: Ptr = std::ptr::null_mut();
        InstallEventHandler(GetApplicationEventTarget(), hotkey_handler, 1, &spec, std::ptr::null_mut(), &mut h);
        let mut r: Ptr = std::ptr::null_mut();
        RegisterEventHotKey(key_code, modifiers, EventHotKeyID { signature: u32::from_be_bytes(*b"VEIL"), id: 1 }, GetApplicationEventTarget(), 0, &mut r) == 0
    }
}

// ---------------------------------------------------------------- App

impl App {
    pub fn install(mtm: MainThreadMarker, shared: Arc<Shared>, state_path: PathBuf, display_id: u32, vdisplay: Option<VirtualDisplay>) -> Rc<App> {
        let display_bounds = unsafe { CGDisplayBounds(display_id) };
        let (w, h) = (display_bounds.size.width, display_bounds.size.height);

        // Viewer window: full-screen on the virtual display, or a normal window as fallback.
        let fallback = vdisplay.is_none();
        let style = if fallback {
            NSWindowStyleMask::Titled | NSWindowStyleMask::Resizable | NSWindowStyleMask::Miniaturizable
        } else {
            NSWindowStyleMask::Borderless
        };
        let vrect = if fallback { NSRect::new(NSPoint::new(80.0, 80.0), NSSize::new(w / 2.0, h / 2.0)) } else { NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h)) };
        let viewer = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), vrect, style, NSBackingStoreType::Buffered, false) };
        unsafe { viewer.setReleasedWhenClosed(false) };
        viewer.setTitle(&ns(VIEWER_NAME));
        viewer.setBackgroundColor(Some(&NSColor::blackColor()));
        if !fallback {
            viewer.setLevel(1000);
            viewer.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::FullScreenAuxiliary);
            viewer.setIgnoresMouseEvents(true);
        } else {
            viewer.setContentAspectRatio(NSSize::new(w, h));
        }
        let view = viewer.contentView().unwrap();
        let root = CALayer::new();
        root.setGeometryFlipped(true);
        let image_layer = CALayer::new();
        image_layer.setContentsGravity(unsafe { objc2_quartz_core::kCAGravityResize });
        image_layer.setAutoresizingMask(objc2_quartz_core::CAAutoresizingMask::LayerWidthSizable | objc2_quartz_core::CAAutoresizingMask::LayerHeightSizable);
        image_layer.setFrame(view.bounds());
        root.addSublayer(&image_layer);
        let cursor_layer = CALayer::new();
        let cursor_img = NSCursor::arrowCursor().image();
        let cs = cursor_img.size();
        unsafe { cursor_layer.setContents(Some(&cursor_img)) };
        cursor_layer.setBounds(NSRect::new(NSPoint::new(0.0, 0.0), cs));
        cursor_layer.setAnchorPoint(NSPoint::new(0.0, 0.0));
        cursor_layer.setHidden(true);
        root.addSublayer(&cursor_layer);
        let label_layer = CATextLayer::new();
        unsafe { label_layer.setString(Some(&ns("Starting redaction…"))) };
        label_layer.setFontSize(if fallback { 20.0 } else { 34.0 });
        label_layer.setAlignmentMode(unsafe { objc2_quartz_core::kCAAlignmentCenter });
        label_layer.setContentsScale(2.0);
        label_layer.setFrame(NSRect::new(NSPoint::new(0.0, view.bounds().size.height / 2.0 - 24.0), NSSize::new(view.bounds().size.width, 48.0)));
        label_layer.setAutoresizingMask(objc2_quartz_core::CAAutoresizingMask::LayerWidthSizable | objc2_quartz_core::CAAutoresizingMask::LayerMinYMargin | objc2_quartz_core::CAAutoresizingMask::LayerMaxYMargin);
        root.addSublayer(&label_layer);
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        viewer.orderFrontRegardless();

        // Edit overlay on the real display: hidden from capture, ignores clicks until edit mode.
        let overlay_rect = screen_for(display_id, mtm).map(|s| s.frame()).unwrap_or(vrect);
        let overlay: Retained<NSWindow> = unsafe {
            let kw = KeyWindow::alloc(mtm).set_ivars(());
            let kw: Retained<KeyWindow> = msg_send![super(kw), initWithContentRect: overlay_rect, styleMask: NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType::Buffered, defer: false];
            Retained::into_super(kw)
        };
        unsafe { overlay.setReleasedWhenClosed(false) };
        overlay.setOpaque(false);
        overlay.setBackgroundColor(Some(&NSColor::clearColor()));
        overlay.setLevel(100);
        // VEIL_SHOW_OVERLAY lets screenshots see the overlay, for testing only.
        if std::env::var_os("VEIL_SHOW_OVERLAY").is_none() {
            overlay.setSharingType(NSWindowSharingType::None);
        }
        overlay.setIgnoresMouseEvents(true);
        overlay.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);
        let overlay_view: Retained<OverlayView> = unsafe {
            let v = OverlayView::alloc(mtm).set_ivars(());
            msg_send![super(v), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), overlay_rect.size)]
        };
        overlay.setContentView(Some(&overlay_view));
        let hint = NSTextField::labelWithString(&ns("  Edit mode · right-click a box to hide or show it · drag to hide an area · ⌃⌥R or Esc to exit  "), mtm);
        hint.setDrawsBackground(true);
        hint.setBackgroundColor(Some(&rgba(0.08, 0.08, 0.1, 0.92)));
        hint.setTextColor(Some(&NSColor::whiteColor()));
        hint.setFont(Some(&NSFont::systemFontOfSize(13.0)));
        hint.sizeToFit();
        let hs = hint.frame().size;
        hint.setFrameOrigin(NSPoint::new((overlay_rect.size.width - hs.width) / 2.0, 40.0));
        overlay_view.addSubview(&hint);

        // Menu bar
        let handler = Handler::new(mtm);
        let status_item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        if let Some(b) = status_item.button(mtm) {
            if let Some(img) = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns("eye.slash"), Some(&ns("Hush"))) {
                img.setTemplate(true);
                b.setImage(Some(&img));
            } else {
                b.setTitle(&ns("Hush"));
            }
        }
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*handler)));
        status_item.setMenu(Some(&menu));

        let app = Rc::new(App {
            mtm, shared, state_path, display_id, display_bounds, vdisplay, viewer, image_layer, cursor_layer, label_layer,
            overlay, overlay_view, status_item, handler,
            edit: Cell::new(false), shown: Cell::new((0, false)), viewer_placed: Cell::new(fallback),
            snapshot: RefCell::new(Vec::new()), snapshot_seq: Cell::new(0), drag: RefCell::new(None), prev_app: RefCell::new(None),
            last_cursor_ok: Cell::new(CGPoint::new(display_bounds.origin.x + 10.0, display_bounds.origin.y + 10.0)),
            rate: Cell::new((0, Instant::now(), 0.0)),
        });
        APP.with(|a| *a.borrow_mut() = Some(app.clone()));

        let hk = app.shared.state.lock().unwrap().hotkey;
        if !register_hotkey(hk.key_code, hk.modifiers) {
            eprintln!("veil: hotkey {} is taken by another app", hk.label());
        }
        // 30 Hz refresh, also while menus and alerts are open.
        let block = RcBlock::new(|_t: NonNull<NSTimer>| { with_app(|a| a.tick()); });
        let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(1.0 / 30.0, true, &block) };
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        app
    }

    pub fn is_fallback(&self) -> bool {
        self.vdisplay.is_none()
    }

    // ------------------------------------------------------------ refresh

    fn tick(&self) {
        self.place_viewer();
        self.fit_layers();
        self.track_cursor();
        let Some(c) = self.shared.latest() else { return };
        let age = c.at.lock().unwrap().elapsed();
        let stale = !c.paused && age > self.shared.stale_after();
        if self.shown.get() != (c.seq, stale) {
            let img = if stale {
                let mut f: Frame = (*c.frame).clone();
                f.pause_all();
                cgimage_from_frame(&f)
            } else {
                cgimage_from_frame(&c.frame)
            };
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            if let Some(img) = img {
                unsafe { self.image_layer.setContents(Some(img.as_object())) };
            }
            let label = if c.paused { c.reason.clone() } else if stale { "Redaction paused — catching up".into() } else { String::new() };
            self.label_layer.setHidden(label.is_empty());
            unsafe { self.label_layer.setString(Some(&ns(&label))) };
            CATransaction::commit();
            self.shown.set((c.seq, stale));
        }
        if self.edit.get() && self.snapshot_seq.get() != c.seq {
            *self.snapshot.borrow_mut() = c.lines.clone();
            self.snapshot_seq.set(c.seq);
            self.overlay_view.setNeedsDisplay(true);
        }
        let (n0, t0, _) = self.rate.get();
        if t0.elapsed().as_secs_f32() >= 2.0 {
            let n = self.shared.checks.load(Ordering::Relaxed);
            self.rate.set((n, Instant::now(), (n - n0) as f32 / t0.elapsed().as_secs_f32()));
            if std::env::var_os("VEIL_DEBUG").is_some() {
                eprintln!("veil: {:.2} checks/s, avg {} ms, hidden {}, paused {} stale {}", self.rate.get().2,
                    self.shared.avg_ms.load(Ordering::Relaxed), c.lines.iter().filter(|l| l.verdict.hide).count(), c.paused, stale);
            }
            self.update_status_icon(c.paused || stale);
        }
    }

    /// Keep the image and label layers exactly the size of the viewer's content view.
    fn fit_layers(&self) {
        let Some(view) = self.viewer.contentView() else { return };
        let b = view.bounds();
        if self.image_layer.frame() != b {
            if std::env::var_os("VEIL_DEBUG").is_some() {
                eprintln!("veil: viewer bounds {:?}, image layer was {:?}", b, self.image_layer.frame());
            }
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            self.image_layer.setFrame(b);
            self.label_layer.setFrame(NSRect::new(NSPoint::new(0.0, b.size.height / 2.0 - 24.0), NSSize::new(b.size.width, 48.0)));
            CATransaction::commit();
        }
    }

    fn place_viewer(&self) {
        if self.viewer_placed.get() {
            return;
        }
        let Some(vd) = &self.vdisplay else { return };
        if let Some(s) = screen_for(vd.id, self.mtm) {
            self.viewer.setFrame_display(s.frame(), true);
            self.viewer.orderFrontRegardless();
            self.viewer_placed.set(true);
        }
    }

    /// Draw the cursor for viewers, and keep the real cursor off the virtual display.
    fn track_cursor(&self) {
        let m = NSEvent::mouseLocation();
        let p = CGPoint::new(m.x, primary_height(self.mtm) - m.y);
        if let Some(vd) = &self.vdisplay {
            let vb = unsafe { CGDisplayBounds(vd.id) };
            let inside_v = p.x >= vb.origin.x && p.x < vb.origin.x + vb.size.width && p.y >= vb.origin.y && p.y < vb.origin.y + vb.size.height;
            if inside_v {
                unsafe { CGWarpMouseCursorPosition(self.last_cursor_ok.get()) };
                return;
            }
            self.last_cursor_ok.set(p);
        }
        let b = self.display_bounds;
        let (rx, ry) = (p.x - b.origin.x, p.y - b.origin.y);
        let inside = rx >= 0.0 && ry >= 0.0 && rx < b.size.width && ry < b.size.height;
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.cursor_layer.setHidden(!inside);
        if inside {
            // scale display points to the viewer's layer size (1:1 on the virtual display)
            let lb = self.image_layer.bounds().size;
            let (sx, sy) = (lb.width / b.size.width, lb.height / b.size.height);
            self.cursor_layer.setPosition(NSPoint::new(rx * sx, ry * sy));
        }
        CATransaction::commit();
    }

    fn update_status_icon(&self, paused: bool) {
        if let Some(b) = self.status_item.button(self.mtm) {
            let name = if paused { "eye.trianglebadge.exclamationmark" } else { "eye.slash" };
            if let Some(img) = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), Some(&ns("Hush"))) {
                img.setTemplate(true);
                b.setImage(Some(&img));
            }
        }
    }

    // ------------------------------------------------------------ edit mode

    pub fn set_edit(&self, on: bool) {
        if on == self.edit.get() {
            return;
        }
        self.edit.set(on);
        if std::env::var_os("VEIL_DEBUG").is_some() {
            eprintln!("veil: edit mode {}", if on { "on" } else { "off" });
        }
        let nsapp = NSApplication::sharedApplication(self.mtm);
        if on {
            if let Some(s) = screen_for(self.display_id, self.mtm) {
                self.overlay.setFrame_display(s.frame(), true);
                self.overlay_view.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), s.frame().size));
            }
            *self.prev_app.borrow_mut() = NSWorkspace::sharedWorkspace().frontmostApplication();
            if let Some(c) = self.shared.latest() {
                *self.snapshot.borrow_mut() = c.lines.clone();
                self.snapshot_seq.set(c.seq);
            }
            self.overlay.setIgnoresMouseEvents(false);
            #[allow(deprecated)]
            nsapp.activateIgnoringOtherApps(true);
            self.overlay.makeKeyAndOrderFront(None);
            self.overlay.makeFirstResponder(Some(&self.overlay_view));
            self.overlay_view.setNeedsDisplay(true);
        } else {
            self.overlay.orderOut(None);
            self.overlay.setIgnoresMouseEvents(true);
            *self.drag.borrow_mut() = None;
            if let Some(prev) = self.prev_app.borrow_mut().take() {
                #[allow(deprecated)]
                prev.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
            }
        }
    }

    fn rect_ns(r: &Rect) -> NSRect {
        NSRect::new(NSPoint::new(r.x as f64, r.y as f64), NSSize::new(r.w as f64, r.h as f64))
    }

    fn draw_overlay(&self) {
        let regions: Vec<Rect> = self.shared.state.lock().unwrap().rules.iter().filter_map(Rule::region).collect();
        for r in &regions {
            rgba(0.9, 0.2, 0.2, 0.18).set();
            NSBezierPath::fillRect(Self::rect_ns(r));
            let p = NSBezierPath::bezierPathWithRect(Self::rect_ns(r));
            p.setLineWidth(2.0);
            let dash = [6.0f64, 4.0];
            unsafe { p.setLineDash_count_phase(dash.as_ptr() as *mut f64, 2, 0.0) };
            rgba(0.95, 0.25, 0.25, 0.9).set();
            p.stroke();
        }
        for l in self.snapshot.borrow().iter() {
            // every line Hush read gets a thin outline; the parts viewers can't see get a red box
            let r = Self::rect_ns(&l.line.rect.pad(crate::pipeline::PAD));
            rgba(0.6, 0.6, 0.65, 0.7).set();
            let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, 3.0, 3.0);
            p.setLineWidth(1.0);
            p.stroke();
            let hidden: Vec<Rect> = if !l.verdict.hide { Vec::new() } else if l.boxes.is_empty() { vec![l.line.rect.pad(crate::pipeline::PAD)] } else { l.boxes.clone() };
            for b in &hidden {
                let r = Self::rect_ns(b);
                rgba(0.9, 0.15, 0.15, 0.16).set();
                NSBezierPath::fillRect(r);
                rgba(0.95, 0.2, 0.2, 0.95).set();
                let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, 3.0, 3.0);
                p.setLineWidth(2.0);
                p.stroke();
            }
        }
        if let Some((a, b)) = *self.drag.borrow() {
            let r = NSRect::new(NSPoint::new(a.x.min(b.x), a.y.min(b.y)), NSSize::new((a.x - b.x).abs(), (a.y - b.y).abs()));
            rgba(0.2, 0.5, 1.0, 0.15).set();
            NSBezierPath::fillRect(r);
            rgba(0.3, 0.6, 1.0, 0.95).set();
            NSBezierPath::strokeRect(r);
        }
    }

    fn line_at(&self, p: NSPoint) -> Option<usize> {
        let snap = self.snapshot.borrow();
        // smallest box containing the point
        snap.iter().enumerate()
            .filter(|(_, l)| l.line.rect.pad(crate::pipeline::PAD).contains(p.x as f32, p.y as f32))
            .min_by(|a, b| a.1.line.rect.area().partial_cmp(&b.1.line.rect.area()).unwrap())
            .map(|(i, _)| i)
    }

    fn finish_click_or_drag(&self, p: NSPoint) {
        let Some((a, _)) = self.drag.borrow_mut().take() else { return };
        let (w, h) = ((p.x - a.x).abs(), (p.y - a.y).abs());
        if w > 8.0 && h > 8.0 {
            // NSView points on the real display == frame coordinates (captured at point size)
            self.add_rule(Rule::HideRegion { x: a.x.min(p.x) as f32, y: a.y.min(p.y) as f32, w: w as f32, h: h as f32 });
        } else if let Some(i) = self.line_at(p) {
            let hide = !self.snapshot.borrow()[i].verdict.hide;
            self.oneoff(i, hide);
        } else if let Some(idx) = self.region_at(p) {
            self.update_state(|s| {
                let mut n = 0;
                s.rules.retain(|r| { let keep = !(r.region().is_some() && n == idx); if r.region().is_some() { n += 1; } keep });
            });
        }
    }

    fn region_at(&self, p: NSPoint) -> Option<usize> {
        let st = self.shared.state.lock().unwrap();
        st.rules.iter().filter_map(Rule::region).position(|r| r.contains(p.x as f32, p.y as f32))
    }

    fn context_menu(&self, p: NSPoint) -> Option<Retained<NSMenu>> {
        let mtm = self.mtm;
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let h = &self.handler;
        if let Some(i) = self.line_at(p) {
            let l = self.snapshot.borrow()[i].clone();
            let tag = i as isize;
            let status = if l.verdict.hide { format!("Hidden from viewers ({})", l.verdict.why) } else if l.verdict.why.is_empty() { "Visible to viewers".into() } else { format!("Visible to viewers ({})", l.verdict.why) };
            menu.addItem(&item(mtm, &format!("“{}”", cut(&l.line.text, 48)), None, h, 0));
            menu.addItem(&item(mtm, &status, None, h, 0));
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            if l.verdict.hide {
                menu.addItem(&item(mtm, "Show this", Some(sel!(ctxShow:)), h, tag));
            } else {
                menu.addItem(&item(mtm, "Hide this", Some(sel!(ctxHide:)), h, tag));
            }
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            menu.addItem(&item(mtm, "Always hide this line", Some(sel!(ctxHideLine:)), h, tag));
            menu.addItem(&item(mtm, "Always hide lines containing…", Some(sel!(ctxHidePhrase:)), h, tag));
            menu.addItem(&item(mtm, "Always show this line", Some(sel!(ctxShowLine:)), h, tag));
            if let Some((_, name)) = &l.app {
                if !name.is_empty() {
                    menu.addItem(&item(mtm, &format!("Always show everything in {name}"), Some(sel!(ctxShowApp:)), h, tag));
                }
            }
            return Some(menu);
        }
        if self.region_at(p).is_some() {
            menu.addItem(&item(mtm, "Hidden area. Click it to remove.", None, h, 0));
            return Some(menu);
        }
        None
    }

    // ------------------------------------------------------------ state changes

    fn update_state(&self, f: impl FnOnce(&mut crate::store::State)) {
        let mut s = self.shared.state.lock().unwrap();
        f(&mut s);
        if let Err(e) = s.save(&self.state_path) {
            eprintln!("veil: could not save state: {e}");
        }
        drop(s);
        self.shared.dirty.store(true, Ordering::SeqCst);
        self.overlay_view.setNeedsDisplay(true);
    }

    fn add_rule(&self, r: Rule) {
        self.update_state(|s| { if !s.rules.contains(&r) { s.rules.push(r); } });
    }

    fn oneoff(&self, i: usize, hide: bool) {
        let Some(text) = self.snapshot.borrow().get(i).map(|l| l.line.text.clone()) else { return };
        self.shared.oneoffs.lock().unwrap().set(&text, hide, Instant::now());
        self.shared.dirty.store(true, Ordering::SeqCst);
        if let Some(l) = self.snapshot.borrow_mut().get_mut(i) {
            l.verdict.hide = hide;
            l.verdict.why = if hide { "hidden by you".into() } else { "shown by you".into() };
            l.boxes.clear();
        }
        self.overlay_view.setNeedsDisplay(true);
    }

    fn line_rule(&self, i: usize, make: impl FnOnce(String) -> Rule) {
        let Some(text) = self.snapshot.borrow().get(i).map(|l| l.line.text.clone()) else { return };
        self.add_rule(make(text));
    }

    fn switch_display(&self, id: u32) {
        if id == self.display_id {
            return;
        }
        self.update_state(|s| s.display = Some(id));
        self.shared.stop.store(true, Ordering::SeqCst);
        // Relaunch so the capture target, virtual display size and overlay all follow the new display.
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        NSApplication::sharedApplication(self.mtm).terminate(None);
    }

    // ------------------------------------------------------------ dialogs

    fn front_alert(&self, title: &str, info: &str) -> Retained<NSAlert> {
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
        let a = NSAlert::new(self.mtm);
        a.setMessageText(&ns(title));
        a.setInformativeText(&ns(info));
        a
    }

    fn ask(&self, title: &str, info: &str, initial: &str) -> Option<String> {
        let a = self.front_alert(title, info);
        a.addButtonWithTitle(&ns("Save"));
        a.addButtonWithTitle(&ns("Cancel"));
        let tf = NSTextField::textFieldWithString(&ns(initial), self.mtm);
        tf.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(360.0, 24.0)));
        a.setAccessoryView(Some(&tf));
        a.window().setInitialFirstResponder(Some(&tf));
        let ok = a.runModal() == NSAlertFirstButtonReturn;
        let v = tf.stringValue().to_string().trim().to_string();
        (ok && !v.is_empty()).then_some(v)
    }

    fn confirm(&self, title: &str, info: &str) -> bool {
        let a = self.front_alert(title, info);
        a.addButtonWithTitle(&ns("OK"));
        a.addButtonWithTitle(&ns("Cancel"));
        a.runModal() == NSAlertFirstButtonReturn
    }

    pub fn show_help(&self) {
        let hk = self.shared.state.lock().unwrap().hotkey.label();
        let share = if self.is_fallback() {
            format!("In Meet, Zoom or Teams, share the window named “{VIEWER_NAME}”. (Your Mac didn't allow a virtual display, so Hush uses a window.)")
        } else {
            format!("In Meet, Zoom or Teams, choose Share entire screen, then the screen named “{VIEWER_NAME}”.")
        };
        let a = self.front_alert(
            "How to share with Hush",
            &format!("1. {share}\n\n2. Viewers see your screen with emails, keys, card and phone numbers blurred. Your own screen stays normal.\n\n3. Press {hk} to see what's hidden. Right-click a box to hide or show it; Hush remembers your choice. Drag to hide an area. Press {hk} or Esc to finish.\n\nIf Hush falls behind or is switched off, viewers see a fully blurred screen, never your raw screen."),
        );
        a.addButtonWithTitle(&ns("Got it"));
        a.runModal();
    }

    // ------------------------------------------------------------ status menu

    fn fill_status_menu(&self, menu: &NSMenu) {
        let mtm = self.mtm;
        let h = &self.handler;
        menu.removeAllItems();
        menu.setAutoenablesItems(false);
        let st = self.shared.state.lock().unwrap().clone();
        let latest = self.shared.latest();
        let stale = latest.as_ref().is_some_and(|c| !c.paused && c.at.lock().unwrap().elapsed() > self.shared.stale_after());
        let status = match &latest {
            _ if !st.enabled => "Off · viewers see a full blur".to_string(),
            None => "Starting…".to_string(),
            Some(c) if c.paused => format!("{} · viewers see a full blur", c.reason),
            Some(_) if stale => "Catching up · viewers see a full blur".to_string(),
            Some(c) => format!("Redacting · {:.1} checks/s · {} hidden", self.rate.get().2, c.lines.iter().filter(|l| l.verdict.hide).count()),
        };
        menu.addItem(&item(mtm, &status, None, h, 0));
        let share = if self.is_fallback() { format!("Share the window “{VIEWER_NAME}”") } else { format!("Share the screen “{VIEWER_NAME}”") };
        menu.addItem(&item(mtm, &share, None, h, 0));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let on = item(mtm, "Redaction on", Some(sel!(toggleEnabled:)), h, 0);
        on.setState(if st.enabled { NSControlStateValueOn } else { NSControlStateValueOff });
        menu.addItem(&on);
        let ed = item(mtm, &format!("Edit mode   {}", st.hotkey.label()), Some(sel!(toggleEdit:)), h, 0);
        ed.setState(if self.edit.get() { NSControlStateValueOn } else { NSControlStateValueOff });
        menu.addItem(&ed);
        menu.addItem(&NSMenuItem::separatorItem(mtm));

        // What to hide
        let what = item(mtm, "Choose what to hide", Some(sel!(showHelp:)), h, 0);
        let sub = NSMenu::new(mtm);
        sub.setAutoenablesItems(false);
        for (i, k) in Kind::ALL.iter().enumerate() {
            let it = item(mtm, kind_label(*k), Some(sel!(toggleKind:)), h, i as isize);
            it.setState(if st.kinds.get(*k) { NSControlStateValueOn } else { NSControlStateValueOff });
            sub.addItem(&it);
        }
        sub.addItem(&NSMenuItem::separatorItem(mtm));
        sub.addItem(&item(mtm, "Names can sometimes hide ordinary words. Turn this off if that gets in the way.", None, h, 0));
        what.setSubmenu(Some(&sub));
        menu.addItem(&what);

        // Display picker
        let disp = item(mtm, "Redacted display", Some(sel!(showHelp:)), h, 0);
        let sub = NSMenu::new(mtm);
        sub.setAutoenablesItems(false);
        let vid = self.vdisplay.as_ref().map(|v| v.id);
        for s in NSScreen::screens(mtm).iter() {
            let id = screen_id(&s);
            if Some(id) == vid {
                continue;
            }
            let it = item(mtm, &s.localizedName().to_string(), Some(sel!(pickDisplay:)), h, id as isize);
            it.setState(if id == self.display_id { NSControlStateValueOn } else { NSControlStateValueOff });
            sub.addItem(&it);
        }
        disp.setSubmenu(Some(&sub));
        menu.addItem(&disp);

        // Rules
        let rules = item(mtm, &format!("Rules ({})", st.rules.len()), Some(sel!(showHelp:)), h, 0);
        let sub = NSMenu::new(mtm);
        sub.setAutoenablesItems(false);
        if st.rules.is_empty() {
            sub.addItem(&item(mtm, "No rules yet. Use edit mode to add some.", None, h, 0));
        } else {
            sub.addItem(&item(mtm, "Click a rule to delete it", None, h, 0));
        }
        for (i, r) in st.rules.iter().enumerate() {
            sub.addItem(&item(mtm, &r.label(), Some(sel!(deleteRule:)), h, i as isize));
        }
        sub.addItem(&NSMenuItem::separatorItem(mtm));
        sub.addItem(&item(mtm, "Add hidden word…", Some(sel!(addWord:)), h, 0));
        sub.addItem(&item(mtm, "Open rules file", Some(sel!(openRules:)), h, 0));
        if !st.rules.is_empty() {
            sub.addItem(&item(mtm, "Delete all rules…", Some(sel!(clearRules:)), h, 0));
        }
        rules.setSubmenu(Some(&sub));
        menu.addItem(&rules);

        if let Some(enabled) = login_item_enabled() {
            let li = item(mtm, "Launch at login", Some(sel!(toggleLogin:)), h, 0);
            li.setState(if enabled { NSControlStateValueOn } else { NSControlStateValueOff });
            menu.addItem(&li);
        }
        menu.addItem(&item(mtm, "Models…", Some(sel!(showModels:)), h, 0));
        menu.addItem(&item(mtm, "How to share…", Some(sel!(showHelp:)), h, 0));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&item(mtm, "Quit Hush", Some(sel!(quit:)), h, 0));
    }
}

/// Show an alert before the app is fully set up (permission problems).
pub fn fatal_alert(mtm: MainThreadMarker, title: &str, info: &str, button: &str) -> bool {
    #[allow(deprecated)]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    let a = NSAlert::new(mtm);
    a.setMessageText(&ns(title));
    a.setInformativeText(&ns(info));
    a.addButtonWithTitle(&ns(button));
    a.addButtonWithTitle(&ns("Quit"));
    a.runModal() == NSAlertFirstButtonReturn
}
