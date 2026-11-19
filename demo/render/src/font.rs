//! Text drawing from Fabric's embedded font (Inter, rasterised by assets/mkfont.py at
//! drawing scales 1, 2 and 3 so text stays sharp on dense panels).
//!
//! Format: "FFNT", u8 face count; per face: u8 px, u8 ascent, u8 descent, u16 glyph count;
//! per glyph: u32 code point, u8 advance, u8 width, u8 height, i16 x offset, i16 y offset,
//! then width * height alpha bytes. Little-endian. Faces come scale by scale, each scale
//! holding every `Size` in order.

use crate::canvas::Canvas;
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../assets/sans.ffnt");

struct Glyph {
    cp: u32,
    adv: i32,
    w: i32,
    h: i32,
    xoff: i32,
    yoff: i32,
    start: usize,
}

pub struct Face {
    pub px: i32,
    pub ascent: i32,
    pub descent: i32,
    glyphs: Vec<Glyph>,
}

/// Face sizes in the font file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Small = 0,
    Body = 1,
    Title = 2,
    Huge = 3,
    Lead = 4,
}

const SIZES: usize = 5;
/// The largest drawing scale the font file holds.
pub const MAX_SCALE: i32 = 3;

fn faces() -> &'static [Face] {
    static FACES: OnceLock<Vec<Face>> = OnceLock::new();
    FACES.get_or_init(|| parse(DATA).expect("embedded font is valid"))
}

fn parse(d: &[u8]) -> Option<Vec<Face>> {
    if d.get(..4)? != b"FFNT" {
        return None;
    }
    let mut p = 5;
    let mut faces = vec![];
    for _ in 0..*d.get(4)? {
        let (px, ascent, descent) = (d[p] as i32, d[p + 1] as i32, d[p + 2] as i32);
        let n = u16::from_le_bytes([d[p + 3], d[p + 4]]);
        p += 5;
        let mut glyphs = vec![];
        for _ in 0..n {
            let g = d.get(p..p + 11)?;
            let (w, h) = (g[5] as i32, g[6] as i32);
            glyphs.push(Glyph {
                cp: u32::from_le_bytes([g[0], g[1], g[2], g[3]]),
                adv: g[4] as i32,
                w,
                h,
                xoff: i16::from_le_bytes([g[7], g[8]]) as i32,
                yoff: i16::from_le_bytes([g[9], g[10]]) as i32,
                start: p + 11,
            });
            p += 11 + (w * h) as usize;
        }
        faces.push(Face {
            px,
            ascent,
            descent,
            glyphs,
        });
    }
    Some(faces)
}

pub fn face(s: Size) -> &'static Face {
    face_at(s, 1)
}

/// The face for `size` drawn at `scale` device pixels per logical pixel (1 to 3).
pub fn face_at(size: Size, scale: i32) -> &'static Face {
    let k = (scale.clamp(1, MAX_SCALE) - 1) as usize;
    &faces()[k * SIZES + size as usize]
}

impl Face {
    fn glyph(&self, c: char) -> &Glyph {
        let find = |cp: u32| self.glyphs.iter().find(|g| g.cp == cp);
        find(c as u32)
            .or_else(|| find('?' as u32))
            .expect("font has '?'")
    }

    pub fn line_height(&self) -> i32 {
        self.ascent + self.descent + self.px / 5
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.glyph(c).adv).sum()
    }

    /// Draw `text` with its top at `y`. Returns the width drawn.
    pub fn draw(&self, cv: &mut Canvas, x: i32, y: i32, text: &str, color: u32, alpha: u32) -> i32 {
        let mut pen = x;
        for c in text.chars() {
            let g = self.glyph(c);
            for gy in 0..g.h {
                for gx in 0..g.w {
                    let a = DATA[g.start + (gy * g.w + gx) as usize] as u32;
                    cv.blend(pen + g.xoff + gx, y + g.yoff + gy, color, a * alpha / 255);
                }
            }
            pen += g.adv;
        }
        pen - x
    }

    /// Shorten `text` with an ellipsis so it fits `max` pixels.
    pub fn fit(&self, text: &str, max: i32) -> String {
        if self.width(text) <= max {
            return text.to_string();
        }
        let mut out = String::new();
        for c in text.chars() {
            if self.width(&out) + self.glyph(c).adv + self.width("…") > max {
                break;
            }
            out.push(c);
        }
        out.trim_end().to_string() + "…"
    }

    /// Break `text` into lines no wider than `max`, at spaces where possible.
    pub fn wrap(&self, text: &str, max: i32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let last = lines.last_mut().unwrap();
            let trial = if last.is_empty() {
                word.to_string()
            } else {
                format!("{last} {word}")
            };
            if self.width(&trial) <= max || last.is_empty() {
                *last = trial;
            } else {
                lines.push(word.to_string());
            }
        }
        lines.into_iter().map(|l| self.fit(&l, max)).collect()
    }
}
