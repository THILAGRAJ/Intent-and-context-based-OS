//! Drawing in logical pixels on a canvas that may be denser (`s` device pixels per
//! logical pixel), so the same layout is sharp on a 1080-pixel phone and on a small panel.

use crate::canvas::Canvas;
use crate::font::{Face, Size, face_at};

/// Pictures a device has received, by name.
pub type Images = std::collections::HashMap<String, crate::image::Image>;

/// Which part of an activity is being drawn: everything, only what sits behind its words
/// (pictures, light, decoration), or only its words and buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    All,
    Back,
    Words,
}

pub struct Ui<'a> {
    pub cv: &'a mut Canvas,
    pub s: i32,
    /// Logical size.
    pub w: i32,
    pub h: i32,
    /// Pictures that can be drawn, if the device has any.
    pub images: Option<&'a Images>,
    /// Whether to draw costly effects (glow, blur). A slow device turns them off and
    /// keeps the same layout, pictures and words.
    pub effects: bool,
    /// How much in focus what is drawn now is, from 0 to 255: activities out of focus
    /// are drawn fainter, so the one in focus is plainly the brightest.
    pub focus: u32,
    /// The part being drawn now.
    pub layer: Layer,
    /// The shape words are drawn in, when they follow its left edge.
    pub edge: Option<crate::shape::Shape>,
}

impl<'a> Ui<'a> {
    /// An opacity as drawn at the current focus.
    /// Whether a mark is drawn in the current layer; `words` for text and buttons.
    fn shows(&self, words: bool) -> bool {
        match self.layer {
            Layer::All => true,
            Layer::Back => !words,
            Layer::Words => words,
        }
    }

    /// Where a `w`-wide line of words `h` tall on row `y` starts. Inside a shape it sits
    /// in the middle of the room the shape has on those rows, keeping `pad` from its
    /// edges; with no shape it starts at `x`.
    pub fn line_x(&self, x: i32, y: i32, w: i32, h: i32, pad: i32) -> i32 {
        let Some(e) = self.edge.as_ref() else {
            return x;
        };
        let (mut lo, mut hi) = (i32::MIN, i32::MAX);
        for row in y..y + h.max(1) {
            if let Some((a, b)) = e.span(row) {
                lo = lo.max(a);
                hi = hi.min(b);
            }
        }
        if lo == i32::MIN || hi - lo < w + 2 * pad {
            return x;
        }
        lo + pad + (hi - lo - 2 * pad - w) / 2
    }

    /// A thin bar in device pixels, part of the decoration.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) {
        if self.shows(false) {
            self.cv.round_rect(x, y, w, h, r, c, a);
        }
    }

    fn op(&self, a: u32) -> u32 {
        a * self.focus / 255
    }

    pub fn new(cv: &'a mut Canvas, s: i32) -> Self {
        let s = s.max(1);
        let (w, h) = (cv.w / s, cv.h / s);
        Ui {
            cv,
            s,
            w,
            h,
            images: None,
            effects: true,
            focus: 255,
            layer: Layer::All,
            edge: None,
        }
    }

    /// A picture by name, if the device has it.
    pub fn image(&self, name: &str) -> Option<&'a crate::image::Image> {
        self.images.and_then(|m| m.get(name))
    }

    /// Draw a picture into a logical rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn picture(&mut self, img: &crate::image::Image, x: i32, y: i32, w: i32, h: i32, a: u32) {
        if !self.shows(false) {
            return;
        }
        let s = self.s;
        let a = self.op(a);
        self.cv.image(img, x * s, y * s, w * s, h * s, a);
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
        if !self.shows(true) {
            return self.width(size, t);
        }
        let s = self.s;
        let a = self.op(a);
        self.face(size).draw(self.cv, x * s, y * s, t, c, a) / s
    }

    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) {
        if !self.shows(true) {
            return;
        }
        let s = self.s;
        let a = self.op(a);
        self.cv.round_rect(x * s, y * s, w * s, h * s, r * s, c, a);
    }

    pub fn glow(&mut self, x: f32, y: f32, r: f32, c: u32, a: u32) {
        if !self.shows(false) {
            return;
        }
        if !self.effects {
            return;
        }
        let s = self.s as f32;
        let a = self.op(a);
        // Light is never clipped: it spills softly past an activity's place, so no place
        // ever shows an edge.
        let clip = self.cv.clip.take();
        let mask = self.cv.mask.take();
        self.cv.glow(x * s, y * s, r * s, c, a);
        self.cv.clip = clip;
        self.cv.mask = mask;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, thick: f32, a0: f32, sweep: f32, c: u32, a: u32) {
        if !self.shows(false) {
            return;
        }
        let s = self.s as f32;
        let a = self.op(a);
        self.cv.arc(x * s, y * s, r * s, thick * s, a0, sweep, c, a);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: u32, a: u32) {
        if !self.shows(false) {
            return;
        }
        let s = self.s as f32;
        let a = self.op(a);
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
        if !self.shows(false) {
            return;
        }
        let s = self.s as f32;
        let a = self.op(a);
        self.cv.triangle(p.map(|(x, y)| (x * s, y * s)), c, a);
    }
}
