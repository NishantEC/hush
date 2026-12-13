//! Score an OCR reader's output (JSONL from scripts/ocr-bench) through the real pii rules.
//! Usage: ocr-score <dir with *.png + truth.json> <reader.jsonl> [--locate vision|whole|text] [--detail <out.jsonl>] [--quiet]
//!        ocr-score dump <dir> <out.jsonl> --reader mirage|vision-accurate [--files <list>]   (baseline readers, same JSONL)
//!
//! Input rows, one per screen: {"file": "...", "ms": 123.4, "lines": [{"text": "...", "x": 1, "y": 2, "w": 3, "h": 4}]}
//! Coordinates are in the point-size frame (2x PNGs are downsampled to meta.w x meta.h before the reader sees them,
//! like veil-replay does). A line without x/y/w/h has no box. A row {"_meta": {...}} is passed through to SUMMARY.
//!
//! Locate modes (what stands in for `locate::hide_boxes`):
//!   vision  exactly veil-replay: `pipeline::redact`, so Apple Vision re-reads flagged lines to box the value only
//!           (needs boxes; macOS only; the box placement is therefore Apple-assisted for every reader)
//!   whole   same rules (`decide` + `spread`), but a hidden line is blurred whole, no Vision. The cross-platform view.
//!   text    for readers with no boxes: a planted value counts as caught when a hidden line holds its text
//!           (approximate match, <= 20% edits); a hidden line holding no planted text is a false blur.
//!           No `spread`, no geometry.
//! Default: vision if every line has a box, else text.
//! Metric definitions are copied from veil-replay: an item is caught when >= 80% of its pixels are under a hidden box;
//! a false blur is a hidden, non-name box that overlaps no planted or ignored rect by 30%; "names hidden" are lines
//! hidden for a name only, away from planted values. Names are on (default Kinds, Apple NLTagger names).
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;
use veil::{frame::Frame, pii::Kinds, pipeline, rules, Line, Rect};

const PAD: f32 = 6.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Vision,
    Whole,
    Text,
}

fn norm(s: &str) -> Vec<char> {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Smallest edit distance between `pat` and any substring of `text` (Sellers).
fn approx_in(pat: &[char], text: &[char]) -> usize {
    if pat.is_empty() {
        return 0;
    }
    let mut prev: Vec<usize> = (0..=pat.len()).collect();
    let mut best = prev[pat.len()];
    for &t in text {
        let mut cur = vec![0usize; pat.len() + 1];
        for i in 1..=pat.len() {
            let sub = prev[i - 1] + (pat[i - 1] != t) as usize;
            cur[i] = sub.min(prev[i] + 1).min(cur[i - 1] + 1);
        }
        best = best.min(cur[pat.len()]);
        prev = cur;
    }
    best
}

fn contains_approx(line: &[char], plant: &[char], frac: f32) -> bool {
    !plant.is_empty() && (approx_in(plant, line) as f32) <= frac * plant.len() as f32
}

fn rect_of(v: &serde_json::Value) -> Rect {
    let f = |k: &str| v[k].as_f64().unwrap() as f32;
    Rect::new(f("x"), f("y"), f("w"), f("h"))
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() as f64 * p).ceil() as usize).saturating_sub(1).min(sorted.len() - 1)]
}

/// `ocr-score dump <dir> <out.jsonl> --reader mirage|vision-accurate` writes the app's own readers in the same JSONL,
/// so every reader goes through one scorer. Settings match the README modes: one tile grid, Vision tiled, correction off.
fn dump(args: &[String]) {
    use veil::{mirage::Mirage, pipeline::Ocr, tiles};
    let dir = PathBuf::from(&args[2]);
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let reader = arg("--reader").unwrap_or_else(|| "vision-accurate".into());
    let mut m: Box<dyn Ocr> = if reader == "mirage" {
        struct M(Mirage);
        impl Ocr for M {
            fn ocr(&mut self, f: &Frame, g: &[(u32, u32)]) -> Result<Vec<Line>, String> { self.0.ocr(f, g) }
        }
        Box::new(M(Mirage::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/mirage.cact")).expect("load mirage")))
    } else {
        let mut v = veil::mac::vision_reader::VisionReader::new(true);
        v.tiled = true;
        Box::new(v)
    };
    let truth: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("truth.json")).unwrap()).unwrap();
    let only: Option<Vec<String>> = arg("--files").map(|p| std::fs::read_to_string(p).unwrap().lines().map(String::from).collect());
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[3]).unwrap());
    let mut files: Vec<_> = truth.as_object().unwrap().keys().cloned().collect();
    files.sort();
    let t0 = Instant::now();
    let mut first = true;
    for file in files {
        if only.as_ref().is_some_and(|o| !o.contains(&file)) { continue; }
        let entry = &truth[&file];
        let mut frame = Frame::from_png(&dir.join(&file)).unwrap();
        let meta = entry.get("meta").cloned().unwrap_or(serde_json::Value::Null);
        if let (Some(mw), Some(mh)) = (meta["w"].as_u64(), meta["h"].as_u64()) {
            let (mw, mh) = (mw as u32, mh as u32);
            if frame.w > mw && frame.w % mw == 0 && frame.h == mh * (frame.w / mw) { frame = Frame::downsample(&frame, frame.w / mw); }
        }
        let t = Instant::now();
        let lines = m.ocr(&frame, &tiles::passes(frame.w, frame.h, false)).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if first { eprintln!("first screen {ms:.0} ms (setup+warm-up {:.0} ms)", t0.elapsed().as_secs_f64() * 1000.0); first = false; }
        let ls: Vec<_> = lines.iter().map(|l| serde_json::json!({ "text": l.text, "x": l.rect.x, "y": l.rect.y, "w": l.rect.w, "h": l.rect.h })).collect();
        use std::io::Write;
        writeln!(out, "{}", serde_json::json!({ "file": file, "ms": ms, "lines": ls })).unwrap();
    }
}

fn main() {
    veil::pii::set_name_finder(Box::new(veil::mac::names::NlNames));
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("dump") {
        return dump(&args);
    }
    let dir = PathBuf::from(args.get(1).expect("usage: ocr-score <dir> <reader.jsonl> [--locate vision|whole|text]"));
    let rows_path = args.get(2).expect("usage: ocr-score <dir> <reader.jsonl>");
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let quiet = args.iter().any(|a| a == "--quiet");
    let mut detail = arg("--detail").map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    let truth: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("truth.json")).unwrap()).unwrap();
    let kinds = Kinds::default();

    let mut rows: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut meta = serde_json::Value::Null;
    for l in std::fs::read_to_string(rows_path).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(l).unwrap();
        if v.get("_meta").is_some() {
            meta = v["_meta"].clone();
        } else if let Some(f) = v["file"].as_str() {
            rows.insert(f.to_string(), v);
        }
    }
    let all_boxed = rows.values().all(|r| r["lines"].as_array().unwrap().iter().all(|l| l.get("x").is_some_and(|x| !x.is_null())));
    let mode = match arg("--locate").as_deref() {
        Some("vision") => Mode::Vision,
        Some("whole") => Mode::Whole,
        Some("text") => Mode::Text,
        _ => if all_boxed { Mode::Vision } else { Mode::Text },
    };
    if mode != Mode::Text && !all_boxed {
        panic!("--locate vision|whole needs boxes on every line; use --locate text");
    }

    let (mut planted, mut caught, mut false_blurs, mut names_hidden, mut screens) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut per_kind: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut ms_all: Vec<f64> = Vec::new();
    let mut missing_rows = 0usize;
    let mut files: Vec<_> = truth.as_object().unwrap().iter().collect();
    files.sort_by_key(|(k, _)| k.to_string());
    for (file, items) in files {
        let Some(row) = rows.get(file) else { missing_rows += 1; continue };
        let entry = if items.is_array() { serde_json::json!({ "items": items }) } else { items.clone() };
        let items = entry["items"].as_array().unwrap();
        let ignore: Vec<Rect> = entry["ignore"].as_array().map(|a| a.iter().map(rect_of).collect()).unwrap_or_default();
        let lines: Vec<Line> = row["lines"].as_array().unwrap().iter().map(|l| Line {
            text: l["text"].as_str().unwrap_or("").to_string(),
            rect: if mode == Mode::Text { Rect::default() } else { rect_of(l) },
            score: 1.0,
        }).collect();
        ms_all.push(row["ms"].as_f64().unwrap_or(0.0));
        screens += 1;
        let plants: Vec<(Vec<Rect>, String, &serde_json::Value)> = items.iter()
            .map(|i| (i["rects"].as_array().unwrap().iter().map(rect_of).collect(), i["text"].as_str().unwrap().to_string(), i)).collect();
        let plant_rects: Vec<Rect> = plants.iter().flat_map(|(r, _, _)| r.iter().copied()).collect();
        let mut caught_flags = vec![false; plants.len()];
        let mut false_list: Vec<String> = Vec::new();
        let mut names_list: Vec<String> = Vec::new();

        if mode == Mode::Text {
            let mut oo = rules::OneOffs::default();
            let verdicts: Vec<_> = lines.iter().map(|l| rules::decide(l, None, &[], &kinds, &mut oo, Instant::now())).collect();
            let pn: Vec<Vec<char>> = plants.iter().map(|(_, t, _)| norm(t)).collect();
            for (l, v) in lines.iter().zip(&verdicts) {
                if !v.hide {
                    continue;
                }
                let ln = norm(&l.text);
                let holds: Vec<usize> = (0..plants.len()).filter(|&i| contains_approx(&ln, &pn[i], 0.2)).collect();
                for &i in &holds {
                    caught_flags[i] = true;
                }
                let name_only = v.why == "name" || (v.why.contains("name") && !holds.is_empty());
                if name_only {
                    if holds.is_empty() {
                        names_list.push(l.text.clone());
                    }
                } else if holds.is_empty() {
                    // loose match: a fragment of a planted value is not a false blur
                    let frag = (0..plants.len()).any(|i| ln.len() >= 4 && contains_approx(&pn[i], &ln, 0.3));
                    if !frag {
                        false_list.push(format!("{:?} [{}]", l.text, v.why));
                    }
                }
            }
        } else {
            let mut oo = rules::OneOffs::default();
            let mut frame = Frame::from_png(&dir.join(file)).unwrap();
            let meta_s = entry.get("meta").cloned().unwrap_or(serde_json::Value::Null);
            if let (Some(mw), Some(mh)) = (meta_s["w"].as_u64(), meta_s["h"].as_u64()) {
                let (mw, mh) = (mw as u32, mh as u32);
                if frame.w > mw && frame.w % mw == 0 && frame.h == mh * (frame.w / mw) {
                    frame = Frame::downsample(&frame, frame.w / mw);
                }
            }
            let checked: Vec<(Line, bool, String, Vec<Rect>)> = if mode == Mode::Vision {
                let (_, c) = pipeline::redact(&frame, &lines, &[], &[], &kinds, &mut oo, Instant::now());
                c.into_iter().map(|c| (c.line, c.verdict.hide, c.verdict.why, c.boxes)).collect()
            } else {
                let mut vs: Vec<_> = lines.iter().map(|l| rules::decide(l, None, &[], &kinds, &mut oo, Instant::now())).collect();
                rules::spread(&lines, &mut vs);
                lines.iter().cloned().zip(vs).map(|(l, v)| { let b = if v.hide { vec![l.rect.pad(PAD)] } else { vec![] }; (l, v.hide, v.why, b) }).collect()
            };
            let hidden: Vec<(Rect, String, String)> = checked.iter().filter(|c| c.1)
                .flat_map(|c| {
                    let why = if c.2.contains("name") && plant_rects.iter().any(|p| c.0.rect.intersect(p) > 0.0) { "name".to_string() } else { c.2.clone() };
                    c.3.iter().map(move |b| (*b, c.0.text.clone(), why.clone()))
                }).collect();
            let (w, h) = (frame.w as usize, frame.h as usize);
            let mut mask = vec![false; w * h];
            for (r, _, _) in &hidden {
                for y in (r.y.max(0.0) as usize)..(r.bottom().min(h as f32) as usize) {
                    for x in (r.x.max(0.0) as usize)..(r.right().min(w as f32) as usize) {
                        mask[y * w + x] = true;
                    }
                }
            }
            for (pi, (rs, _, _)) in plants.iter().enumerate() {
                let (mut tot, mut cov) = (0, 0);
                for r in rs {
                    for y in (r.y.max(0.0) as usize)..(r.bottom().min(h as f32) as usize) {
                        for x in (r.x.max(0.0) as usize)..(r.right().min(w as f32) as usize) {
                            tot += 1;
                            cov += mask[y * w + x] as usize;
                        }
                    }
                }
                caught_flags[pi] = tot > 0 && cov as f32 / tot as f32 >= 0.8;
            }
            let clear = |r: &Rect| plant_rects.iter().chain(ignore.iter()).all(|p| r.intersect(p) < 0.3 * r.area().min(p.area()));
            for (r, t, why) in &hidden {
                if why == "name" {
                    if clear(r) {
                        names_list.push(t.clone());
                    }
                } else if clear(r) {
                    false_list.push(format!("{t:?} [{why}]"));
                }
            }
        }

        for (pi, (_, text, it)) in plants.iter().enumerate() {
            planted += 1;
            let k = it["kind"].as_str().unwrap_or("?").to_string();
            let e = per_kind.entry(k).or_insert((0, 0));
            e.0 += 1;
            if caught_flags[pi] {
                caught += 1;
                e.1 += 1;
            } else if !quiet {
                let near: Vec<&str> = if mode == Mode::Text {
                    let pn = norm(text);
                    lines.iter().filter(|l| contains_approx(&norm(&l.text), &pn, 0.5)).map(|l| l.text.as_str()).collect()
                } else {
                    plants[pi].0.iter().flat_map(|r| lines.iter().filter(move |l| l.rect.intersect(r) > 0.0)).map(|l| l.text.as_str()).collect()
                };
                println!("  MISS {file} {text:?} ocr={near:?}");
            }
            if let Some(d) = detail.as_mut() {
                use std::io::Write;
                writeln!(d, "{}", serde_json::json!({ "file": file, "text": text, "kind": it["kind"], "sub": it["sub"], "caught": caught_flags[pi] })).unwrap();
            }
        }
        false_blurs += false_list.len();
        names_hidden += names_list.len();
        if !quiet {
            for f in &false_list {
                println!("  FALSE {file} {f}");
            }
        }
    }
    ms_all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let fpr = false_blurs as f32 / screens.max(1) as f32;
    let mode_s = match mode { Mode::Vision => "vision-locate", Mode::Whole => "whole-line", Mode::Text => "text-only" };
    println!("recall {caught}/{planted} = {:.1}%  false blurs {false_blurs} ({fpr:.2}/screen)  names hidden {names_hidden}  screens {screens} ({missing_rows} truth files without a row)  mode {mode_s}",
        caught as f32 * 100.0 / planted.max(1) as f32);
    let pk: BTreeMap<&String, String> = per_kind.iter().map(|(k, (n, c))| (k, format!("{c}/{n}"))).collect();
    println!("per kind {pk:?}");
    println!("model ms/screen: median {:.0}, p95 {:.0}", pct(&ms_all, 0.5), pct(&ms_all, 0.95));
    println!("SUMMARY {}", serde_json::json!({
        "reader": rows_path, "mode": mode_s, "screens": screens, "planted": planted, "caught": caught,
        "recall": caught as f32 / planted.max(1) as f32, "false_blurs": false_blurs, "false_per_screen": fpr, "names_hidden": names_hidden,
        "per_kind": per_kind.iter().map(|(k, (n, c))| (k.clone(), serde_json::json!([c, n]))).collect::<serde_json::Map<_, _>>(),
        "median_ms": pct(&ms_all, 0.5), "p95_ms": pct(&ms_all, 0.95), "meta": meta,
    }));
}
