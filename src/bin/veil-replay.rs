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
    let quiet = args.iter().any(|a| a == "--quiet");
    let mut jsonl = args.iter().position(|a| a == "--jsonl").and_then(|i| args.get(i + 1))
        .map(|p| std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap()));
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
            v.upscale = arg("--upscale").and_then(|x| x.parse().ok()).unwrap_or(1);
            v.overlap = arg("--overlap").and_then(|x| x.parse().ok()).unwrap_or(veil::tiles::OVERLAP);
            v.join = args.iter().any(|a| a == "--join");
            v.merge = args.iter().any(|a| a == "--merge");
            v.revision = arg("--revision").and_then(|x| x.parse().ok()).unwrap_or(0);
            v.languages = arg("--lang").map(|l| l.split(',').map(String::from).collect()).unwrap_or_default();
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
        let entry = if items.is_array() { serde_json::json!({ "items": items }) } else { items.clone() };
        let meta = entry.get("meta").cloned().unwrap_or(serde_json::Value::Null);
        let mut frame = Frame::from_png(&dir.join(file)).unwrap();
        // screens rendered at 2x are shown to the app at point size, like the real capture
        if let (Some(mw), Some(mh)) = (meta["w"].as_u64(), meta["h"].as_u64()) {
            let (mw, mh) = (mw as u32, mh as u32);
            if frame.w > mw && frame.w % mw == 0 && frame.h == mh * (frame.w / mw) {
                frame = veil::frame::Frame::downsample(&frame, frame.w / mw);
            }
        }
        let items = &entry["items"];
        let decoys: Vec<(Vec<Rect>, String, String)> = entry["decoys"].as_array().map(|a| a.iter().map(|d| (
            d["rects"].as_array().unwrap().iter().map(|r| { let f = |k: &str| r[k].as_f64().unwrap() as f32; Rect::new(f("x"), f("y"), f("w"), f("h")) }).collect(),
            d["sub"].as_str().unwrap_or("?").to_string(), d["text"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        let t = Instant::now();
        let lines = m.ocr(&frame, &tiles::passes(frame.w, frame.h, thorough)).unwrap();
        if only.is_some() {
            for l in &lines {
                println!("    LINE {:?} {:?}", l.rect, l.text);
            }
        }
        let mut oo = rules::OneOffs::default();
        let (_, checked) = pipeline::redact(&frame, &lines, &[], &[], &veil::pii::Kinds::default(), &mut oo, t);
        // a line hidden for a real value and also for a name: its extra boxes are name guesses, not false blurs
        let plant_rects: Vec<Rect> = entry["items"].as_array().unwrap().iter().flat_map(|i| i["rects"].as_array().unwrap().iter().map(|r| {
            let f = |k: &str| r[k].as_f64().unwrap() as f32;
            Rect::new(f("x"), f("y"), f("w"), f("h"))
        })).collect();
        // values only partly in view (cut off by the frame): neither scored nor counted as false blurs
        let ignore: Vec<Rect> = entry["ignore"].as_array().map(|a| a.iter().map(|r| {
            let f = |k: &str| r[k].as_f64().unwrap() as f32;
            Rect::new(f("x"), f("y"), f("w"), f("h"))
        }).collect()).unwrap_or_default();
        let hidden: Vec<(Rect, String, String)> = checked.iter().filter(|c| c.verdict.hide)
            .flat_map(|c| {
                let why = if c.verdict.why.contains("name") && plant_rects.iter().any(|p| c.line.rect.intersect(p) > 0.0) { "name".to_string() } else { c.verdict.why.clone() };
                c.boxes.iter().map(move |b| (*b, c.line.text.clone(), why.clone()))
            }).collect();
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
        let mut item_recs = Vec::new();
        for (pi, (rs, text)) in plants.iter().enumerate() {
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
            let ok = tot > 0 && cov as f32 / tot as f32 >= 0.8;
            let it = &items.as_array().unwrap()[pi];
            let near_txt: Vec<&str> = if ok { Vec::new() } else { lines.iter().filter(|l| rs.iter().any(|r| l.rect.intersect(r) > 0.0)).map(|l| l.text.as_str()).collect() };
            item_recs.push(serde_json::json!({ "text": text, "kind": it["kind"], "sub": it["sub"], "labeled": it["labeled"], "caught": ok, "cov": if tot > 0 { cov * 100 / tot } else { 0 }, "ocr": near_txt }));
            if ok {
                caught += 1;
            } else {
                let near: Vec<&str> = lines.iter().filter(|l| rs.iter().any(|r| l.rect.intersect(r) > 0.0)).map(|l| l.text.as_str()).collect();
                misses.push(format!("    MISS {text:?} ({}% covered) ocr={near:?}", if tot > 0 { cov * 100 / tot } else { 0 }));
            }
        }
        // lines hidden only because they hold a name are counted apart: the screens show real names that are not planted
        let is_name = |why: &str| why == "name";
        let names: Vec<String> = hidden.iter().filter(|(r, _, why)| is_name(why) && plants.iter().flat_map(|(ps, _)| ps).chain(ignore.iter()).all(|p| r.intersect(p) < 0.3 * r.area().min(p.area())))
            .map(|(_, t, _)| format!("    NAME {t:?}")).collect();
        names_hidden += names.len();
        let false_hits: Vec<&(Rect, String, String)> = hidden.iter().filter(|(_, _, why)| !is_name(why)).filter(|(r, _, _)| plants.iter().flat_map(|(ps, _)| ps).chain(ignore.iter()).all(|p| r.intersect(p) < 0.3 * r.area().min(p.area()))).collect();
        let fb: Vec<String> = false_hits.iter().map(|(_, t, why)| format!("    FALSE {t:?} [{why}]")).collect();
        false_blurs += fb.len();
        if let Some(j) = jsonl.as_mut() {
            use std::io::Write;
            let fr: Vec<serde_json::Value> = false_hits.iter().map(|(r, t, why)| {
                let dec = decoys.iter().find(|(ds, _, _)| ds.iter().any(|d| r.intersect(d) > 0.3 * d.area().min(r.area())));
                serde_json::json!({ "text": t, "why": why, "decoy": dec.map(|d| d.1.clone()), "decoy_text": dec.map(|d| d.2.clone()) })
            }).collect();
            let rec = serde_json::json!({ "file": file, "meta": meta, "ms": ms as u64, "lines": lines.len(), "items": item_recs, "false": fr, "names": names.len(), "decoys": decoys.len() });
            writeln!(j, "{rec}").unwrap();
        }
        if !quiet { println!("{file:28} {ms:5}ms lines={:3} hidden={:2} missed={} false={}", lines.len(), hidden.len(), misses.len(), fb.len()); }
        for s in misses.iter().chain(fb.iter()).chain(names.iter()).filter(|_| !quiet) {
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
    if let Some(j) = jsonl.as_mut() { use std::io::Write; j.flush().unwrap(); }
    let pass = caught == planted && fpr < 1.0;
    println!("blurred area {:.0}% of whole-line blur; {whole_fallback} of {hidden_lines} hidden lines fell back to the whole line",
        box_area * 100.0 / line_area.max(1.0));
    println!("{}", if pass { "PASS" } else { "FAIL" });
    std::process::exit(if pass { 0 } else { 1 });
}
