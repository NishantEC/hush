//! User rules, fuzzy matching and the hide/show decision for one OCR line.
use crate::{pii, Line, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MATCH_THRESHOLD: f32 = 0.85;
pub const ONEOFF_TTL: Duration = Duration::from_secs(10);

/// Lowercase, fold common OCR confusions, collapse whitespace.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            '0' => 'o',
            '1' | 'i' | '|' | '!' => 'l',
            '5' => 's',
            '8' => 'b',
            c => c,
        };
        if c.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Similarity in 0..=1 between two normalized strings.
pub fn ratio(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (normalize(a).chars().collect(), normalize(b).chars().collect());
    let m = a.len().max(b.len());
    if m == 0 {
        return 1.0;
    }
    1.0 - levenshtein(&a, &b) as f32 / m as f32
}

/// Does `hay` contain something within `thr` similarity of `needle`? (Sellers approximate substring.)
pub fn contains_fuzzy(hay: &str, needle: &str, thr: f32) -> bool {
    let n: Vec<char> = normalize(needle).chars().collect();
    let h: Vec<char> = normalize(hay).chars().collect();
    if n.is_empty() {
        return false;
    }
    // dp[j] = edit distance of needle[..j] ending at current hay position
    let mut prev: Vec<usize> = (0..=n.len()).collect();
    let mut best = prev[n.len()];
    for hc in &h {
        let mut cur = vec![0usize; n.len() + 1];
        for j in 0..n.len() {
            let cost = usize::from(n[j] != *hc);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        best = best.min(cur[n.len()]);
        prev = cur;
    }
    1.0 - best as f32 / n.len() as f32 >= thr
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rule {
    HideLine { text: String },
    HidePhrase { text: String },
    ShowLine { text: String },
    ShowApp { bundle_id: String, name: String },
    /// Relative to the redacted display, in points.
    HideRegion { x: f32, y: f32, w: f32, h: f32 },
}

impl Rule {
    pub fn label(&self) -> String {
        let cut = |s: &str| if s.chars().count() > 40 { format!("{}…", s.chars().take(40).collect::<String>()) } else { s.to_string() };
        match self {
            Rule::HideLine { text } => format!("Hide line: {}", cut(text)),
            Rule::HidePhrase { text } => format!("Hide lines containing: {}", cut(text)),
            Rule::ShowLine { text } => format!("Show line: {}", cut(text)),
            Rule::ShowApp { name, .. } => format!("Show everything in {name}"),
            Rule::HideRegion { x, y, w, h } => format!("Hide area {}×{} at {},{}", *w as i32, *h as i32, *x as i32, *y as i32),
        }
    }
    pub fn region(&self) -> Option<Rect> {
        match self {
            Rule::HideRegion { x, y, w, h } => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub hide: bool,
    pub why: String,
    /// Byte ranges of the line's text that are private. Empty = the whole line.
    pub spans: Vec<std::ops::Range<usize>>,
}

impl Verdict {
    pub fn hide(why: impl Into<String>) -> Self {
        Verdict { hide: true, why: why.into(), spans: Vec::new() }
    }
    pub fn show(why: impl Into<String>) -> Self {
        Verdict { hide: false, why: why.into(), spans: Vec::new() }
    }
}

/// "Hide this / Show this" decisions that last until the text is off screen for 10 s.
#[derive(Default, Debug)]
pub struct OneOffs {
    entries: HashMap<String, (bool, Instant)>,
}

impl OneOffs {
    pub fn set(&mut self, text: &str, hide: bool, now: Instant) {
        self.entries.insert(normalize(text), (hide, now));
    }
    /// Look up a decision and mark the text as seen.
    pub fn get(&mut self, text: &str, now: Instant) -> Option<bool> {
        let key = normalize(text);
        let hit = self.entries.keys().find(|k| ratio(k, &key) >= MATCH_THRESHOLD).cloned()?;
        let e = self.entries.get_mut(&hit)?;
        e.1 = now;
        Some(e.0)
    }
    pub fn expire(&mut self, now: Instant) {
        self.entries.retain(|_, (_, seen)| now.duration_since(*seen) < ONEOFF_TTL);
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Decide whether one line is hidden from viewers. Precedence:
/// hide_region > one-off > hide_line/phrase > show_line > show_app > built-in PII (only the kinds switched on).
pub fn decide(line: &Line, app: Option<&str>, rules: &[Rule], kinds: &pii::Kinds, oneoffs: &mut OneOffs, now: Instant) -> Verdict {
    for r in rules {
        if let Some(reg) = r.region() {
            if line.rect.intersect(&reg) >= 0.3 * line.rect.area() {
                return Verdict::hide("area rule");
            }
        }
    }
    if let Some(h) = oneoffs.get(&line.text, now) {
        return if h { Verdict::hide("hidden by you") } else { Verdict::show("shown by you") };
    }
    for r in rules {
        match r {
            Rule::HideLine { text } if ratio(text, &line.text) >= MATCH_THRESHOLD => return Verdict::hide("line rule"),
            Rule::HidePhrase { text } if contains_fuzzy(&line.text, text, MATCH_THRESHOLD) => return Verdict::hide(format!("contains \"{text}\"")),
            _ => {}
        }
    }
    for r in rules {
        if let Rule::ShowLine { text } = r {
            if ratio(text, &line.text) >= MATCH_THRESHOLD {
                return Verdict::show("show rule");
            }
        }
    }
    if let Some(app) = app {
        if rules.iter().any(|r| matches!(r, Rule::ShowApp { bundle_id, .. } if bundle_id == app)) {
            return Verdict::show("app allowed");
        }
    }
    let found = pii::detect_with(&line.text, kinds);
    if found.is_empty() {
        Verdict::show("")
    } else {
        Verdict { spans: pii::spans_with(&line.text, kinds), ..Verdict::hide(found.join(", ")) }
    }
}

fn fragment_like(t: &str) -> bool {
    let t = t.trim();
    let n = t.chars().count();
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    // bare 1–3 digit numbers are line numbers and counters, not pieces of a secret
    let tiny_number = n <= 3 && digits == n;
    !tiny_number && (n <= 12 || digits * 2 >= n)
}

fn starts_digitish(t: &str) -> bool {
    t.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit() || "+(".contains(c))
}

fn ends_digitish(t: &str) -> bool {
    t.trim_end().trim_end_matches(['.', ',', ')', ';']).chars().last().is_some_and(|c| c.is_ascii_digit())
}

/// Hide pieces that belong to a hidden secret: short fragments on the same row within
/// 4 line heights, and a number wrapped onto the start of the next row.
pub fn spread(lines: &[Line], verdicts: &mut [Verdict]) {
    for _ in 0..3 {
        let mut changed = false;
        for i in 0..lines.len() {
            if !verdicts[i].hide {
                continue;
            }
            let from_pii = verdicts[i].why != "next to private info";
            let a = &lines[i];
            for j in 0..lines.len() {
                if verdicts[j].hide || verdicts[j].why.starts_with("shown") {
                    continue;
                }
                let b = &lines[j];
                let h = a.rect.h.min(b.rect.h).max(1.0);
                let same_row = (a.rect.center().1 - b.rect.center().1).abs() < 0.5 * h;
                let gap = (b.rect.x - a.rect.right()).max(a.rect.x - b.rect.right());
                let beside = same_row && gap < 4.0 * h && fragment_like(&b.text);
                let wrapped = from_pii && ends_digitish(&a.text) && starts_digitish(&b.text) && b.text.trim().chars().count() <= 12
                    && (b.rect.x - a.rect.x).abs() < 1.5 * h
                    && b.rect.y > a.rect.y && b.rect.y - a.rect.bottom() < 0.8 * h;
                if beside || wrapped {
                    verdicts[j] = Verdict::hide("next to private info");
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: &str) -> Line {
        Line { text: t.into(), rect: Rect::new(10.0, 10.0, 100.0, 20.0), score: 0.9 }
    }

    #[test]
    fn fuzzy_line_match() {
        assert!(ratio("rahul.sharma@acme.com", "rahu1.sharma@acme.corn") >= MATCH_THRESHOLD);
        assert!(ratio("Quarterly roadmap", "Payroll for March") < 0.5);
    }

    #[test]
    fn phrase_rule_matches_inside_line() {
        assert!(contains_fuzzy("Invoice #1234 for Project Falcon due", "project falcon", MATCH_THRESHOLD));
        assert!(contains_fuzzy("lnvoice for Pr0ject Falc0n", "project falcon", MATCH_THRESHOLD));
        assert!(!contains_fuzzy("Weekly sync notes", "project falcon", MATCH_THRESHOLD));
    }

    #[test]
    fn normalize_handles_unicode() {
        assert_eq!(normalize("  Héllo   WÖRLD 🎉 "), "héllo wörld 🎉");
        assert!(ratio("日本語テキスト", "日本語テキス") > 0.8);
        assert!(contains_fuzzy("emoji 🎉 party", "🎉 party", 0.85));
    }

    #[test]
    fn precedence_order() {
        let now = Instant::now();
        let mut oo = OneOffs::default();
        let email = line("mail me at a.b@example.com");
        // PII hides by default
        assert!(decide(&email, None, &[], &pii::Kinds::default(), &mut oo, now).hide);
        // show_line beats PII
        let show = vec![Rule::ShowLine { text: "mail me at a.b@example.com".into() }];
        assert!(!decide(&email, None, &show, &pii::Kinds::default(), &mut oo, now).hide);
        // show_app beats PII but not hide_phrase
        let app = vec![Rule::ShowApp { bundle_id: "com.x".into(), name: "X".into() }];
        assert!(!decide(&email, Some("com.x"), &app, &pii::Kinds::default(), &mut oo, now).hide);
        let both = vec![app[0].clone(), Rule::HidePhrase { text: "mail me".into() }];
        assert!(decide(&email, Some("com.x"), &both, &pii::Kinds::default(), &mut oo, now).hide);
        // hide_line beats show_line
        let conflict = vec![show[0].clone(), Rule::HideLine { text: "mail me at a.b@example.com".into() }];
        assert!(decide(&email, None, &conflict, &pii::Kinds::default(), &mut oo, now).hide);
        // region beats everything, including a one-off show
        oo.set(&email.text, false, now);
        let region = vec![Rule::HideRegion { x: 0.0, y: 0.0, w: 50.0, h: 50.0 }, show[0].clone()];
        assert!(decide(&email, None, &region, &pii::Kinds::default(), &mut oo, now).hide);
        // one-off show beats PII
        assert!(!decide(&email, None, &[], &pii::Kinds::default(), &mut oo, now).hide);
    }

    #[test]
    fn spread_hides_fragments_and_wrapped_numbers() {
        let l = |t: &str, x, y, w| Line { text: t.into(), rect: Rect::new(x, y, w, 20.0), score: 0.5 };
        let lines = vec![
            l("email j.carter@northwind-mail.com or call +1 212 555", 6.0, 115.0, 840.0),
            l("0199.", 18.0, 137.0, 45.0),                  // wrapped below
            l("Release notes for v2.14.3", 23.0, 213.0, 500.0), // unrelated, far below
            l("44567\"}", 860.0, 116.0, 60.0),            // fragment beside
            l("Room 4B, Floor 12 and the rest of a sentence", 1000.0, 115.0, 400.0), // beside but long prose, far
            l("7", 860.0, 160.0, 10.0), // a line number beside nothing hidden
        ];
        let mut v: Vec<Verdict> = lines.iter().map(|x| Verdict { hide: !pii::detect(&x.text).is_empty(), why: "pii".into(), spans: Vec::new() }).collect();
        assert_eq!(v.iter().map(|x| x.hide).collect::<Vec<_>>(), [true, false, false, false, false, false]);
        spread(&lines, &mut v);
        assert_eq!(v.iter().map(|x| x.hide).collect::<Vec<_>>(), [true, true, false, true, false, false]);
    }

    #[test]
    fn oneoffs_expire_after_ttl() {
        let t0 = Instant::now();
        let mut oo = OneOffs::default();
        oo.set("secret plan", true, t0);
        assert_eq!(oo.get("secret p1an", t0 + Duration::from_secs(5)), Some(true));
        oo.expire(t0 + Duration::from_secs(14));
        assert_eq!(oo.len(), 1, "seen at t+5, so still alive at t+14");
        oo.expire(t0 + Duration::from_secs(16));
        assert!(oo.is_empty());
    }

    #[test]
    fn rule_json_shape() {
        let r = Rule::HidePhrase { text: "falcon".into() };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"kind":"hide_phrase","text":"falcon"}"#);
    }

    #[test]
    fn rules_beat_kind_switches() {
        let now = Instant::now();
        let mut oo = OneOffs::default();
        let email = line("mail me at a.b@example.com");
        let mut no_email = pii::Kinds::default();
        no_email.email = false;
        // kind off: not hidden
        assert!(!decide(&email, None, &[], &no_email, &mut oo, now).hide);
        // "Always hide" hides even though the kind is off
        let hide = vec![Rule::HideLine { text: email.text.clone() }];
        assert!(decide(&email, None, &hide, &no_email, &mut oo, now).hide);
        let phrase = vec![Rule::HidePhrase { text: "mail me".into() }];
        assert!(decide(&email, None, &phrase, &no_email, &mut oo, now).hide);
        // "Always show" shows even though the kind is on
        let show = vec![Rule::ShowLine { text: email.text.clone() }];
        assert!(!decide(&email, None, &show, &pii::Kinds::default(), &mut oo, now).hide);
        // a kind that is still on keeps hiding other lines
        let card = line("Card 4111 1111 1111 1111");
        assert!(decide(&card, None, &[], &no_email, &mut oo, now).hide);
    }
}
