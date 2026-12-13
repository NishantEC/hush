//! Tile grid for OCR (Mirage sees 512 px, so small text needs tiles) and merging results.
use crate::{Line, Rect};

pub const OVERLAP: f32 = 0.08;

/// Target tile edge in pixels. Mirage sees 512 px; tiles near that size read small text far
/// better than large tiles that get downscaled.
pub const TILE_TARGET: u32 = 600;

/// Grid whose tiles are at most ~TILE_TARGET px on each side.
pub fn grid(w: u32, h: u32) -> (u32, u32) {
    (w.div_ceil(TILE_TARGET).max(1), h.div_ceil(TILE_TARGET).max(1))
}

/// Tile grids to run. Thorough mode adds a second, finer grid: Mirage misses different
/// lines with different tilings, and the union catches what either one drops.
pub fn passes(w: u32, h: u32, thorough: bool) -> Vec<(u32, u32)> {
    let g = grid(w, h);
    if thorough { vec![g, (g.0 + 1, g.1)] } else { vec![g] }
}

/// Tile rectangles (whole pixels) covering a w×h frame with `overlap` on each side.
pub fn tile_rects(w: u32, h: u32, grid: (u32, u32), overlap: f32) -> Vec<Rect> {
    let (cols, rows) = grid;
    let (tw, th) = (w as f32 / cols as f32, h as f32 / rows as f32);
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let x0 = (c as f32 * tw - overlap * tw).max(0.0).floor();
            let y0 = (r as f32 * th - overlap * th).max(0.0).floor();
            let x1 = ((c + 1) as f32 * tw + overlap * tw).min(w as f32).ceil();
            let y1 = ((r + 1) as f32 * th + overlap * th).min(h as f32).ceil();
            out.push(Rect::new(x0, y0, x1 - x0, y1 - y0));
        }
    }
    out
}

/// Map a Mirage box (0..1000 relative to the tile) to frame pixels.
pub fn map_box(b: [f32; 4], tile: Rect) -> Rect {
    let x0 = tile.x + b[0] * tile.w / 1000.0;
    let y0 = tile.y + b[1] * tile.h / 1000.0;
    let x1 = tile.x + b[2] * tile.w / 1000.0;
    let y1 = tile.y + b[3] * tile.h / 1000.0;
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Drop duplicate reads of the same line from overlapping tiles (IoU ≥ 0.5), keeping the best score.
pub fn dedupe(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Line> = Vec::new();
    for l in lines {
        if keep.iter().all(|k| k.rect.iou(&l.rect) < 0.5) {
            keep.push(l);
        }
    }
    keep
}

fn same_row(a: &Rect, b: &Rect) -> bool {
    let ((_, ay), (_, by)) = (a.center(), b.center());
    let (h1, h2) = (a.h.max(1.0), b.h.max(1.0));
    (ay - by).abs() < 0.5 * h1.min(h2) && h1.max(h2) / h1.min(h2) < 1.6
}

/// Longest k >= 3 where the last k chars of `a` equal the first k chars of `b` (ignoring case).
fn text_overlap(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    (3..=a.len().min(b.len())).rev().find(|&k| a[a.len() - k..] == b[..k]).unwrap_or(0)
}

/// Merge reads of the same row that overlap sideways, which is what neighbouring tiles produce on a
/// line cut at a tile edge: a contained read is dropped, a partial one is glued on without repeating the
/// text both tiles saw. Plain `dedupe` + `stitch` leave "Invoice Invoice #5679 7933" style duplicates.
pub fn merge_overlaps(lines: Vec<Line>) -> Vec<Line> {
    let mut ls = lines;
    // widest first: contained duplicates fold into the full read
    ls.sort_by(|a, b| b.rect.w.partial_cmp(&a.rect.w).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Line> = Vec::new();
    for l in ls {
        let hit = out.iter().position(|o| {
            let ix = o.rect.right().min(l.rect.right()) - o.rect.x.max(l.rect.x);
            same_row(&o.rect, &l.rect) && ix > 0.25 * o.rect.w.min(l.rect.w)
        });
        let Some(i) = hit else { out.push(l); continue };
        let o = &mut out[i];
        let contained = l.rect.x >= o.rect.x - 0.15 * l.rect.h && l.rect.right() <= o.rect.right() + 0.15 * l.rect.h;
        if contained {
            o.score = o.score.max(l.score);
            continue;
        }
        let (a, b) = if o.rect.x <= l.rect.x { (o.clone(), l) } else { (l, o.clone()) };
        let k = text_overlap(&a.text, &b.text);
        let skip = if k > 0 {
            k
        } else {
            // no shared text found: drop the share of `b` that sits over `a` by geometry
            let ix = (a.rect.right() - b.rect.x).max(0.0);
            ((ix / b.rect.w.max(1.0)) * b.text.chars().count() as f32).floor() as usize
        };
        let tail: String = b.text.chars().skip(skip).collect();
        let (x0, y0) = (a.rect.x.min(b.rect.x), a.rect.y.min(b.rect.y));
        let (x1, y1) = (a.rect.right().max(b.rect.right()), a.rect.bottom().max(b.rect.bottom()));
        *o = Line { text: format!("{}{}", a.text, tail), rect: Rect::new(x0, y0, x1 - x0, y1 - y0), score: a.score.max(b.score) };
    }
    out
}

/// A value that wraps onto a second row ("…@umbrella-" / "health.org") is read as two lines, and neither half
/// looks private on its own. Where a private value in the joined text of two stacked lines runs across the
/// seam, replace the pair by one line spanning both rows. Names are left out of this check (guesses stay per line).
pub fn join_wrapped(lines: Vec<Line>) -> Vec<Line> {
    use crate::pii::{spans_with, Kinds};
    let kinds = Kinds { name: false, ..Kinds::default() };
    let mut ls = lines;
    ls.sort_by(|a, b| a.rect.y.partial_cmp(&b.rect.y).unwrap_or(std::cmp::Ordering::Equal));
    let mut used = vec![false; ls.len()];
    let mut out: Vec<Line> = Vec::new();
    for i in 0..ls.len() {
        if used[i] {
            continue;
        }
        let a = &ls[i];
        let ends_open = a.text.trim_end().chars().last().is_some_and(|c| !".!?,;:".contains(c)) && !a.text.ends_with(' ');
        let mut merged = None;
        if ends_open {
            for j in i + 1..ls.len() {
                let b = &ls[j];
                let h = a.rect.h.min(b.rect.h).max(1.0);
                let dy = b.rect.y - a.rect.y;
                if dy > 2.2 * h {
                    break;
                }
                // the next row down, narrower than the first, sitting under it
                let inside = b.rect.x >= a.rect.x - 0.7 * h && b.rect.right() <= a.rect.right() + 0.7 * h;
                if used[j] || dy < 0.6 * h || !inside || b.rect.w > 0.8 * a.rect.w || (a.rect.h / b.rect.h).max(b.rect.h / a.rect.h) > 1.4 {
                    continue;
                }
                let alen = a.text.trim_end().len();
                for sep in [" ", ""] {
                    let joined = format!("{}{}{}", a.text.trim_end(), sep, b.text.trim());
                    if spans_with(&joined, &kinds).iter().any(|r| r.start < alen && r.end > alen + sep.len()) {
                        let (x0, y0) = (a.rect.x.min(b.rect.x), a.rect.y.min(b.rect.y));
                        let (x1, y1) = (a.rect.right().max(b.rect.right()), a.rect.bottom().max(b.rect.bottom()));
                        merged = Some((j, Line { text: joined, rect: Rect::new(x0, y0, x1 - x0, y1 - y0), score: a.score.min(b.score) }));
                        break;
                    }
                }
                if merged.is_some() {
                    break;
                }
            }
        }
        match merged {
            Some((j, l)) => {
                used[j] = true;
                out.push(l);
            }
            None => out.push(a.clone()),
        }
    }
    out
}

/// Join pieces of one visual line (cut at tile edges, or split by OCR) into a single line:
/// same row (centres within half a line height, similar heights) and a horizontal gap under 2 line heights.
pub fn stitch(lines: Vec<Line>) -> Vec<Line> {
    let mut ls = lines;
    ls.sort_by(|a, b| a.rect.x.partial_cmp(&b.rect.x).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Line> = Vec::new();
    for l in ls {
        let (_, cy) = l.rect.center();
        let hit = out.iter_mut().find(|o| {
            let (_, oy) = o.rect.center();
            let (h1, h2) = (o.rect.h.max(1.0), l.rect.h.max(1.0));
            let same_row = (cy - oy).abs() < 0.5 * h1.min(h2) && h1.max(h2) / h1.min(h2) < 1.6;
            same_row && l.rect.x - o.rect.right() < 2.0 * h1.min(h2)
        });
        match hit {
            Some(o) => {
                let (x0, y0) = (o.rect.x.min(l.rect.x), o.rect.y.min(l.rect.y));
                let (x1, y1) = (o.rect.right().max(l.rect.right()), o.rect.bottom().max(l.rect.bottom()));
                o.rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
                o.text = format!("{} {}", o.text, l.text);
                o.score = o.score.max(l.score);
            }
            None => out.push(l),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_for_wide_display() {
        assert_eq!(grid(2304, 1296), (4, 3));
        assert_eq!(grid(1512, 982), (3, 2));
        assert_eq!(grid(1920, 1080), (4, 2));
        assert_eq!(grid(400, 300), (1, 1));
        assert_eq!(passes(1512, 982, true), vec![(3, 2), (4, 2)]);
        assert_eq!(passes(2304, 1296, false), vec![(4, 3)]);
    }

    #[test]
    fn tiles_cover_frame_with_overlap() {
        let t = tile_rects(1000, 600, (2, 2), OVERLAP);
        assert_eq!(t.len(), 4);
        assert_eq!(t[0], Rect::new(0.0, 0.0, 540.0, 324.0));
        assert_eq!(t[3].right(), 1000.0);
        assert_eq!(t[3].bottom(), 600.0);
        assert!(t[1].x < 500.0, "second column starts before the midline");
    }

    #[test]
    fn map_box_scales_0_1000() {
        let r = map_box([100.0, 500.0, 600.0, 1000.0], Rect::new(200.0, 100.0, 400.0, 200.0));
        assert_eq!(r, Rect::new(240.0, 200.0, 200.0, 100.0));
    }

    #[test]
    fn stitch_joins_pieces_on_one_row_only() {
        let l = |t: &str, x, y, w| Line { text: t.into(), rect: Rect::new(x, y, w, 20.0), score: 0.5 };
        let out = stitch(vec![
            l("zation: Bearer sk-Live-9TA2", 520.0, 100.0, 300.0), l("curl -H 'Authori", 300.0, 101.0, 240.0), // overlapping pieces
            l("next row", 300.0, 130.0, 100.0),
            l("# general", 10.0, 100.0, 80.0), // sidebar: same row, 210 px (> 2 line heights) away
        ]);
        assert_eq!(out.len(), 3);
        let joined = out.iter().find(|o| o.text.starts_with("curl")).unwrap();
        assert_eq!(joined.text, "curl -H 'Authori zation: Bearer sk-Live-9TA2");
        assert_eq!((joined.rect.x, joined.rect.right()), (300.0, 820.0));
    }

    #[test]
    fn overlapping_tile_reads_merge_without_repeating_text() {
        let l = |t: &str, x, w| Line { text: t.into(), rect: Rect::new(x, 100.0, w, 20.0), score: 0.5 };
        // left tile read the start, right tile read the end of "Invoice #567933"; they overlap on "#5679"
        let out = merge_overlaps(vec![l("Invoice #5679", 400.0, 130.0), l("#567933", 490.0, 70.0)]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Invoice #567933");
        assert_eq!((out[0].rect.x, out[0].rect.right()), (400.0, 560.0));
        // an exact duplicate and a contained read fold into the wide one
        let out = merge_overlaps(vec![l("a@b.com", 10.0, 70.0), l("call a@b.com now", 0.0, 160.0), l("a@b.com", 10.0, 70.0)]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "call a@b.com now");
        // different columns stay apart
        assert_eq!(merge_overlaps(vec![l("left", 0.0, 50.0), l("right", 300.0, 50.0)]).len(), 2);
    }

    #[test]
    fn merge_without_shared_text_uses_geometry() {
        let l = |t: &str, x, w| Line { text: t.into(), rect: Rect::new(x, 100.0, w, 20.0), score: 0.5 };
        // right read repeats the first half of its text over the left read's area, but garbled
        let out = merge_overlaps(vec![l("0123456789", 0.0, 100.0), l("XX56789ABCD", 60.0, 110.0)]);
        assert_eq!(out.len(), 1);
        assert!(out[0].text.starts_with("0123456789"));
        assert!(!out[0].text.contains("XX"));
    }

    #[test]
    fn wrapped_value_is_joined_across_rows() {
        let l = |t: &str, x, y, w| Line { text: t.into(), rect: Rect::new(x, y, w, 14.0), score: 0.9 };
        // an address wrapped after "umbrella-", and a phone number wrapped after "+91"
        let out = join_wrapped(vec![
            l("Email karthik.jackson+ops@umbrella-", 100.0, 200.0, 230.0), l("health.org", 100.0, 218.0, 60.0),
            l("Phone +91", 100.0, 300.0, 120.0), l("98450 12345", 100.0, 318.0, 80.0),
        ]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().any(|o| o.text.starts_with("Email karthik.jackson+ops@umbrella-") && o.text.ends_with("health.org") && o.rect.h > 30.0));
        assert!(out.iter().any(|o| o.text == "Phone +91 98450 12345" && o.rect.h > 30.0));
        // ordinary stacked lines stay apart
        let out = join_wrapped(vec![l("Meeting notes for Monday", 100.0, 400.0, 200.0), l("Order shipped today", 100.0, 418.0, 150.0)]);
        assert_eq!(out.len(), 2);
        // a complete value on the first row is not glued to the row below
        let out = join_wrapped(vec![l("Card 4111 1111 1111 1111", 100.0, 500.0, 200.0), l("Total 12", 100.0, 518.0, 40.0)]);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn merge_keeps_both_halves_covered() {
        // One line straddling two tiles, read as two halves plus a duplicate.
        let l = |t: &str, x, w, s| Line { text: t.into(), rect: Rect::new(x, 100.0, w, 20.0), score: s };
        let out = dedupe(vec![l("rahul.sharma@", 400.0, 120.0, 0.6), l("@acmecorp.com", 500.0, 120.0, 0.5), l("rahul.sharma@", 402.0, 118.0, 0.4)]);
        assert_eq!(out.len(), 2);
        let covered_to = out.iter().map(|l| l.rect.right()).fold(0.0, f32::max);
        let covered_from = out.iter().map(|l| l.rect.x).fold(f32::MAX, f32::min);
        assert_eq!((covered_from, covered_to), (400.0, 620.0));
    }
}
