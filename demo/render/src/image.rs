//! Pictures from apps: decoding the QOI format the Fabric link carries, and drawing them
//! scaled with smooth (bilinear) sampling.
//!
//! QOI is small, lossless and simple enough to decode safely in a few lines
//! (https://qoiformat.org). Sizes are limited, so a hostile picture cannot exhaust memory.

use crate::canvas::{Canvas, mix};

/// Largest picture accepted, in pixels per side.
pub const MAX_SIDE: u32 = 2048;

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    /// 0xAARRGGBB, row by row.
    pub px: Vec<u32>,
}

/// Decode a QOI picture. None if it is malformed or too large.
pub fn decode(b: &[u8]) -> Option<Image> {
    if b.len() < 14 + 8 || &b[..4] != b"qoif" {
        return None;
    }
    let w = u32::from_be_bytes(b[4..8].try_into().ok()?);
    let h = u32::from_be_bytes(b[8..12].try_into().ok()?);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let n = (w * h) as usize;
    let mut px = Vec::with_capacity(n);
    let mut index = [[0u8; 4]; 64];
    let mut p = [0u8, 0, 0, 255];
    let mut i = 14;
    let end = b.len() - 8;
    while px.len() < n {
        let op = *b.get(i).filter(|_| i < end)?;
        i += 1;
        match op {
            0xfe => {
                p[..3].copy_from_slice(b.get(i..i + 3)?);
                i += 3;
            }
            0xff => {
                p.copy_from_slice(b.get(i..i + 4)?);
                i += 4;
            }
            _ => match op >> 6 {
                0 => p = index[op as usize],
                1 => {
                    p[0] = p[0].wrapping_add((op >> 4 & 3).wrapping_sub(2));
                    p[1] = p[1].wrapping_add((op >> 2 & 3).wrapping_sub(2));
                    p[2] = p[2].wrapping_add((op & 3).wrapping_sub(2));
                }
                2 => {
                    let b2 = *b.get(i)?;
                    i += 1;
                    let dg = (op & 63).wrapping_sub(32);
                    p[0] = p[0].wrapping_add(dg.wrapping_add(b2 >> 4).wrapping_sub(8));
                    p[1] = p[1].wrapping_add(dg);
                    p[2] = p[2].wrapping_add(dg.wrapping_add(b2 & 15).wrapping_sub(8));
                }
                _ => {
                    let run = (op & 63) as usize + 1;
                    let v = argb(p);
                    for _ in 0..run.min(n - px.len()) {
                        px.push(v);
                    }
                    continue;
                }
            },
        }
        let h =
            (p[0] as usize * 3 + p[1] as usize * 5 + p[2] as usize * 7 + p[3] as usize * 11) % 64;
        index[h] = p;
        px.push(argb(p));
    }
    Some(Image { w, h, px })
}

fn argb(p: [u8; 4]) -> u32 {
    (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
}

impl Image {
    /// The colour and coverage at (u, v) in picture pixels, sampled smoothly.
    fn sample(&self, u: f32, v: f32) -> (u32, u32) {
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let at = |x: f32, y: f32| {
            let x = (x as i64).clamp(0, self.w as i64 - 1) as u32;
            let y = (y as i64).clamp(0, self.h as i64 - 1) as u32;
            self.px[(y * self.w + x) as usize]
        };
        let q = [
            (at(x0, y0), (1.0 - fx) * (1.0 - fy)),
            (at(x0 + 1.0, y0), fx * (1.0 - fy)),
            (at(x0, y0 + 1.0), (1.0 - fx) * fy),
            (at(x0 + 1.0, y0 + 1.0), fx * fy),
        ];
        // Premultiplied, so transparent edges do not bleed dark fringes.
        let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
        for (c, wgt) in q {
            let ca = (c >> 24) as f32 / 255.0 * wgt;
            r += ((c >> 16) & 255) as f32 * ca;
            g += ((c >> 8) & 255) as f32 * ca;
            b += (c & 255) as f32 * ca;
            a += ca;
        }
        if a <= 0.0 {
            return (0, 0);
        }
        let c = ((r / a) as u32) << 16 | ((g / a) as u32) << 8 | (b / a) as u32;
        (c, (a * 255.0) as u32)
    }
}

impl Canvas {
    /// Draw `img` into the rectangle (x, y, w, h) in canvas pixels, at opacity `alpha`.
    pub fn image(&mut self, img: &Image, x: i32, y: i32, w: i32, h: i32, alpha: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (sx, sy) = (img.w as f32 / w as f32, img.h as f32 / h as f32);
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                let u = (xx - x) as f32 * sx + sx * 0.5 - 0.5;
                let v = (yy - y) as f32 * sy + sy * 0.5 - 0.5;
                let (c, a) = img.sample(u, v);
                self.blend(xx, yy, c, a * alpha / 255);
            }
        }
    }

    /// Darken towards `c` from nothing at `y0` to `a` at `y1` (or the reverse when
    /// `y1 < y0`), across the whole width: lets text float over a picture.
    pub fn fade_rows(&mut self, y0: i32, y1: i32, c: u32, a: u32) {
        let (lo, hi) = (y0.min(y1), y0.max(y1));
        let span = (hi - lo).max(1) as f32;
        for y in lo.max(0)..hi.min(self.h) {
            let t = (y - y0).abs() as f32 / span;
            let k = (t * t * (3.0 - 2.0 * t) * a as f32) as u32;
            let row = (y * self.w) as usize;
            for p in &mut self.px[row..row + self.w as usize] {
                *p = mix(*p, c, k);
            }
        }
    }
}
