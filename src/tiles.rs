//! Tile grid for OCR (Mirage sees 512 px, so small text needs tiles) and merging results.
use crate::{Line, Rect};

pub const OVERLAP: f32 = 0.08;

/// 2×2 up to 2000 pt wide, 3×2 above that.
pub fn grid(width_pt: u32) -> (u32, u32) {
    if width_pt > 2000 { (3, 2) } else { (2, 2) }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_for_wide_display() {
        assert_eq!(grid(2304), (3, 2));
        assert_eq!(grid(1512), (2, 2));
        assert_eq!(grid(1920), (2, 2));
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
