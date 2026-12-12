//! Models window, first-run window and "open a .hushmodel file" handling.
//! All downloads go through `super::download`; all installs through `models::install_into`.
use super::download::{self, Transfer};
use crate::models::{self, Index, IndexEntry};
use crate::pipeline::Shared;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;

/// The model the first-run window offers: id in the directory and the size shown on the button.
const FIRST_RUN_ID: &str = "mirage";
const FIRST_RUN_LABEL: &str = "Download Mirage (22 MB)";
const WIDTH: f64 = 520.0;

enum IndexState {
    Idle,
    Loading(Transfer),
    Loaded(Vec<IndexEntry>),
    Failed(String),
}

struct Dl {
    entry: IndexEntry,
    transfer: Transfer,
    label: Retained<NSTextField>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Manage,
    FirstRun,
}

pub struct ModelsUi {
    mtm: MainThreadMarker,
    shared: Arc<Shared>,
    state_path: PathBuf,
    root: PathBuf,
    /// Id of the reader this process started with (None = dev fallback file).
    running_reader: Option<String>,
    handler: Retained<ModelsHandler>,
    window: RefCell<Option<Retained<NSWindow>>>,
    mode: Cell<Mode>,
    /// True when Hush is showing only the first-run window (no detector, no menu bar icon).
    standalone: Cell<bool>,
    index: RefCell<IndexState>,
    /// First-run: start downloading this id as soon as the list arrives.
    auto: RefCell<Option<String>>,
    download: RefCell<Option<Dl>>,
    message: RefCell<String>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    _delegate: RefCell<Option<Retained<AppDelegate>>>,
}

thread_local! {
    static UI: RefCell<Option<Rc<ModelsUi>>> = const { RefCell::new(None) };
}

fn with_ui<R>(f: impl FnOnce(&Rc<ModelsUi>) -> R) -> Option<R> {
    let ui = UI.with(|u| u.borrow().clone())?;
    Some(f(&ui))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

define_class!(
    /// Target for the buttons in the models windows.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushModelsHandler"]
    struct ModelsHandler;

    unsafe impl NSObjectProtocol for ModelsHandler {}

    impl ModelsHandler {
        #[unsafe(method(useModel:))]
        fn use_model(&self, s: &NSButton) {
            let i = s.tag() as usize;
            with_ui(|u| u.use_model(i));
        }
        #[unsafe(method(removeModel:))]
        fn remove_model(&self, s: &NSButton) {
            let i = s.tag() as usize;
            with_ui(|u| u.remove_model(i));
        }
        #[unsafe(method(getEntry:))]
        fn get_entry(&self, s: &NSButton) {
            let i = s.tag() as usize;
            with_ui(|u| u.get_entry(i));
        }
        #[unsafe(method(cancelDownload:))]
        fn cancel_download(&self, _s: &AnyObject) {
            with_ui(|u| u.cancel_download());
        }
        #[unsafe(method(refreshList:))]
        fn refresh_list(&self, _s: &AnyObject) {
            with_ui(|u| u.load_index(None));
        }
        #[unsafe(method(toggleOffline:))]
        fn toggle_offline(&self, _s: &AnyObject) {
            with_ui(|u| u.toggle_offline());
        }
        #[unsafe(method(firstRunDownload:))]
        fn first_run_download(&self, _s: &AnyObject) {
            with_ui(|u| u.first_run_download());
        }
        #[unsafe(method(openPage:))]
        fn open_page(&self, _s: &AnyObject) {
            with_ui(|u| u.open_page());
        }
        #[unsafe(method(chooseFile:))]
        fn choose_file(&self, _s: &AnyObject) {
            with_ui(|u| u.choose_file());
        }
        #[unsafe(method(restartApp:))]
        fn restart_app(&self, _s: &AnyObject) {
            with_ui(|u| u.relaunch());
        }
        #[unsafe(method(closeWindow:))]
        fn close_window(&self, _s: &AnyObject) {
            with_ui(|u| u.close());
        }
        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _s: &AnyObject) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

define_class!(
    /// Receives double-clicked `.hushmodel` files, and quits the first-run window's app when it closes.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HushAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            let paths: Vec<PathBuf> = urls.iter().filter_map(|u| u.path()).map(|p| PathBuf::from(p.to_string())).collect();
            with_ui(|u| u.open_files(&paths));
        }
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminate_after_last(&self, _app: &NSApplication) -> bool {
            with_ui(|u| u.standalone.get()).unwrap_or(false)
        }
    }
);

/// Set up model handling. Call once on the main thread before `NSApplication::run`, so a
/// double-clicked pack that launched Hush is delivered to the right place.
pub fn init(mtm: MainThreadMarker, shared: Arc<Shared>, state_path: PathBuf, running_reader: Option<String>) {
    let root = models::root_for(&state_path);
    let this = ModelsHandler::alloc(mtm).set_ivars(());
    let handler: Retained<ModelsHandler> = unsafe { msg_send![super(this), init] };
    let this = AppDelegate::alloc(mtm).set_ivars(());
    let delegate: Retained<AppDelegate> = unsafe { msg_send![super(this), init] };
    NSApplication::sharedApplication(mtm).setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let ui = Rc::new(ModelsUi {
        mtm, shared, state_path, root, running_reader, handler,
        window: RefCell::new(None), mode: Cell::new(Mode::Manage), standalone: Cell::new(false), index: RefCell::new(IndexState::Idle),
        auto: RefCell::new(None), download: RefCell::new(None), message: RefCell::new(String::new()),
        timer: RefCell::new(None), _delegate: RefCell::new(Some(delegate)),
    });
    UI.with(|u| *u.borrow_mut() = Some(ui));
}

/// Menu item "Models…".
pub fn show_models() {
    with_ui(|u| u.show(Mode::Manage));
}

/// Friendly window for "no usable reader". `problem` explains why an installed one failed.
pub fn show_first_run(problem: Option<String>) {
    with_ui(|u| {
        u.standalone.set(true);
        if let Some(p) = problem {
            *u.message.borrow_mut() = p;
        }
        u.show(Mode::FirstRun)
    });
}

impl ModelsUi {
    fn never_online(&self) -> bool {
        self.shared.state.lock().unwrap().never_online
    }

    fn edit_state<R>(&self, f: impl FnOnce(&mut crate::store::State) -> R) -> R {
        let mut s = self.shared.state.lock().unwrap();
        let r = f(&mut s);
        if let Err(e) = s.save(&self.state_path) {
            eprintln!("veil: could not save state: {e}");
        }
        r
    }

    fn active_reader_id(&self) -> Option<String> {
        let s = self.shared.state.lock().unwrap();
        models::active_reader(&s, &self.root).map(|r| r.id)
    }

    /// True when no installed reader is usable (used to decide if closing the window quits).
    fn no_reader(&self) -> bool {
        self.active_reader_id().is_none()
    }

    fn set_message(&self, m: impl Into<String>) {
        *self.message.borrow_mut() = m.into();
    }

    // ------------------------------------------------------------ actions

    fn use_model(&self, i: usize) {
        let Some(m) = self.shared.state.lock().unwrap().models.installed.get(i).cloned() else { return };
        self.edit_state(|s| s.models.active.insert(m.role.clone(), m.id.clone()));
        self.set_message(format!("{} will be used the next time Hush starts.", m.name));
        self.rebuild();
    }

    fn remove_model(&self, i: usize) {
        let Some(m) = self.shared.state.lock().unwrap().models.installed.get(i).cloned() else { return };
        let r = self.edit_state(|s| models::uninstall(&self.root, s, &m.id));
        self.set_message(match r {
            Ok(()) => format!("{} removed.", m.name),
            Err(e) => e.to_string(),
        });
        self.rebuild();
    }

    fn toggle_offline(&self) {
        let on = self.edit_state(|s| {
            s.never_online = !s.never_online;
            s.never_online
        });
        if on {
            self.cancel_download();
            *self.index.borrow_mut() = IndexState::Idle;
            *self.auto.borrow_mut() = None;
        }
        self.rebuild();
    }

    fn load_index(&self, auto: Option<String>) {
        *self.auto.borrow_mut() = auto;
        let url = models::resolve_url(&download::base_url(), models::INDEX_PATH);
        match download::start(&url, self.never_online()) {
            Ok(t) => {
                *self.index.borrow_mut() = IndexState::Loading(t);
                self.start_timer();
            }
            Err(e) => *self.index.borrow_mut() = IndexState::Failed(e),
        }
        self.rebuild();
    }

    fn get_entry(&self, i: usize) {
        let entry = match &*self.index.borrow() {
            IndexState::Loaded(v) => v.get(i).cloned(),
            _ => None,
        };
        if let Some(e) = entry {
            self.begin_download(e);
        }
    }

    fn begin_download(&self, entry: IndexEntry) {
        let url = models::resolve_url(&download::base_url(), &entry.url);
        match download::start(&url, self.never_online()) {
            Ok(transfer) => {
                let label = NSTextField::labelWithString(&ns("Starting…"), self.mtm);
                *self.download.borrow_mut() = Some(Dl { entry, transfer, label });
                self.set_message("");
                self.start_timer();
            }
            Err(e) => self.set_message(e),
        }
        self.rebuild();
    }

    fn cancel_download(&self) {
        if let Some(d) = self.download.borrow_mut().take() {
            d.transfer.cancel();
            self.set_message("Download cancelled.");
        }
        self.rebuild();
    }

    fn first_run_download(&self) {
        // one click: fetch the list, then the pack
        let known = match &*self.index.borrow() {
            IndexState::Loaded(v) => v.iter().find(|e| e.id == FIRST_RUN_ID).cloned(),
            _ => None,
        };
        match known {
            Some(e) => self.begin_download(e),
            None => {
                self.set_message("");
                self.load_index(Some(FIRST_RUN_ID.to_string()));
            }
        }
    }

    fn open_page(&self) {
        if let Err(e) = download::open_models_page(self.never_online()) {
            self.set_message(e);
            self.rebuild();
        }
    }

    fn choose_file(&self) {
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
        let panel = NSOpenPanel::openPanel(self.mtm);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        panel.setMessage(Some(&ns("Choose a Hush model file (.hushmodel)")));
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[ns(models::PACK_EXT)])));
        if panel.runModal() == NSModalResponseOK {
            if let Some(p) = panel.URL().and_then(|u| u.path()) {
                self.open_files(&[PathBuf::from(p.to_string())]);
            }
        }
    }

    /// Install packs from disk (double-click, Open With, or the file chooser).
    pub fn open_files(&self, paths: &[PathBuf]) {
        for p in paths {
            let result = std::fs::read(p).map_err(|e| format!("Could not read {}: {e}", p.display())).and_then(|b| self.install_bytes(&b));
            match result {
                Ok(done) => self.after_install(&done, true),
                Err(e) => {
                    self.set_message(e.clone());
                    self.alert("Could not install this model", &e);
                    self.rebuild();
                }
            }
        }
    }

    /// The one install path for both ways in. Returns the "installed" message.
    fn install_bytes(&self, bytes: &[u8]) -> Result<String, String> {
        let standalone = self.standalone.get();
        let m = self
            .edit_state(|s| {
                let m = models::install_into(bytes, &self.root, s)?;
                if standalone {
                    // nothing is running yet: whatever was just installed is what the user wants
                    s.models.active.insert(m.role.clone(), m.id.clone());
                }
                Ok(m)
            })
            .map_err(|e: models::ModelError| e.to_string())?;
        Ok(format!("{} installed", m.name))
    }

    fn after_install(&self, done: &str, with_alert: bool) {
        self.set_message(format!("{done}."));
        if self.standalone.get() && !self.no_reader() {
            self.relaunch();
            return;
        }
        let active = self.active_reader_id();
        let restart = active.is_some() && active != self.running_reader;
        if with_alert {
            self.alert(done, if restart { "Restart Hush to start using it." } else { "You can manage models from the Hush menu → Models…" });
        }
        self.rebuild();
    }

    fn alert(&self, title: &str, info: &str) {
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
        let a = NSAlert::new(self.mtm);
        a.setMessageText(&ns(title));
        a.setInformativeText(&ns(info));
        a.addButtonWithTitle(&ns("OK"));
        a.runModal();
    }

    fn relaunch(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        NSApplication::sharedApplication(self.mtm).terminate(None);
    }

    fn close(&self) {
        if let Some(w) = self.window.borrow().as_ref() {
            w.orderOut(None);
        }
        if self.standalone.get() {
            NSApplication::sharedApplication(self.mtm).terminate(None);
        }
    }

    // ------------------------------------------------------------ polling

    fn start_timer(&self) {
        if self.timer.borrow().is_some() {
            return;
        }
        let block = RcBlock::new(|_t: NonNull<NSTimer>| {
            with_ui(|u| u.tick());
        });
        let t = unsafe { NSTimer::timerWithTimeInterval_repeats_block(0.15, true, &block) };
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes) };
        *self.timer.borrow_mut() = Some(t);
    }

    fn stop_timer(&self) {
        if let Some(t) = self.timer.borrow_mut().take() {
            t.invalidate();
        }
    }

    fn tick(&self) {
        // list
        let finished = match &*self.index.borrow() {
            IndexState::Loading(t) => t.poll(),
            _ => None,
        };
        if let Some(res) = finished {
            let parsed = res.and_then(|b| if b.len() > (1 << 20) { Err("The model list is too large.".into()) } else { models::parse_index(&b) });
            match parsed {
                Ok(Index { models: v, .. }) => {
                    let v: Vec<IndexEntry> = v.into_iter().filter(|e| e.usable()).collect();
                    let auto = self.auto.borrow_mut().take();
                    *self.index.borrow_mut() = IndexState::Loaded(v.clone());
                    if let Some(id) = auto {
                        match v.into_iter().find(|e| e.id == id) {
                            Some(e) => self.begin_download(e),
                            None => {
                                self.set_message("That model is not in the list right now.");
                                self.rebuild();
                            }
                        }
                    } else {
                        self.rebuild();
                    }
                }
                Err(e) => {
                    *self.index.borrow_mut() = IndexState::Failed(e);
                    self.rebuild();
                }
            }
        }
        // download
        let mut done: Option<(IndexEntry, Result<Vec<u8>, String>)> = None;
        if let Some(d) = self.download.borrow().as_ref() {
            match d.transfer.poll() {
                Some(r) => done = Some((d.entry.clone(), r)),
                None => {
                    let (got, total) = d.transfer.progress();
                    let total = total.unwrap_or(d.entry.size).max(1);
                    d.label.setStringValue(&ns(&format!("Downloading… {}%", (got * 100 / total).min(100))));
                }
            }
        }
        if let Some((entry, res)) = done {
            *self.download.borrow_mut() = None;
            let outcome = res.and_then(|bytes| {
                if !models::sha256_hex(&bytes).eq_ignore_ascii_case(&entry.sha256) {
                    return Err("The download did not match its checksum, so nothing was installed. Try again.".to_string());
                }
                self.install_bytes(&bytes)
            });
            match outcome {
                Ok(done) => self.after_install(&done, false),
                Err(e) => {
                    self.set_message(e);
                    self.rebuild();
                }
            }
        }
        let busy = self.download.borrow().is_some() || matches!(&*self.index.borrow(), IndexState::Loading(_));
        if !busy {
            self.stop_timer();
        }
    }

    // ------------------------------------------------------------ window

    fn show(&self, mode: Mode) {
        self.mode.set(mode);
        if self.window.borrow().is_none() {
            let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
            let w = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(self.mtm),
                    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, 300.0)),
                    style,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { w.setReleasedWhenClosed(false) };
            *self.window.borrow_mut() = Some(w);
        }
        self.rebuild();
        if let Some(w) = self.window.borrow().as_ref() {
            w.center();
            #[allow(deprecated)]
            NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
            w.makeKeyAndOrderFront(None);
        }
    }

    fn text(&self, s: &str, bold: bool, secondary: bool, width: f64) -> Retained<NSTextField> {
        let l = NSTextField::wrappingLabelWithString(&ns(s), self.mtm);
        let font = if bold { NSFont::boldSystemFontOfSize(13.0) } else { NSFont::systemFontOfSize(13.0) };
        l.setFont(Some(&font));
        if secondary {
            l.setTextColor(Some(&NSColor::secondaryLabelColor()));
        }
        l.setPreferredMaxLayoutWidth(width);
        l.widthAnchor().constraintEqualToConstant(width).setActive(true);
        l
    }

    fn button(&self, title: &str, action: objc2::runtime::Sel, tag: isize) -> Retained<NSButton> {
        let b = unsafe { NSButton::buttonWithTitle_target_action(&ns(title), Some(&*self.handler), Some(action), self.mtm) };
        b.setTag(tag);
        b
    }

    fn vstack(&self, views: &[Retained<NSView>]) -> Retained<NSStackView> {
        let s = NSStackView::stackViewWithViews(&NSArray::from_retained_slice(views), self.mtm);
        s.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        s.setAlignment(NSLayoutAttribute::Leading);
        s.setSpacing(10.0);
        s
    }

    fn row(&self, views: &[Retained<NSView>]) -> Retained<NSView> {
        let s = NSStackView::stackViewWithViews(&NSArray::from_retained_slice(views), self.mtm);
        s.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        s.setAlignment(NSLayoutAttribute::CenterY);
        s.setSpacing(8.0);
        Retained::into_super(s)
    }

    fn rebuild(&self) {
        let Some(win) = self.window.borrow().clone() else { return };
        let inner = WIDTH - 40.0;
        let mut v: Vec<Retained<NSView>> = Vec::new();
        let up = |t: Retained<NSTextField>| -> Retained<NSView> { Retained::into_super(Retained::into_super(t)) };
        let ub = |b: Retained<NSButton>| -> Retained<NSView> { Retained::into_super(Retained::into_super(b)) };
        let offline = self.never_online();
        let msg = self.message.borrow().clone();

        if self.mode.get() == Mode::FirstRun {
            win.setTitle(&ns("Welcome to Hush"));
            v.push(up(self.text("Hush needs a model to read your screen", true, false, inner)));
            v.push(up(self.text("Models are separate downloads, so Hush itself stays small. The model runs on your Mac. Nothing you share or see is uploaded.", false, true, inner)));
            if !msg.is_empty() {
                v.push(up(self.text(&msg, false, false, inner)));
            }
            if let Some(d) = self.download.borrow().as_ref() {
                v.push(up(d.label.clone()));
                v.push(ub(self.button("Cancel", sel!(cancelDownload:), 0)));
            } else if matches!(&*self.index.borrow(), IndexState::Loading(_)) {
                v.push(up(self.text("Looking for Mirage…", false, true, inner)));
            } else {
                if let IndexState::Failed(e) = &*self.index.borrow() {
                    v.push(up(self.text(e, false, true, inner)));
                }
                let mut buttons = Vec::new();
                if !offline {
                    let b = self.button(FIRST_RUN_LABEL, sel!(firstRunDownload:), 0);
                    b.setKeyEquivalent(&ns("\r"));
                    buttons.push(ub(b));
                    buttons.push(ub(self.button("Open the models page", sel!(openPage:), 0)));
                }
                buttons.push(ub(self.button("Choose a model file…", sel!(chooseFile:), 0)));
                v.push(self.row(&buttons));
            }
            if offline {
                v.push(up(self.text("“Never go online” is on, so downloads are off. Get a .hushmodel file from another Mac and open it here.", false, true, inner)));
            }
            v.push(ub(self.button("Quit Hush", sel!(quitApp:), 0)));
        } else {
            win.setTitle(&ns("Models"));
            v.push(up(self.text("Models", true, false, inner)));
            v.push(up(self.text("A model is what Hush uses to read your screen. Install one by opening a .hushmodel file, or download one below.", false, true, inner)));
            let (installed, active) = {
                let s = self.shared.state.lock().unwrap();
                (s.models.installed.clone(), s.models.active.clone())
            };
            v.push(up(self.text("Installed", true, false, inner)));
            if installed.is_empty() {
                v.push(up(self.text("No models installed.", false, true, inner)));
            }
            for (i, m) in installed.iter().enumerate() {
                let on = active.get(&m.role) == Some(&m.id);
                let role = if m.role == "reader" { "Reader" } else { "Checker" };
                let title = format!("{} {}\n{role}{}", m.name, m.version, if on { " · In use" } else { "" });
                let mut r = vec![up(self.text(&title, false, false, inner - 170.0))];
                if !on {
                    r.push(ub(self.button("Use", sel!(useModel:), i as isize)));
                }
                r.push(ub(self.button("Remove", sel!(removeModel:), i as isize)));
                v.push(self.row(&r));
            }
            let active_reader = self.active_reader_id();
            if active_reader.is_some() && active_reader != self.running_reader {
                v.push(up(self.text("Hush needs a restart to switch models.", false, true, inner)));
                v.push(ub(self.button("Restart Hush", sel!(restartApp:), 0)));
            }

            v.push(up(self.text("Get more models", true, false, inner)));
            if offline {
                v.push(up(self.text("Downloads are off because “Never go online” is on.", false, true, inner)));
            } else {
                match &*self.index.borrow() {
                    IndexState::Idle => v.push(ub(self.button("Show available models", sel!(refreshList:), 0))),
                    IndexState::Loading(_) => v.push(up(self.text("Loading the list…", false, true, inner))),
                    IndexState::Failed(e) => {
                        v.push(up(self.text(e, false, true, inner)));
                        v.push(ub(self.button("Try again", sel!(refreshList:), 0)));
                    }
                    IndexState::Loaded(list) => {
                        let mut shown = 0;
                        for (i, e) in list.iter().enumerate() {
                            let have = installed.iter().find(|m| m.id == e.id);
                            if have.is_some_and(|m| m.version == e.version) {
                                continue;
                            }
                            shown += 1;
                            let role = if e.role == "reader" { "Reader" } else { "Checker" };
                            let mut sub = format!("{role} · {}", e.size_label());
                            if let Some(r) = e.recall {
                                sub += &format!(" · finds {:.0}%", if r <= 1.0 { r * 100.0 } else { r });
                            }
                            if let Some(f) = e.false_blurs {
                                sub += &format!(" · {f:.0} false blurs");
                            }
                            if let Some(ms) = e.median_ms {
                                sub += &format!(" · {ms:.0} ms");
                            }
                            let mut title = format!("{} {}\n{sub}", e.name, e.version);
                            if !e.description.is_empty() {
                                title += &format!("\n{}", e.description);
                            }
                            let mut r = vec![up(self.text(&title, false, false, inner - 110.0))];
                            let dl = self.download.borrow();
                            match dl.as_ref() {
                                Some(d) if d.entry.id == e.id => {
                                    r.push(up(d.label.clone()));
                                    r.push(ub(self.button("Cancel", sel!(cancelDownload:), 0)));
                                }
                                Some(_) => {}
                                None => r.push(ub(self.button(if have.is_some() { "Update" } else { "Download" }, sel!(getEntry:), i as isize))),
                            }
                            v.push(self.row(&r));
                        }
                        if shown == 0 {
                            v.push(up(self.text("You have every available model.", false, true, inner)));
                        }
                        v.push(ub(self.button("Refresh list", sel!(refreshList:), 0)));
                    }
                }
            }
            v.push(ub(self.button("Choose a model file…", sel!(chooseFile:), 0)));
            if !msg.is_empty() {
                v.push(up(self.text(&msg, false, false, inner)));
            }
            let cb = unsafe { NSButton::checkboxWithTitle_target_action(&ns("Never go online"), Some(&*self.handler), Some(sel!(toggleOffline:)), self.mtm) };
            cb.setState(if offline { NSControlStateValueOn } else { NSControlStateValueOff });
            v.push(ub(cb));
            v.push(up(self.text("Hush only goes online when you click Refresh or Download, and only to the model directory. With this on, it never does.", false, true, inner)));
            v.push(ub(self.button("Done", sel!(closeWindow:), 0)));
        }
        let stack = self.vstack(&v);
        stack.setEdgeInsets(NSEdgeInsets { top: 20.0, left: 20.0, bottom: 20.0, right: 20.0 });
        win.setContentView(Some(&stack));
        let size = stack.fittingSize();
        win.setContentSize(NSSize::new(WIDTH, size.height.max(120.0)));
    }
}
