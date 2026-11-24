//! Shapes that share a screen the way living cells share a dish: every activity gets a
//! piece of the screen whose area follows how much it matters, the pieces fill the screen
//! with no gaps, and their borders fall wherever neighbours meet, not on a grid.
//!
//! The pieces are cells of a power diagram: each activity has a site and a weight, and a
//! point belongs to the activity whose site is nearest once weights are taken off. The
//! weights are tuned until every cell has its target area, and each site is drawn toward
//! the middle of its cell, so cells stay compact enough to hold words. Cells of a power
//! diagram are convex, so a cell is one span of columns on each row it covers.

use crate::scene::Rect;

/// One activity's piece of the screen: on each row from `y`, the columns from `.0` up to
/// (not including) `.1`. A row with nothing has `.0 == .1`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shape {
    pub y: i32,
    pub rows: Vec<(i32, i32)>,
}

impl Shape {
    /// A whole rectangle as a shape.
    pub fn rect(r: Rect) -> Shape {
        Shape {
            y: r.y,
            rows: vec![(r.x, r.x + r.w); r.h.max(0) as usize],
        }
    }

    pub fn area(&self) -> i64 {
        self.rows.iter().map(|(a, b)| (b - a).max(0) as i64).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.area() == 0
    }

    /// The span on row `y`, if the shape covers it.
    pub fn span(&self, y: i32) -> Option<(i32, i32)> {
        let k = y - self.y;
        (k >= 0)
            .then(|| self.rows.get(k as usize).copied())
            .flatten()
            .filter(|(a, b)| b > a)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.span(y).is_some_and(|(a, b)| x >= a && x < b)
    }

    /// The smallest rectangle around the shape.
    pub fn bounds(&self) -> Rect {
        let filled: Vec<(i32, (i32, i32))> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| b > a)
            .map(|(k, s)| (self.y + k as i32, *s))
            .collect();
        let (Some(first), Some(last)) = (filled.first(), filled.last()) else {
            return Rect {
                x: 0,
                y: self.y,
                w: 0,
                h: 0,
            };
        };
        let x0 = filled.iter().map(|(_, s)| s.0).min().unwrap_or(0);
        let x1 = filled.iter().map(|(_, s)| s.1).max().unwrap_or(0);
        Rect {
            x: x0,
            y: first.0,
            w: x1 - x0,
            h: last.0 - first.0 + 1,
        }
    }

    /// The middle of the shape, weighted by its area.
    pub fn centre(&self) -> (f32, f32) {
        let (mut ax, mut ay, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for (k, (a, b)) in self.rows.iter().enumerate() {
            let w = (b - a).max(0) as f64;
            ax += w * (*a as f64 + *b as f64) / 2.0;
            ay += w * (self.y as f64 + k as f64 + 0.5);
            n += w;
        }
        if n == 0.0 {
            let b = self.bounds();
            return ((b.x + b.w / 2) as f32, (b.y + b.h / 2) as f32);
        }
        ((ax / n) as f32, (ay / n) as f32)
    }

    /// The largest upright rectangle inside the shape that is at least `min_w` wide: where
    /// words can run in whole lines. Falls back to the widest rows when none is that wide.
    pub fn inner(&self, min_w: i32) -> Rect {
        self.inner_at_least(min_w, 1)
    }

    /// The same, at least `min_h` tall as well; empty when there is none.
    pub fn inner_at_least(&self, min_w: i32, min_h: i32) -> Rect {
        let n = self.rows.len();
        let mut best = (
            0i64,
            Rect {
                x: 0,
                y: self.y,
                w: 0,
                h: 0,
            },
        );
        let min_w = min_w.min(self.widest());
        for top in 0..n {
            let (mut lo, mut hi) = self.rows[top];
            if hi - lo < min_w {
                continue;
            }
            for bottom in top..n {
                let (a, b) = self.rows[bottom];
                lo = lo.max(a);
                hi = hi.min(b);
                if hi - lo < min_w {
                    break;
                }
                let area = (hi - lo) as i64 * (bottom - top + 1) as i64;
                if area > best.0 && (bottom - top + 1) as i32 >= min_h {
                    best = (
                        area,
                        Rect {
                            x: lo,
                            y: self.y + top as i32,
                            w: hi - lo,
                            h: (bottom - top + 1) as i32,
                        },
                    );
                }
            }
        }
        best.1
    }

    fn widest(&self) -> i32 {
        self.rows.iter().map(|(a, b)| b - a).max().unwrap_or(0)
    }

    /// Part way from `self` to `to` (`t` from 0 to 1), row by row. A row one of them does
    /// not cover counts as a point at its middle, so a shape grows out of, or shrinks into,
    /// its own centre.
    pub fn lerp(&self, to: &Shape, t: f32) -> Shape {
        let top = self.y.min(to.y);
        let end = (self.y + self.rows.len() as i32).max(to.y + to.rows.len() as i32);
        let at = |s: &Shape, y: i32| {
            s.span(y).unwrap_or_else(|| {
                let c = s.centre().0 as i32;
                (c, c)
            })
        };
        let m = |a: i32, b: i32| a + ((b - a) as f32 * t).round() as i32;
        let rows: Vec<(i32, i32)> = (top..end)
            .map(|y| {
                let (a, b) = (at(self, y), at(to, y));
                let (x0, x1) = (m(a.0, b.0), m(a.1, b.1));
                (x0, x1.max(x0))
            })
            .collect();
        Shape { y: top, rows }.trimmed()
    }

    /// The shape shrunk to a point at its own centre: where an arriving activity grows
    /// from and a leaving one shrinks into.
    pub fn seed(&self) -> Shape {
        let (cx, cy) = self.centre();
        Shape {
            y: cy as i32,
            rows: vec![(cx as i32, cx as i32)],
        }
    }

    fn trimmed(mut self) -> Shape {
        while self.rows.last().is_some_and(|(a, b)| b <= a) {
            self.rows.pop();
        }
        let lead = self.rows.iter().take_while(|(a, b)| b <= a).count();
        if lead == self.rows.len() {
            return Shape {
                y: self.y,
                rows: vec![],
            };
        }
        self.rows.drain(..lead);
        self.y += lead as i32;
        self
    }
}

/// One activity to place: where the situation would like it (`at`, a point in `room`)
/// and the area it should get.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub at: (f32, f32),
    pub area: f32,
}

/// Share `room` among `wants`: one shape each, in the same order, together covering the
/// whole room, each as close to its wanted area as the others allow, their borders
/// flowing in soft curves.
pub fn share(room: Rect, wants: &[Want]) -> Vec<Shape> {
    flow(room, &settle(room, wants))
}

/// The same sharing with straight borders, before [`flow`] curves them: what to judge an
/// arrangement by. The weights of a power diagram are tuned until each cell has its
/// area, and each site is drawn part way towards the middle of its cell now and then, so
/// cells round out.
pub fn settle(room: Rect, wants: &[Want]) -> Vec<Shape> {
    let rounds = 160;
    let n = wants.len();
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![Shape::rect(room)];
    }
    let total: f32 = wants.iter().map(|w| w.area.max(1.0)).sum();
    let room_area = (room.w * room.h) as f32;
    let target: Vec<f32> = wants
        .iter()
        .map(|w| w.area.max(1.0) / total * room_area)
        .collect();
    let inside = |(x, y): (f32, f32)| {
        (
            x.clamp(room.x as f32 + 1.0, (room.x + room.w) as f32 - 1.0),
            y.clamp(room.y as f32 + 1.0, (room.y + room.h) as f32 - 1.0),
        )
    };
    let mut sites: Vec<(f32, f32)> = wants.iter().map(|w| inside(w.at)).collect();
    // Sites that start on top of each other are nudged apart, so each has a cell.
    for k in 1..n {
        for j in 0..k {
            let (dx, dy) = (sites[k].0 - sites[j].0, sites[k].1 - sites[j].1);
            if dx * dx + dy * dy < 4.0 {
                sites[k] = inside((sites[k].0 + 7.0 * k as f32, sites[k].1 + 5.0 * k as f32));
            }
        }
    }
    let mut weights = vec![0.0f32; n];
    // While tuning, cells are measured on every few rows only: enough to steer by, and
    // cheap enough to try several arrangements on a phone.
    let mut cells = measure(room, &sites, &weights, STRIDE);
    for round in 0..rounds {
        let areas: Vec<f32> = cells.iter().map(|c| c.0).collect();
        // A cell short of its area pushes its border out, one with too much draws it in.
        // A border moves about (weight change) / (2 x distance between sites), so the
        // change is scaled by how far the site is from its neighbours.
        for k in 0..n {
            let near = (0..n)
                .filter(|&j| j != k)
                .map(|j| {
                    let (dx, dy) = (sites[k].0 - sites[j].0, sites[k].1 - sites[j].1);
                    (dx * dx + dy * dy).sqrt()
                })
                .fold(f32::MAX, f32::min);
            let short = (target[k] - areas[k]) / target[k].max(1.0);
            weights[k] += short * near * near * 0.35;
        }
        // Keep every site inside its own cell: a weight may not swallow a neighbour's site.
        for k in 0..n {
            for j in 0..n {
                if j == k {
                    continue;
                }
                let (dx, dy) = (sites[k].0 - sites[j].0, sites[k].1 - sites[j].1);
                let d2 = dx * dx + dy * dy;
                if weights[k] - weights[j] > d2 * 0.9 {
                    weights[k] = weights[j] + d2 * 0.9;
                }
            }
        }
        cells = measure(room, &sites, &weights, STRIDE);
        // Every few rounds each site moves part way to the middle of its cell, so cells
        // round out; it stays near where the situation put it.
        if round % 4 == 3 && round < rounds * 3 / 4 {
            for k in 0..n {
                if cells[k].0 <= 0.0 {
                    continue;
                }
                let c = (cells[k].1, cells[k].2);
                let pull = 0.3;
                sites[k] = inside((
                    sites[k].0 + (c.0 - sites[k].0) * pull,
                    sites[k].1 + (c.1 - sites[k].1) * pull,
                ));
            }
            cells = measure(room, &sites, &weights, STRIDE);
        }
    }
    cells_of(room, &sites, &weights)
}

/// Rows apart that cells are measured on while weights are tuned.
const STRIDE: i32 = 3;

/// Each cell's area and middle, from every `stride`-th row.
fn measure(room: Rect, sites: &[(f32, f32)], weights: &[f32], stride: i32) -> Vec<(f32, f32, f32)> {
    let n = sites.len();
    let mut acc = vec![(0.0f32, 0.0f32, 0.0f32); n];
    let mut row = vec![(0, 0); n];
    for r in (0..room.h).step_by(stride.max(1) as usize) {
        let y = room.y + r;
        spans(room, sites, weights, y, &mut row);
        for (a, &(x0, x1)) in acc.iter_mut().zip(&row) {
            let w = (x1 - x0).max(0) as f32 * stride as f32;
            a.0 += w;
            a.1 += w * (x0 + x1) as f32 / 2.0;
            a.2 += w * (y as f32 + 0.5);
        }
    }
    acc.into_iter()
        .map(|(a, x, y)| {
            if a > 0.0 {
                (a, x / a, y / a)
            } else {
                (0.0, 0.0, 0.0)
            }
        })
        .collect()
}

/// Bend straight borders into slow curves, the way the edge of a living cell flows: every
/// point takes the owner of a point a little way off along a smooth, slowly turning
/// current. The current is the same everywhere for a room, so a border's curve follows
/// from where it runs, and pieces keep their areas on the whole. A row a piece would
/// cross twice goes to its neighbour there, so each piece stays one span on each row and
/// together they still cover the room exactly once.
pub fn flow(room: Rect, cells: &[Shape]) -> Vec<Shape> {
    let n = cells.len();
    if n < 2 || n >= u8::MAX as usize || room.w <= 0 || room.h <= 0 {
        return cells.to_vec();
    }
    let (w, h) = (room.w as usize, room.h as usize);
    let mut owner = vec![u8::MAX; w * h];
    for (i, c) in cells.iter().enumerate() {
        for (k, (a, b)) in c.rows.iter().enumerate() {
            let y = c.y + k as i32 - room.y;
            if y < 0 || y >= room.h {
                continue;
            }
            for x in (a - room.x).max(0)..(b - room.x).min(room.w) {
                owner[y as usize * w + x as usize] = i as u8;
            }
        }
    }
    // Rounding can leave a point between two spans: it goes to its left neighbour.
    for y in 0..h {
        let row = &mut owner[y * w..(y + 1) * w];
        let first = row.iter().copied().find(|&o| o != u8::MAX).unwrap_or(0);
        let mut last = first;
        for o in row.iter_mut() {
            if *o == u8::MAX {
                *o = last;
            } else {
                last = *o;
            }
        }
    }
    // The current: a few slow waves, as far across as a twentieth of the room and as
    // long as most of it, sampled on a coarse grid and blended between. It turns gently
    // enough (it never moves a point further than the distance to its neighbour) that
    // no border folds back on itself.
    let side = room.w.min(room.h) as f32;
    let (reach, f) = (side * 0.055, std::f32::consts::TAU / (side * 0.8));
    let current = |x: f32, y: f32| {
        let dx = (y * f + 1.3).sin() + 0.6 * ((x * 0.7 + y * 0.4) * f * 1.3 + 0.4).sin();
        let dy = (x * f + 2.1).sin() + 0.6 * ((x * 0.5 - y * 0.8) * f * 1.2 + 2.7).sin();
        (dx * reach / 1.6, dy * reach / 1.6)
    };
    const STEP: usize = 8;
    let (gw, gh) = (w / STEP + 2, h / STEP + 2);
    let grid: Vec<(f32, f32)> = (0..gh)
        .flat_map(|gy| (0..gw).map(move |gx| ((gx * STEP) as f32, (gy * STEP) as f32)))
        .map(|(x, y)| current(x, y))
        .collect();
    let mut rows: Vec<Vec<(i32, i32)>> = vec![Vec::with_capacity(h); n];
    let mut line = vec![0u8; w];
    for y in 0..h {
        let (gy, ty) = (y / STEP, (y % STEP) as f32 / STEP as f32);
        for (x, o) in line.iter_mut().enumerate() {
            let (gx, tx) = (x / STEP, (x % STEP) as f32 / STEP as f32);
            let at = |i: usize, j: usize| grid[j * gw + i];
            let blend = |a: (f32, f32), b: (f32, f32), t: f32| {
                (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
            };
            let top = blend(at(gx, gy), at(gx + 1, gy), tx);
            let low = blend(at(gx, gy + 1), at(gx + 1, gy + 1), tx);
            // The current slows to nothing at the room's sides, so a border meets the
            // side of the screen cleanly instead of folding back on itself there.
            let calm = |d: usize, len: usize| {
                let t = (d.min(len - 1 - d) as f32 / (reach * 6.0)).min(1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let still = calm(x, w).min(calm(y, h));
            let (dx, dy) = blend(top, low, ty);
            let (dx, dy) = (dx * still, dy * still);
            let sx = (x as f32 + dx).round().clamp(0.0, (w - 1) as f32) as usize;
            let sy = (y as f32 + dy).round().clamp(0.0, (h - 1) as f32) as usize;
            *o = owner[sy * w + sx];
        }
        // Runs along the row; a piece met more than once keeps its longest run, and its
        // others go to their larger neighbour, smallest first.
        let mut runs: Vec<(u8, usize, usize)> = vec![];
        for (x, &o) in line.iter().enumerate() {
            match runs.last_mut() {
                Some(r) if r.0 == o => r.2 = x + 1,
                _ => runs.push((o, x, x + 1)),
            }
        }
        loop {
            let twice = |o: u8| runs.iter().filter(|r| r.0 == o).count() > 1;
            let Some(k) = (0..runs.len())
                .filter(|&k| twice(runs[k].0))
                .min_by_key(|&k| runs[k].2 - runs[k].1)
            else {
                break;
            };
            let len = |j: usize| runs.get(j).map_or(0, |r| r.2 - r.1);
            let to = if k > 0 && (len(k - 1) >= len(k + 1)) {
                runs[k - 1].0
            } else {
                runs[k + 1].0
            };
            runs[k].0 = to;
            let mut merged: Vec<(u8, usize, usize)> = vec![];
            for r in runs.drain(..) {
                match merged.last_mut() {
                    Some(m) if m.0 == r.0 => m.2 = r.2,
                    _ => merged.push(r),
                }
            }
            runs = merged;
        }
        for (i, row) in rows.iter_mut().enumerate() {
            let span = runs
                .iter()
                .find(|r| r.0 as usize == i)
                .map_or((0, 0), |r| (room.x + r.1 as i32, room.x + r.2 as i32));
            row.push(span);
        }
    }
    rows.into_iter()
        .map(|rows| Shape { y: room.y, rows }.trimmed())
        .collect()
}

/// The cells of the power diagram of `sites` with `weights`, clipped to `room`.
fn cells_of(room: Rect, sites: &[(f32, f32)], weights: &[f32]) -> Vec<Shape> {
    let n = sites.len();
    let mut cells: Vec<Shape> = (0..n)
        .map(|_| Shape {
            y: room.y,
            rows: Vec::with_capacity(room.h as usize),
        })
        .collect();
    let mut row = vec![(0, 0); n];
    for r in 0..room.h {
        spans(room, sites, weights, room.y + r, &mut row);
        for (c, s) in cells.iter_mut().zip(&row) {
            c.rows.push(*s);
        }
    }
    cells.into_iter().map(Shape::trimmed).collect()
}

/// Each cell's span on row `y`, into `out`.
fn spans(room: Rect, sites: &[(f32, f32)], weights: &[f32], y: i32, out: &mut [(i32, i32)]) {
    let n = sites.len();
    let (left, right) = (room.x as f32, (room.x + room.w) as f32);
    let y = y as f32 + 0.5;
    for i in 0..n {
        let (xi, yi) = sites[i];
        let (mut lo, mut hi) = (left, right);
        for j in 0..n {
            if j == i {
                continue;
            }
            // |p - si|^2 - wi <= |p - sj|^2 - wj, which is linear in x on this row.
            let (xj, yj) = sites[j];
            let a = 2.0 * (xj - xi);
            let b = weights[i] - weights[j] - (xi * xi - xj * xj) - 2.0 * (yj - yi) * y
                + (yj * yj - yi * yi);
            if a.abs() < 1e-6 {
                if b < 0.0 {
                    hi = lo;
                }
            } else if a > 0.0 {
                hi = hi.min(b / a);
            } else {
                lo = lo.max(b / a);
            }
        }
        let (x0, x1) = (lo.round() as i32, hi.round() as i32);
        out[i] = (x0, x1.max(x0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cell_gets_its_area_and_the_room_is_covered() {
        let room = Rect {
            x: 0,
            y: 14,
            w: 360,
            h: 690,
        };
        let total = (360 * 690) as f32;
        for parts in [
            vec![0.5, 0.25, 0.15, 0.1],
            vec![0.45, 0.2, 0.15, 0.1, 0.1],
            vec![0.4, 0.3, 0.3],
            vec![0.7, 0.3],
        ] {
            let n = parts.len();
            let wants: Vec<Want> = parts
                .iter()
                .enumerate()
                .map(|(k, &p)| {
                    let a = k as f32 / n as f32 * 6.0;
                    Want {
                        at: (180.0 + 120.0 * a.cos(), 380.0 + 250.0 * a.sin()),
                        area: p * total,
                    }
                })
                .collect();
            let cells = share(room, &wants);
            let sum: i64 = cells.iter().map(Shape::area).sum();
            assert!((sum as f32 - total).abs() < total * 0.01, "covered {sum}");
            for (c, w) in cells.iter().zip(&wants) {
                let got = c.area() as f32;
                assert!((got / w.area - 1.0).abs() < 0.08, "{got} for {}", w.area);
            }
        }
    }
}
