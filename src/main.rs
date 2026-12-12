//! Hush: menu-bar app that shows meeting viewers a redacted copy of your screen.
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWorkspace};
use objc2_foundation::{NSString, NSURL};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use veil::mac::{apps, capture, ffi::*, models_ui, ui, vdisplay};
use veil::models;
use veil::mirage::{CachedOcr, Mirage, TileCache};
use veil::pipeline::{Detector, Shared};
use veil::store::{self, State};

extern "C" {
    fn flock(fd: i32, op: i32) -> i32;
}

/// Hold an exclusive lock for the life of the process, so two copies never make two displays.
fn single_instance(dir: &std::path::Path) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(dir).ok()?;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("veil.lock")).ok()?;
    let start = Instant::now();
    // a relaunch (display switch) waits for the old process to exit
    while start.elapsed() < Duration::from_secs(6) {
        if unsafe { flock(f.as_raw_fd(), 2 | 4) } == 0 {
            return Some(f);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

/// The reader to start with: the active installed one first, then the dev fallbacks.
/// `id` is the installed model's id (None for a dev file).
struct Reader {
    id: Option<String>,
    weights: PathBuf,
}

fn find_weights(state: &State, models_root: &std::path::Path) -> Option<Reader> {
    if let Some(r) = models::active_reader(state, models_root) {
        match (r.engine.as_str(), r.files.first()) {
            ("cactus-vision", Some(f)) => return Some(Reader { id: Some(r.id), weights: f.clone() }),
            // HOOK(apple-vision): a reader with engine "apple-vision" has no files. Start the Apple Vision
            // reader (src/mac/vision_reader.rs) here, and return it instead of falling through.
            (engine, _) => eprintln!("veil: active reader {} uses engine {engine}, which this build cannot start", r.id),
        }
    }
    // dev fallbacks
    let mut c: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("VEIL_WEIGHTS") {
        c.push(p.into());
    }
    // left out of bundle builds so the build machine's path isn't shipped
    if option_env!("VEIL_BUNDLE").is_none() {
        c.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/mirage.cact"));
    }
    c.into_iter().find(|p| p.is_file()).map(|weights| Reader { id: None, weights })
}

fn active_displays() -> Vec<u32> {
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) };
    ids[..n as usize].to_vec()
}

fn main() {
    veil::pii::set_name_finder(Box::new(veil::mac::names::NlNames));
    let mtm = MainThreadMarker::new().expect("main thread");
    let nsapp = NSApplication::sharedApplication(mtm);
    nsapp.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let state_path = store::default_path();
    let Some(_lock) = single_instance(state_path.parent().unwrap()) else {
        ui::fatal_alert(mtm, "Hush is already running", "Look for the Hush icon in the menu bar.", "OK");
        return;
    };
    let state_path = store::migrate_legacy(&state_path);
    let mut state = State::load(&state_path);

    if !unsafe { CGPreflightScreenCaptureAccess() } {
        unsafe { CGRequestScreenCaptureAccess() };
        if ui::fatal_alert(mtm, "Hush needs Screen Recording permission",
            "Hush reads your screen on this Mac to find private info. Nothing leaves your Mac.\n\nTurn on Hush in System Settings → Privacy & Security → Screen & System Audio Recording, then open Hush again.",
            "Open System Settings") {
            if let Some(url) = NSURL::URLWithString(&NSString::from_str("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")) {
                NSWorkspace::sharedWorkspace().openURL(&url);
            }
        }
        return;
    }

    let shared = Shared::new(state.clone());
    let reader = find_weights(&state, &models::root_for(&state_path));
    models_ui::init(mtm, shared.clone(), state_path.clone(), reader.as_ref().and_then(|r| r.id.clone()));
    let Some(reader) = reader else {
        // no model yet: friendly first-run window instead of an error
        models_ui::show_first_run(None);
        nsapp.run();
        return;
    };
    let mirage = match Mirage::load(&reader.weights) {
        Ok(m) => m,
        Err(e) => {
            models_ui::show_first_run(Some(format!("The installed model could not start ({e}). Choose or download another one.")));
            nsapp.run();
            return;
        }
    };

    let display_id = state.display.filter(|d| active_displays().contains(d)).unwrap_or_else(|| unsafe { CGMainDisplayID() });
    let b = unsafe { CGDisplayBounds(display_id) };
    let (w, h) = (b.size.width as u32, b.size.height as u32);
    let vd = if std::env::var_os("VEIL_NO_VDISPLAY").is_some() {
        None
    } else {
        match vdisplay::create(ui::VIEWER_NAME, w, h) {
            Ok(v) => {
                vdisplay::place_off_corner(v.id, display_id);
                Some(v)
            }
            Err(e) => {
                eprintln!("veil: virtual display unavailable ({e}); using a window");
                None
            }
        }
    };
    eprintln!("veil: redacting display {display_id} ({w}x{h} pt), viewer display {:?}", vd.as_ref().map(|v| v.id));

    let app = ui::App::install(mtm, shared.clone(), state_path.clone(), display_id, vd);

    let det_shared = shared.clone();
    std::thread::Builder::new().name("veil-detector".into()).spawn(move || {
        let mut target: Option<capture::ScTarget> = None;
        let mut refreshed = Instant::now();
        let capture = move || {
            // Rebuild the filter every 10 s so new Hush windows stay excluded, and after errors.
            if target.is_none() || refreshed.elapsed() > Duration::from_secs(10) {
                let b = unsafe { CGDisplayBounds(display_id) };
                target = Some(capture::target(display_id, b.size.width as u32, b.size.height as u32)?);
                refreshed = Instant::now();
            }
            let r = capture::capture(target.as_ref().unwrap());
            if let (Ok(f), Some(p)) = (&r, std::env::var_os("VEIL_DUMP").filter(|p| !std::path::Path::new(p).exists())) {
                let _ = f.save_png(std::path::Path::new(&p));
            }
            if r.is_err() {
                target = None;
            }
            r
        };
        let mut names = apps::AppNames::default();
        let windows = move || apps::windows(unsafe { CGDisplayBounds(display_id) }, &mut names);
        Detector::new(det_shared, Box::new(CachedOcr { mirage, cache: TileCache::default() }), capture, windows).run();
    }).expect("detector thread");

    if !state.onboarded {
        app.show_help();
        state.onboarded = true;
        shared.state.lock().unwrap().onboarded = true;
        let _ = shared.state.lock().unwrap().save(&state_path);
    }
    nsapp.run();
}
