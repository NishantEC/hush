//! Hush: menu-bar app that shows meeting viewers a redacted copy of your screen.
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWorkspace};
use objc2_foundation::{NSBundle, NSString, NSURL};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use veil::mac::{apps, capture, ffi::*, ui, vdisplay};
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

fn find_weights() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("VEIL_WEIGHTS") {
        c.push(p.into());
    }
    if let Some(r) = NSBundle::mainBundle().resourcePath() {
        c.push(PathBuf::from(r.to_string()).join("mirage.cact"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            c.push(d.join("../Resources/mirage.cact"));
        }
    }
    // dev fallback; left out of bundle builds so the build machine's path isn't shipped
    if option_env!("VEIL_BUNDLE").is_none() {
        c.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/mirage.cact"));
    }
    c.into_iter().find(|p| p.is_file())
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

    let Some(weights) = find_weights() else {
        ui::fatal_alert(mtm, "Hush is missing its model file", "mirage.cact was not found. Reinstall Hush.", "OK");
        return;
    };
    let mirage = match Mirage::load(&weights) {
        Ok(m) => m,
        Err(e) => {
            ui::fatal_alert(mtm, "Hush could not start its detector", &e, "OK");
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

    let shared = Shared::new(state.clone());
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
