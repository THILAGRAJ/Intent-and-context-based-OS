//! Drawing in logical pixels on a canvas that may be denser (`s` device pixels per
//! logical pixel), so the same layout is sharp on a 1080-pixel phone and on a small panel.

use crate::canvas::Canvas;
use crate::font::{Face, Size, face_at};

pub struct Ui<'a> {
    pub cv: &'a mut Canvas,
    pub s: i32,
    /// Logical size.
    pub w: i32,
    pub h: i32,
}

impl<'a> Ui<'a> {
    pub fn new(cv: &'a mut Canvas, s: i32) -> Self {
        let s = s.max(1);
        let (w, h) = (cv.w / s, cv.h / s);
        Ui { cv, s, w, h }
    }

    pub fn face(&self, size: Size) -> &'static Face {
        face_at(size, self.s)
    }

    /// Line height in logical pixels.
    pub fn lh(&self, size: Size) -> i32 {
        self.face(size).line_height() / self.s
    }

    pub fn width(&self, size: Size, t: &str) -> i32 {
        (self.face(size).width(t) + self.s - 1) / self.s
    }

    pub fn fit(&self, size: Size, t: &str, max: i32) -> String {
        self.face(size).fit(t, max * self.s)
    }

    pub fn wrap(&self, size: Size, t: &str, max: i32) -> Vec<String> {
        self.face(size).wrap(t, max * self.s)
    }

    /// Draw text with its top at (x, y); returns the logical width drawn.
    pub fn text(&mut self, size: Size, x: i32, y: i32, t: &str, c: u32, a: u32) -> i32 {
        let s = self.s;
        self.face(size).draw(self.cv, x * s, y * s, t, c, a) / s
    }

    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) {
        let s = self.s;
        self.cv.round_rect(x * s, y * s, w * s, h * s, r * s, c, a);
    }

    pub fn glow(&mut self, x: f32, y: f32, r: f32, c: u32, a: u32) {
        let s = self.s as f32;
        self.cv.glow(x * s, y * s, r * s, c, a);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, thick: f32, a0: f32, sweep: f32, c: u32, a: u32) {
        let s = self.s as f32;
        self.cv.arc(x * s, y * s, r * s, thick * s, a0, sweep, c, a);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: u32, a: u32) {
        let s = self.s as f32;
        self.cv
            .line(x0 * s, y0 * s, x1 * s, y1 * s, thick * s, c, a);
    }

    /// A smooth curve through `pts` (logical), drawn as short straight pieces.
    pub fn curve(&mut self, pts: &[(f32, f32)], thick: f32, c: u32, a: u32) {
        for p in pts.windows(2) {
            self.line(p[0].0, p[0].1, p[1].0, p[1].1, thick, c, a);
        }
    }

    pub fn triangle(&mut self, p: [(f32, f32); 3], c: u32, a: u32) {
        let s = self.s as f32;
        self.cv.triangle(p.map(|(x, y)| (x * s, y * s)), c, a);
    }
}
