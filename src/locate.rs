//! Where the private part of a line sits in the pixels.
//!
//! Mirage gives one box per line of text, with no word positions, and its line text is often
//! garbled (repeated fragments, dropped spaces), so it can't be lined up with the pixels. Instead,
//! each flagged line is read again with Apple Vision, which reports where every character sits.
//! Only the private values Vision finds there are blurred. Whenever Vision disagrees with Mirage
//! about what kind of private info the line holds, the whole line is blurred, as before.
use crate::pii::{self, Kinds};
use crate::Rect;
use crate::frame::Frame;
use std::ops::Range;

/// "card" and "number" are the same thing with and without a valid checksum; "labelled" and
/// "secret" are both a label followed by a value.
fn family(k: &str) -> &str {
    match k {
        "number" => "card",
        "secret" => "labelled",
        "token" => "apikey",
        k => k,
    }
}

/// Does Vision's reading account for every kind of private info Mirage saw?
pub fn agrees(mirage: &[&str], vision: &[&str]) -> bool {
    mirage.iter().all(|m| vision.iter().any(|v| family(v) == family(m)))
}

/// The boxes to blur for a hidden line. `spans` are byte ranges of `text` from `pii::spans`;
/// empty means the whole line was hidden by a rule. Falls back to the whole line whenever the
/// private values can't be placed with confidence.
pub fn hide_boxes(f: &Frame, r: Rect, text: &str, spans: &[Range<usize>], kinds: &Kinds, pad: f32) -> Vec<Rect> {
    let whole = vec![r.pad(pad)];
    let len = text.trim_end().len().max(1);
    let covered: usize = spans.iter().map(|s| s.len()).sum();
    if spans.is_empty() || covered * 10 >= len * 9 {
        return whole;
    }
    match place(f, r, text, kinds) {
        Some(boxes) if !boxes.is_empty() => {
            let side = 3f32.max(0.15 * r.h);
            boxes.iter().map(|b| {
                let y0 = b.y.min(r.y) - pad;
                let y1 = b.bottom().max(r.bottom()) + pad;
                Rect::new(b.x - side, y0, b.w + 2.0 * side, y1 - y0)
            }).collect()
        }
        _ => whole,
    }
}

#[cfg(target_os = "macos")]
fn place(f: &Frame, r: Rect, text: &str, kinds: &Kinds) -> Option<Vec<Rect>> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    // Vision costs ~10–40 ms a line; unchanged lines come back every check, so remember answers.
    static CACHE: Mutex<Option<HashMap<(String, [i32; 4], Kinds), Option<Vec<Rect>>>>> = Mutex::new(None);
    let key = (text.to_string(), [r.x as i32, r.y as i32, r.w as i32, r.h as i32], *kinds);
    if let Some(hit) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(&key)) {
        return hit.clone();
    }
    let ans = crate::mac::vision::read(f, r, kinds).and_then(|v| {
        let ok = agrees(&pii::detect_with(text, kinds), &v.kinds);
        if std::env::var_os("VEIL_LOCATE_DEBUG").is_some() && !ok {
            eprintln!("locate: vision {:?} vs mirage {:?} for {text:?}", v.kinds, pii::detect_with(text, kinds));
        }
        ok.then_some(v.boxes)
    });
    let mut c = CACHE.lock().unwrap();
    let c = c.get_or_insert_with(HashMap::new);
    if c.len() > 4000 {
        c.clear();
    }
    c.insert(key, ans.clone());
    ans
}

#[cfg(not(target_os = "macos"))]
fn place(_: &Frame, _: Rect, _: &str, _: &Kinds) -> Option<Vec<Rect>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_must_agree() {
        assert!(agrees(&["card"], &["number"]));
        assert!(agrees(&["email", "phone"], &["phone", "email", "labelled"]));
        assert!(!agrees(&["email", "card"], &["email"]));
    }

    #[test]
    fn empty_spans_mean_whole_line() {
        let f = Frame::new(100, 40);
        let r = Rect::new(5.0, 5.0, 80.0, 20.0);
        assert_eq!(hide_boxes(&f, r, "Card on", &[], &Kinds::default(), 6.0), vec![r.pad(6.0)]);
        // nothing readable in a blank frame: whole line
        assert_eq!(hide_boxes(&f, r, "Card 4111 1111 1111 1111", &[5..24], &Kinds::default(), 6.0), vec![r.pad(6.0)]);
    }

    /// Vision on the real fixture: the card number is boxed, its label is not.
    #[cfg(target_os = "macos")]
    #[test]
    fn vision_boxes_only_the_value() {
        let f = Frame::from_png(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pii_18px.png"))).unwrap();
        let v = crate::mac::vision::read(&f, Rect::new(0.0, 0.0, f.w as f32, f.h as f32), &Kinds::default()).expect("vision read");
        eprintln!("kinds {:?} boxes {:?}", v.kinds, v.boxes);
        assert!(!v.boxes.is_empty());
        assert!(v.boxes.iter().all(|b| b.w < f.w as f32 * 0.8), "boxes are narrower than the image");
    }
}
