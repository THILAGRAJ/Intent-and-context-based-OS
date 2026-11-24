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
        for top in 0..n {
            let (mut lo, mut hi) = self.rows[top];
            if hi - lo < min_w.min(self.widest()) {
                continue;
            }
            for bottom in top..n {
                let (a, b) = self.rows[bottom];
                lo = lo.max(a);
                hi = hi.min(b);
                if hi - lo < min_w.min(self.widest()) {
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
/// whole room, each as close to its wanted area as the others allow.
pub fn share(room: Rect, wants: &[Want]) -> Vec<Shape> {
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
    let mut cells = cells_of(room, &sites, &weights);
    for round in 0..160 {
        let areas: Vec<f32> = cells.iter().map(|c| c.area() as f32).collect();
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
        cells = cells_of(room, &sites, &weights);
        // Every few rounds each site moves part way to the middle of its cell, so cells
        // round out; it stays near where the situation put it.
        if round % 4 == 3 && round < 120 {
            for k in 0..n {
                if cells[k].is_empty() {
                    continue;
                }
                let c = cells[k].centre();
                let pull = 0.3;
                sites[k] = inside((
                    sites[k].0 + (c.0 - sites[k].0) * pull,
                    sites[k].1 + (c.1 - sites[k].1) * pull,
                ));
            }
            cells = cells_of(room, &sites, &weights);
        }
    }
    cells
}

/// The cells of the power diagram of `sites` with `weights`, clipped to `room`.
fn cells_of(room: Rect, sites: &[(f32, f32)], weights: &[f32]) -> Vec<Shape> {
    let n = sites.len();
    let (left, right) = (room.x as f32, (room.x + room.w) as f32);
    let mut cells: Vec<Shape> = (0..n)
        .map(|_| Shape {
            y: room.y,
            rows: Vec::with_capacity(room.h as usize),
        })
        .collect();
    for row in 0..room.h {
        let y = (room.y + row) as f32 + 0.5;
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
                let b = weights[i]
                    - weights[j]
                    - (xi * xi - xj * xj)
                    - 2.0 * (yj - yi) * y
                    - (yi * yi - yj * yj);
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
            cells[i].rows.push((x0, x1.max(x0)));
        }
    }
    cells.into_iter().map(Shape::trimmed).collect()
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
