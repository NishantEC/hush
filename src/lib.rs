//! Hush core: platform-independent logic (rules, PII, tiling, frames, pipeline).
pub mod frame;
pub mod locate;
pub mod models;
pub mod pii;
pub mod pipeline;
pub mod rules;
pub mod store;
pub mod tiles;

/// Axis-aligned rectangle in frame pixels (top-left origin).
#[derive(Clone, Copy, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }
    pub fn intersect(&self, o: &Rect) -> f32 {
        let ix = (self.right().min(o.right()) - self.x.max(o.x)).max(0.0);
        let iy = (self.bottom().min(o.bottom()) - self.y.max(o.y)).max(0.0);
        ix * iy
    }
    pub fn iou(&self, o: &Rect) -> f32 {
        let i = self.intersect(o);
        let u = self.area() + o.area() - i;
        if u > 0.0 { i / u } else { 0.0 }
    }
    pub fn pad(&self, p: f32) -> Rect {
        Rect::new(self.x - p, self.y - p, self.w + 2.0 * p, self.h + 2.0 * p)
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// One OCR line: text plus its box in frame pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub rect: Rect,
    pub score: f32,
}

pub mod mirage;
#[cfg(target_os = "macos")]
pub mod mac;
