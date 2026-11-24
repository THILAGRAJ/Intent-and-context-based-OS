//! A pixel buffer and the few drawing operations Fabric screens need.
//! Pixels are 0x00RRGGBB; alpha is passed per operation (0 to 255).

#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// Drawing only lands inside this rectangle (x, y, w, h), when set.
    pub clip: Option<(i32, i32, i32, i32)>,
    /// Drawing only lands inside this shape, when set.
    pub mask: Option<Mask>,
}

/// A shape to draw inside: on each logical row from `y`, the columns `.0..`.1`, drawn
/// at `k` device pixels per logical pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub k: i32,
    pub y: i32,
    pub rows: Vec<(i32, i32)>,
}

impl Mask {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let r = y.div_euclid(self.k) - self.y;
        r >= 0
            && self
                .rows
                .get(r as usize)
                .is_some_and(|(a, b)| x >= a * self.k && x < b * self.k)
    }
}

pub fn rgb(c: u32) -> (u32, u32, u32) {
    ((c >> 16) & 255, (c >> 8) & 255, c & 255)
}

/// Mix two colours; `a` is how much of `top` (0 to 255).
pub fn mix(bottom: u32, top: u32, a: u32) -> u32 {
    let (r0, g0, b0) = rgb(bottom);
    let (r1, g1, b1) = rgb(top);
    let m = |x: u32, y: u32| (x * (255 - a) + y * a + 127) / 255;
    (m(r0, r1) << 16) | (m(g0, g1) << 8) | m(b0, b1)
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas {
            w,
            h,
            px: vec![0; (w.max(0) * h.max(0)) as usize],
            clip: None,
            mask: None,
        }
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.w + x) as usize]
    }

    pub fn blend(&mut self, x: i32, y: i32, c: u32, a: u32) {
        if a == 0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        if let Some((cx, cy, cw, ch)) = self.clip
            && (x < cx || y < cy || x >= cx + cw || y >= cy + ch)
        {
            return;
        }
        if self.mask.as_ref().is_some_and(|m| !m.contains(x, y)) {
            return;
        }
        let i = (y * self.w + x) as usize;
        self.px[i] = if a >= 255 { c } else { mix(self.px[i], c, a) };
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.blend(xx, yy, c, a);
            }
        }
    }

    /// Rounded rectangle with a one-pixel soft edge.
    #[allow(clippy::too_many_arguments)]
    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) {
        let r = r.min(w / 2).min(h / 2).max(0) as f32;
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                let px = xx as f32 + 0.5;
                let py = yy as f32 + 0.5;
                let cx = px.clamp(x as f32 + r, (x + w) as f32 - r);
                let cy = py.clamp(y as f32 + r, (y + h) as f32 - r);
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                self.blend(xx, yy, c, (a as f32 * cover) as u32);
            }
        }
    }

    /// A ring segment centred at (cx, cy), from angle `a0` sweeping `sweep` radians
    /// clockwise, with 0 at twelve o'clock.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thick: f32,
        a0: f32,
        sweep: f32,
        c: u32,
        a: u32,
    ) {
        use std::f32::consts::TAU;
        let (x0, x1) = ((cx - radius - 1.0) as i32, (cx + radius + 2.0) as i32);
        let (y0, y1) = ((cy - radius - 1.0) as i32, (cy + radius + 2.0) as i32);
        for yy in y0.max(0)..y1.min(self.h) {
            for xx in x0.max(0)..x1.min(self.w) {
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt();
                let edge = (thick / 2.0 - (d - radius + thick / 2.0).abs() + 0.5).clamp(0.0, 1.0);
                let ang = (dx.atan2(-dy) - a0).rem_euclid(TAU);
                if edge > 0.0 && ang <= sweep {
                    self.blend(xx, yy, c, (a as f32 * edge) as u32);
                }
            }
        }
    }

    /// A straight line with round ends and soft edges.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: u32, a: u32) {
        let r = thick / 2.0;
        let (bx0, bx1) = ((x0.min(x1) - r - 1.0) as i32, (x0.max(x1) + r + 2.0) as i32);
        let (by0, by1) = ((y0.min(y1) - r - 1.0) as i32, (y0.max(y1) + r + 2.0) as i32);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for yy in by0.max(0)..by1.min(self.h) {
            for xx in bx0.max(0)..bx1.min(self.w) {
                let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
                let d = ((px - x0 - t * dx).powi(2) + (py - y0 - t * dy).powi(2)).sqrt();
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.blend(xx, yy, c, (a as f32 * cover) as u32);
                }
            }
        }
    }

    /// A filled triangle with soft edges.
    pub fn triangle(&mut self, p: [(f32, f32); 3], c: u32, a: u32) {
        let xs = p.map(|q| q.0);
        let ys = p.map(|q| q.1);
        let min = |v: [f32; 3]| v[0].min(v[1]).min(v[2]);
        let max = |v: [f32; 3]| v[0].max(v[1]).max(v[2]);
        // Signed distance to each edge, positive inside (for either winding).
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
        let sign = if area < 0.0 { -1.0 } else { 1.0 };
        for yy in (min(ys) as i32).max(0)..(max(ys) as i32 + 2).min(self.h) {
            for xx in (min(xs) as i32).max(0)..(max(xs) as i32 + 2).min(self.w) {
                let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                let mut d = f32::MAX;
                for i in 0..3 {
                    let (a0, b0) = (p[i], p[(i + 1) % 3]);
                    let (ex, ey) = (b0.0 - a0.0, b0.1 - a0.1);
                    let n = (ex * ex + ey * ey).sqrt().max(1e-6);
                    d = d.min(sign * (ex * (py - a0.1) - ey * (px - a0.0)) / n);
                }
                let cover = (d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.blend(xx, yy, c, (a as f32 * cover) as u32);
                }
            }
        }
    }

    /// A soft round light centred at (cx, cy), fading to nothing at `radius`.
    pub fn glow(&mut self, cx: f32, cy: f32, radius: f32, c: u32, a: u32) {
        let (x0, x1) = ((cx - radius) as i32, (cx + radius + 1.0) as i32);
        let (y0, y1) = ((cy - radius) as i32, (cy + radius + 1.0) as i32);
        for yy in y0.max(0)..y1.min(self.h) {
            for xx in x0.max(0)..x1.min(self.w) {
                let d = ((xx as f32 - cx).powi(2) + (yy as f32 - cy).powi(2)).sqrt() / radius;
                if d < 1.0 {
                    self.blend(xx, yy, c, ((1.0 - d).powi(2) * a as f32) as u32);
                }
            }
        }
    }

    /// Dark base with a soft glow of the task's light from the upper left.
    pub fn backdrop(&mut self, light: u32) {
        let base = 0x07080c;
        let (gx, gy) = (self.w as f32 * 0.3, self.h as f32 * 0.2);
        let reach = (self.w.max(self.h) as f32) * 0.75;
        for y in 0..self.h {
            for x in 0..self.w {
                let d = ((x as f32 - gx).powi(2) + (y as f32 - gy).powi(2)).sqrt() / reach;
                let a = ((1.0 - d).max(0.0).powi(2) * 90.0) as u32;
                self.px[(y * self.w + x) as usize] = mix(base, light, a);
            }
        }
    }

    /// Keep only a circle (for round watch screens); outside becomes black.
    pub fn circle_mask(&mut self) {
        let (cx, cy, r) = (
            self.w as f32 / 2.0,
            self.h as f32 / 2.0,
            self.w.min(self.h) as f32 / 2.0,
        );
        for y in 0..self.h {
            for x in 0..self.w {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let keep = (r - d + 0.5).clamp(0.0, 1.0);
                let i = (y * self.w + x) as usize;
                self.px[i] = mix(0, self.px[i], (keep * 255.0) as u32);
            }
        }
    }

    /// Box blur, run three times for a near-Gaussian look. Cost does not grow with radius.
    pub fn blur(&mut self, radius: i32) {
        self.blur_rect(0, 0, self.w, self.h, radius);
    }

    /// The same blur kept inside one rectangle: what is outside it is untouched, and the
    /// rectangle's own edge pixels stand in for what lies beyond it.
    pub fn blur_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        if radius <= 0 || x1 - x0 < 2 || y1 - y0 < 2 {
            return;
        }
        let area = (x0, y0, x1 - x0, y1 - y0);
        for _ in 0..3 {
            self.blur_pass(area, radius, true);
            self.blur_pass(area, radius, false);
        }
    }

    fn blur_pass(&mut self, (x, y, w, h): (i32, i32, i32, i32), r: i32, horizontal: bool) {
        let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
        let stride = self.w;
        let at = |o: i32, i: i32| {
            if horizontal {
                ((y + o) * stride + x + i) as usize
            } else {
                ((y + i) * stride + x + o) as usize
            }
        };
        let mut line = vec![(0u32, 0u32, 0u32); inner as usize];
        for o in 0..outer {
            for (i, slot) in line.iter_mut().enumerate() {
                *slot = rgb(self.px[at(o, i as i32)]);
            }
            let n = (2 * r + 1) as u32;
            let get = |i: i32| line[i.clamp(0, inner - 1) as usize];
            let mut sum = (0, 0, 0);
            for i in -r..=r {
                let p = get(i);
                sum = (sum.0 + p.0, sum.1 + p.1, sum.2 + p.2);
            }
            for i in 0..inner {
                self.px[at(o, i)] = ((sum.0 / n) << 16) | ((sum.1 / n) << 8) | (sum.2 / n);
                let (add, sub) = (get(i + r + 1), get(i - r));
                sum = (
                    sum.0 + add.0 - sub.0,
                    sum.1 + add.1 - sub.1,
                    sum.2 + add.2 - sub.2,
                );
            }
        }
    }

    /// The same blur, kept to `mask`: pixels outside it are left as they were.
    pub fn blur_mask(&mut self, mask: &Mask, radius: i32) {
        let k = mask.k;
        let filled: Vec<(usize, &(i32, i32))> = mask
            .rows
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| b > a)
            .collect();
        let (Some(first), Some(last)) = (filled.first(), filled.last()) else {
            return;
        };
        let x0 = filled.iter().map(|(_, s)| s.0).min().unwrap_or(0) * k;
        let x1 = filled.iter().map(|(_, s)| s.1).max().unwrap_or(0) * k;
        let (y0, y1) = (
            (mask.y + first.0 as i32) * k,
            (mask.y + last.0 as i32 + 1) * k,
        );
        let (bx0, by0) = (x0.max(0), y0.max(0));
        let (bx1, by1) = (x1.min(self.w), y1.min(self.h));
        if bx1 <= bx0 || by1 <= by0 {
            return;
        }
        let bw = (bx1 - bx0) as usize;
        let mut before = Vec::with_capacity(bw * (by1 - by0) as usize);
        for y in by0..by1 {
            let i = (y * self.w + bx0) as usize;
            before.extend_from_slice(&self.px[i..i + bw]);
        }
        self.blur_rect(x0, y0, x1 - x0, y1 - y0, radius);
        for y in by0..by1 {
            for x in bx0..bx1 {
                if !mask.contains(x, y) {
                    let b = (y - by0) as usize * bw + (x - bx0) as usize;
                    self.px[(y * self.w + x) as usize] = before[b];
                }
            }
        }
    }

    /// Cross-fade towards `other` (same size); `t` is 0 to 255.
    pub fn fade_to(&mut self, other: &Canvas, t: u32) {
        for (p, q) in self.px.iter_mut().zip(&other.px) {
            *p = mix(*p, *q, t);
        }
    }
}
