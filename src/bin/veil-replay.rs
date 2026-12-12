//! Replay harness: run the real detector over saved screenshots with planted PII.
//! Usage: veil-replay <dir with *.png + truth.json> [--out <dir for redacted pngs>] [--fast]
//!   [--reader mirage|vision-fast|vision-accurate] [--correction] [--tiles] [--min-height <0..1>]
//! The vision readers are experimental; mirage is the default.
//! Pass bar: every planted item ≥ 80% covered, < 1 false blur per screen on average.
use std::path::{Path, PathBuf};
use std::time::Instant;
use veil::{frame::Frame, mirage::Mirage, pipeline, pipeline::Ocr, rules, tiles, Rect};

const PAD: f32 = 6.0;

fn main() {
    veil::pii::set_name_finder(Box::new(veil::mac::names::NlNames));
    let args: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(args.get(1).expect("usage: veil-replay <dir> [--out <dir>]"));
    let only = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)).cloned();
    let thorough = !args.iter().any(|a| a == "--fast");
    let out = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    if let Some(o) = &out {
        std::fs::create_dir_all(o).unwrap();
    }
    let truth: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("truth.json")).unwrap()).unwrap();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let reader = arg("--reader").unwrap_or_else(|| "mirage".into());
    let t_load = Instant::now();
    let mut m: Box<dyn Ocr> = match reader.as_str() {
        "mirage" => {
            let weights = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/mirage.cact");
            struct M(Mirage);
            impl Ocr for M {
                fn ocr(&mut self, f: &Frame, g: &[(u32, u32)]) -> Result<Vec<veil::Line>, String> { self.0.ocr(f, g) }
            }
            Box::new(M(Mirage::load(&weights).expect("load mirage")))
        }
        #[cfg(target_os = "macos")]
        "vision-fast" | "vision-accurate" => {
            let mut v = veil::mac::vision_reader::VisionReader::new(reader == "vision-accurate");
            v.correction = args.iter().any(|a| a == "--correction");
            v.tiled = args.iter().any(|a| a == "--tiles");
            v.min_height = arg("--min-height").and_then(|x| x.parse().ok()).unwrap_or(0.0);
            Box::new(v)
        }
        other => panic!("unknown --reader {other} (mirage|vision-fast|vision-accurate)"),
    };
    let load_ms = t_load.elapsed().as_millis();
    let mut per_screen: Vec<u128> = Vec::new();
    let mut names_hidden = 0usize;
    let (mut planted, mut caught, mut false_blurs, mut screens, mut ms_total) = (0, 0, 0, 0, 0u128);
    let (mut line_area, mut box_area, mut hidden_lines, mut whole_fallback) = (0f32, 0f32, 0usize, 0usize);
    let mut files: Vec<_> = truth.as_object().unwrap().iter().collect();
    files.sort_by_key(|(k, _)| k.to_string());
    for (file, items) in files {
        if only.as_ref().is_some_and(|o| !file.contains(o.as_str())) {
            continue;
        }
        let mut frame = Frame::from_png(&dir.join(file)).unwrap();
        let t = Instant::now();
        let lines = m.ocr(&frame, &tiles::passes(frame.w, frame.h, thorough)).unwrap();
        if only.is_some() {
            for l in &lines {
                println!("    LINE {:?} {:?}", l.rect, l.text);
            }
        }
        let mut oo = rules::OneOffs::default();
        let (_, checked) = pipeline::redact(&frame, &lines, &[], &[], &veil::pii::Kinds::default(), &mut oo, t);
        let hidden: Vec<(Rect, String, String)> = checked.iter().filter(|c| c.verdict.hide)
            .flat_map(|c| c.boxes.iter().map(move |b| (*b, c.line.text.clone(), c.verdict.why.clone()))).collect();
        for c in checked.iter().filter(|c| c.verdict.hide) {
            line_area += c.line.rect.pad(PAD).area();
            box_area += c.boxes.iter().map(Rect::area).sum::<f32>();
            hidden_lines += 1;
            if !c.verdict.spans.is_empty() && c.boxes == vec![c.line.rect.pad(PAD)] {
                whole_fallback += 1;
                if only.is_some() {
                    println!("    WHOLE {:?}", c.line.text);
                }
            }
        }
        let ms = t.elapsed().as_millis();
        ms_total += ms;
        per_screen.push(ms);
        screens += 1;
        // coverage mask
        let (w, h) = (frame.w as usize, frame.h as usize);
        let mut mask = vec![false; w * h];
        for (r, _, _) in &hidden {
            for y in (r.y.max(0.0) as usize)..(r.bottom().min(h as f32) as usize) {
                for x in (r.x.max(0.0) as usize)..(r.right().min(w as f32) as usize) {
                    mask[y * w + x] = true;
                }
            }
        }
        // each planted item: its text and one rect per rendered row
        let plants: Vec<(Vec<Rect>, String)> = items.as_array().unwrap().iter().map(|i| {
            let rects = i["rects"].as_array().unwrap().iter().map(|r| {
                let f = |k: &str| r[k].as_f64().unwrap() as f32;
                Rect::new(f("x"), f("y"), f("w"), f("h"))
            }).collect();
            (rects, i["text"].as_str().unwrap().to_string())
        }).collect();
        let mut misses = Vec::new();
        for (rs, text) in &plants {
            planted += 1;
            let (mut tot, mut cov) = (0, 0);
            for r in rs {
                for y in (r.y.max(0.0) as usize)..(r.bottom().min(h as f32) as usize) {
                    for x in (r.x.max(0.0) as usize)..(r.right().min(w as f32) as usize) {
                        tot += 1;
                        cov += mask[y * w + x] as usize;
                    }
                }
            }
            if tot > 0 && cov as f32 / tot as f32 >= 0.8 {
                caught += 1;
            } else {
                let near: Vec<&str> = lines.iter().filter(|l| rs.iter().any(|r| l.rect.intersect(r) > 0.0)).map(|l| l.text.as_str()).collect();
                misses.push(format!("    MISS {text:?} ({}% covered) ocr={near:?}", if tot > 0 { cov * 100 / tot } else { 0 }));
            }
        }
        // lines hidden only because they hold a name are counted apart: the screens show real names that are not planted
        let is_name = |why: &str| why == "name";
        let names: Vec<String> = hidden.iter().filter(|(r, _, why)| is_name(why) && plants.iter().flat_map(|(ps, _)| ps).all(|p| r.intersect(p) < 0.3 * r.area().min(p.area())))
            .map(|(_, t, _)| format!("    NAME {t:?}")).collect();
        names_hidden += names.len();
        let fb: Vec<String> = hidden.iter().filter(|(_, _, why)| !is_name(why)).filter(|(r, _, _)| plants.iter().flat_map(|(ps, _)| ps).all(|p| r.intersect(p) < 0.3 * r.area().min(p.area())))
            .map(|(_, t, why)| format!("    FALSE {t:?} [{why}]")).collect();
        false_blurs += fb.len();
        println!("{file:28} {ms:5}ms lines={:3} hidden={:2} missed={} false={}", lines.len(), hidden.len(), misses.len(), fb.len());
        for s in misses.iter().chain(fb.iter()).chain(names.iter()) {
            println!("{s}");
        }
        if let Some(o) = &out {
            for (r, _, _) in &hidden {
                frame.mosaic(*r, veil::frame::BLOCK, 0.15);
            }
            frame.save_png(&o.join(file)).unwrap();
        }
    }
    let recall = caught as f32 / planted.max(1) as f32;
    let fpr = false_blurs as f32 / screens.max(1) as f32;
    println!("\nrecall {caught}/{planted} = {:.1}%  false blurs {false_blurs} ({fpr:.2}/screen)  names hidden {names_hidden} (not counted as false)  avg {}ms/screen", recall * 100.0, ms_total / screens.max(1) as u128);
    let mut sorted = per_screen.clone();
    sorted.sort();
    let pct = |p: f32| sorted.get(((sorted.len() as f32 * p).ceil() as usize).saturating_sub(1).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0);
    println!("reader {reader}: load {load_ms}ms, first screen {}ms (cold start {}ms), median {}ms, p95 {}ms",
        per_screen.first().copied().unwrap_or(0), load_ms + per_screen.first().copied().unwrap_or(0), pct(0.5), pct(0.95));
    let pass = caught == planted && fpr < 1.0;
    println!("blurred area {:.0}% of whole-line blur; {whole_fallback} of {hidden_lines} hidden lines fell back to the whole line",
        box_area * 100.0 / line_area.max(1.0));
    println!("{}", if pass { "PASS" } else { "FAIL" });
    std::process::exit(if pass { 0 } else { 1 });
}
