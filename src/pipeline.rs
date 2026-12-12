//! Detector loop: capture → OCR → decide → redact → publish. Platform-independent:
//! capture, OCR and the window list are injected so the loop can be tested with fakes.
use crate::frame::Frame;
use crate::rules::{decide, spread, OneOffs, Rule, Verdict};
use crate::pii::Kinds;
use crate::store::State;
use crate::{tiles, Line, Rect};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PAD: f32 = 6.0;

/// A window on the redacted display, front to back, in frame coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct WinInfo {
    pub rect: Rect,
    pub bundle_id: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct CheckedLine {
    pub line: Line,
    pub verdict: Verdict,
    /// What gets blurred for this line: the private words, or the whole line. Empty when shown.
    pub boxes: Vec<Rect>,
    /// (bundle id, app name) of the window under the line.
    pub app: Option<(String, String)>,
}

/// A frame the detector has finished with. Only these are ever shown to viewers.
#[derive(Debug)]
pub struct Checked {
    /// Redacted pixels (fully mosaicked when `paused`).
    pub frame: Arc<Frame>,
    pub lines: Vec<CheckedLine>,
    /// When this frame was last confirmed to match the screen.
    pub at: Mutex<Instant>,
    pub paused: bool,
    pub reason: String,
    pub seq: u64,
}

pub trait Ocr: Send {
    fn ocr(&mut self, frame: &Frame, grids: &[(u32, u32)]) -> Result<Vec<Line>, String>;
}

/// State shared between the detector thread and the UI thread.
pub struct Shared {
    pub latest: Mutex<Option<Arc<Checked>>>,
    pub state: Mutex<State>,
    pub oneoffs: Mutex<OneOffs>,
    pub stop: AtomicBool,
    /// Set by the UI when rules change, so the current frame is decided again.
    pub dirty: AtomicBool,
    pub thorough: AtomicBool,
    /// Exponential moving average of check time, ms.
    pub avg_ms: AtomicU32,
    pub checks: AtomicU32,
}

impl Shared {
    pub fn new(state: State) -> Arc<Shared> {
        Arc::new(Shared {
            latest: Mutex::new(None),
            state: Mutex::new(state),
            oneoffs: Mutex::new(OneOffs::default()),
            stop: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            thorough: AtomicBool::new(false),
            avg_ms: AtomicU32::new(0),
            checks: AtomicU32::new(0),
        })
    }

    /// How old a result may be before viewers get the paused screen: max(1 s, 3 × average check).
    pub fn stale_after(&self) -> Duration {
        Duration::from_millis((self.avg_ms.load(Ordering::Relaxed) as u64 * 3).max(1000))
    }

    pub fn latest(&self) -> Option<Arc<Checked>> {
        self.latest.lock().unwrap().clone()
    }
}

/// Which window (front-most) holds a point.
fn app_at(wins: &[WinInfo], x: f32, y: f32) -> Option<(String, String)> {
    wins.iter().find(|w| w.rect.contains(x, y)).map(|w| (w.bundle_id.clone(), w.name.clone()))
}

/// Decide every line and build the redacted frame. Pure apart from the one-off timestamps.
pub fn redact(raw: &Frame, lines: &[Line], wins: &[WinInfo], rules: &[Rule], kinds: &Kinds, oneoffs: &mut OneOffs, now: Instant) -> (Frame, Vec<CheckedLine>) {
    let apps: Vec<Option<(String, String)>> = lines.iter().map(|l| { let (x, y) = l.rect.center(); app_at(wins, x, y) }).collect();
    let mut verdicts: Vec<Verdict> = lines.iter().zip(&apps)
        .map(|(l, a)| decide(l, a.as_ref().map(|a| a.0.as_str()), rules, kinds, oneoffs, now)).collect();
    spread(lines, &mut verdicts);
    let mut out = raw.clone();
    for r in rules.iter().filter_map(Rule::region) {
        out.mosaic(r, crate::frame::BLOCK, 0.15);
    }
    let boxes: Vec<Vec<Rect>> = lines.iter().zip(&verdicts)
        .map(|(l, v)| if v.hide { crate::locate::hide_boxes(raw, l.rect, &l.text, &v.spans, kinds, PAD) } else { Vec::new() })
        .collect();
    for b in boxes.iter().flatten() {
        out.mosaic(*b, crate::frame::BLOCK, 0.15);
    }
    let checked = lines.iter().cloned().zip(verdicts).zip(boxes).zip(apps)
        .map(|(((line, verdict), boxes), app)| CheckedLine { line, verdict, boxes, app }).collect();
    (out, checked)
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Checked,
    Unchanged,
    Paused,
}

pub struct Detector<C, A>
where
    C: FnMut() -> Result<Frame, String>,
    A: FnMut() -> Vec<WinInfo>,
{
    shared: Arc<Shared>,
    ocr: Box<dyn Ocr>,
    capture: C,
    apps: A,
    last_raw: Option<Frame>,
    last_lines: Vec<Line>,
    seq: u64,
}

impl<C, A> Detector<C, A>
where
    C: FnMut() -> Result<Frame, String>,
    A: FnMut() -> Vec<WinInfo>,
{
    pub fn new(shared: Arc<Shared>, ocr: Box<dyn Ocr>, capture: C, apps: A) -> Self {
        Detector { shared, ocr, capture, apps, last_raw: None, last_lines: Vec::new(), seq: 0 }
    }

    fn publish(&mut self, frame: Frame, lines: Vec<CheckedLine>, paused: bool, reason: &str) {
        self.seq += 1;
        let c = Checked { frame: Arc::new(frame), lines, at: Mutex::new(Instant::now()), paused, reason: reason.into(), seq: self.seq };
        *self.shared.latest.lock().unwrap() = Some(Arc::new(c));
    }

    fn publish_paused(&mut self, reason: &str, raw: Option<Frame>) {
        let mut f = raw.or_else(|| self.last_raw.clone()).unwrap_or_else(|| Frame::new(16, 16));
        f.pause_all();
        self.publish(f, Vec::new(), true, reason);
    }

    /// One iteration of the loop.
    pub fn step(&mut self) -> Step {
        let (enabled, rules, kinds) = {
            let s = self.shared.state.lock().unwrap();
            (s.enabled, s.rules.clone(), s.kinds)
        };
        let raw = match (self.capture)() {
            Ok(f) => f,
            Err(e) => {
                self.publish_paused(&format!("capture failed: {e}"), None);
                return Step::Paused;
            }
        };
        if !enabled {
            self.publish_paused("Hush paused", Some(raw));
            return Step::Paused;
        }
        let dirty = self.shared.dirty.swap(false, Ordering::SeqCst);
        let unchanged = self.last_raw.as_ref().is_some_and(|l| *l == raw);
        let latest_ok = self.shared.latest().is_some_and(|c| !c.paused);
        if unchanged && !dirty && latest_ok {
            // Same pixels as the shown frame: it is still correct, just confirm it.
            if let Some(c) = self.shared.latest() {
                *c.at.lock().unwrap() = Instant::now();
            }
            return Step::Unchanged;
        }
        let t = Instant::now();
        let lines = if unchanged {
            self.last_lines.clone()
        } else {
            let grids = tiles::passes(raw.w, raw.h, self.shared.thorough.load(Ordering::Relaxed));
            match self.ocr.ocr(&raw, &grids) {
                Ok(l) => l,
                Err(e) => {
                    self.publish_paused(&format!("detector error: {e}"), Some(raw));
                    return Step::Paused;
                }
            }
        };
        let wins = (self.apps)();
        let now = Instant::now();
        let (frame, checked) = {
            let mut oo = self.shared.oneoffs.lock().unwrap();
            oo.expire(now);
            redact(&raw, &lines, &wins, &rules, &kinds, &mut oo, now)
        };
        self.publish(frame, checked, false, "");
        let ms = t.elapsed().as_millis() as u32;
        let avg = self.shared.avg_ms.load(Ordering::Relaxed);
        self.shared.avg_ms.store(if avg == 0 { ms } else { (avg * 4 + ms) / 5 }, Ordering::Relaxed);
        self.shared.checks.fetch_add(1, Ordering::Relaxed);
        self.last_raw = Some(raw);
        self.last_lines = lines;
        Step::Checked
    }

    /// Run until `shared.stop` is set.
    pub fn run(mut self) {
        while !self.shared.stop.load(Ordering::SeqCst) {
            match self.step() {
                Step::Checked => {}
                Step::Unchanged => std::thread::sleep(Duration::from_millis(60)),
                Step::Paused => std::thread::sleep(Duration::from_millis(300)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct FakeOcr(Arc<AtomicUsize>, Vec<Line>);
    impl Ocr for FakeOcr {
        fn ocr(&mut self, _: &Frame, _: &[(u32, u32)]) -> Result<Vec<Line>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(self.1.clone())
        }
    }

    fn frame() -> Frame {
        let mut f = Frame::new(200, 100);
        for (i, b) in f.rgba.iter_mut().enumerate() {
            *b = (i * 31 % 251) as u8;
        }
        f
    }

    fn email_line() -> Line {
        Line { text: "write to a.b@example.com".into(), rect: Rect::new(20.0, 20.0, 100.0, 16.0), score: 0.9 }
    }

    fn detector(shared: Arc<Shared>, calls: Arc<AtomicUsize>, cap: impl FnMut() -> Result<Frame, String>) -> Detector<impl FnMut() -> Result<Frame, String>, impl FnMut() -> Vec<WinInfo>> {
        Detector::new(shared, Box::new(FakeOcr(calls, vec![email_line()])), cap, || vec![WinInfo { rect: Rect::new(0.0, 0.0, 200.0, 100.0), bundle_id: "com.x".into(), name: "X".into() }])
    }

    #[test]
    fn hidden_line_is_mosaicked_and_rest_untouched() {
        let shared = Shared::new(State::default());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut d = detector(shared.clone(), calls, || Ok(frame()));
        assert_eq!(d.step(), Step::Checked);
        let c = shared.latest().unwrap();
        assert!(!c.paused);
        assert!(c.lines[0].verdict.hide);
        assert_eq!(c.lines[0].app.as_ref().unwrap().0, "com.x");
        let raw = frame();
        let px = |f: &Frame, x: u32, y: u32| f.rgba[((y * f.w + x) * 4) as usize..((y * f.w + x) * 4 + 3) as usize].to_vec();
        assert_ne!(px(&c.frame, 50, 25), px(&raw, 50, 25), "inside the email line");
        assert_eq!(px(&c.frame, 180, 80), px(&raw, 180, 80), "far outside");
    }

    #[test]
    fn pipeline_error_yields_paused() {
        let shared = Shared::new(State::default());
        let mut d = detector(shared.clone(), Arc::new(AtomicUsize::new(0)), || Err("display gone".into()));
        assert_eq!(d.step(), Step::Paused);
        let c = shared.latest().unwrap();
        assert!(c.paused && c.reason.contains("display gone"));
    }

    #[test]
    fn unchanged_frame_skips_ocr() {
        let shared = Shared::new(State::default());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut d = detector(shared.clone(), calls.clone(), || Ok(frame()));
        assert_eq!(d.step(), Step::Checked);
        let seq = shared.latest().unwrap().seq;
        assert_eq!(d.step(), Step::Unchanged);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(shared.latest().unwrap().seq, seq);
        // a rule change re-decides without running OCR again
        shared.state.lock().unwrap().rules.push(Rule::ShowLine { text: "write to a.b@example.com".into() });
        shared.dirty.store(true, Ordering::SeqCst);
        assert_eq!(d.step(), Step::Checked);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(!shared.latest().unwrap().lines[0].verdict.hide);
    }

    #[test]
    fn disabled_publishes_paused() {
        let mut st = State::default();
        st.enabled = false;
        let shared = Shared::new(st);
        let calls = Arc::new(AtomicUsize::new(0));
        let mut d = detector(shared.clone(), calls.clone(), || Ok(frame()));
        assert_eq!(d.step(), Step::Paused);
        let c = shared.latest().unwrap();
        assert!(c.paused);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_ne!(*c.frame, frame());
    }

    #[test]
    fn show_app_rule_uses_window_under_line() {
        let mut st = State::default();
        st.rules.push(Rule::ShowApp { bundle_id: "com.x".into(), name: "X".into() });
        let shared = Shared::new(st);
        let mut d = detector(shared.clone(), Arc::new(AtomicUsize::new(0)), || Ok(frame()));
        d.step();
        assert!(!shared.latest().unwrap().lines[0].verdict.hide);
    }

    #[test]
    fn stale_after_has_one_second_floor() {
        let shared = Shared::new(State::default());
        assert_eq!(shared.stale_after(), Duration::from_secs(1));
        shared.avg_ms.store(700, Ordering::Relaxed);
        assert_eq!(shared.stale_after(), Duration::from_millis(2100));
    }
}
