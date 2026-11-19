//! Phone and tablet screens: the activities that matter now share one surface.
//!
//! The hub decides, moment by moment, which activities show at all and how much of the
//! screen each gets (`Item::share`). Here the screen is split in proportion to those
//! shares, and each activity draws its own live view to fit the space it got: a trip is
//! its map with the car on the route, media is its playing frame, a product its price and
//! Buy, an agenda its text, a feed its posts. Big spaces show the whole view, small ones a
//! glance. Nothing is a picture prepared in advance; every shape comes from the task's
//! data each frame. The device animates between layouts (see `fabric-device`), so
//! activities grow, shrink, and give their space to the next one.

use crate::font::Size;
use crate::ui::Ui;
use crate::{AMBER, ASK, DIM, FG, Hit, countdown};
use fabric_link::{Item, Screen};
use std::f32::consts::TAU;

const LINK: u32 = 0x8cc4ff;
const ROUTE: u32 = 0x9fc8ff;
const INK: u32 = 0x111318;
const ORB: f32 = 22.0;
/// Space above the surfaces (what changed) and below them (Ask).
const TOP: i32 = 30;
const BOTTOM: i32 = 64;
const GAP: i32 = 4;
const SIDE: i32 = 8;

/// Where an activity sits, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// Part way from `self` to `to` (`t` from 0 to 1).
    pub fn lerp(&self, to: &Rect, t: f32) -> Rect {
        let m = |a: i32, b: i32| a + ((b - a) as f32 * t).round() as i32;
        Rect {
            x: m(self.x, to.x),
            y: m(self.y, to.y),
            w: m(self.w, to.w),
            h: m(self.h, to.h),
        }
    }

    /// The same place with no height: where an activity grows from or shrinks into.
    pub fn collapsed(&self) -> Rect {
        Rect {
            y: self.y + self.h / 2,
            h: 0,
            ..*self
        }
    }
}

/// Split a `w` x `h` screen among the shown activities (share > 0), largest first. Larger
/// activities get whole rows; small ones pair up side by side.
pub fn layout(s: &Screen, w: i32, h: i32) -> Vec<(String, Rect)> {
    let mut shown: Vec<&Item> = std::iter::once(&s.leader)
        .chain(&s.rest)
        .filter(|i| i.share > 0)
        .collect();
    if shown.is_empty() {
        // An older hub sends no shares: show the leader alone.
        shown.push(&s.leader);
    }
    shown.sort_by(|a, b| b.share.cmp(&a.share).then(a.depth.cmp(&b.depth)));
    let mut rows: Vec<Vec<&Item>> = vec![];
    let mut i = 0;
    while i < shown.len() {
        let small = |k: usize| shown.get(k).is_some_and(|it| it.share < 16);
        if i > 0 && small(i) && small(i + 1) {
            rows.push(vec![shown[i], shown[i + 1]]);
            i += 2;
        } else {
            rows.push(vec![shown[i]]);
            i += 1;
        }
    }
    let avail = (h - TOP - BOTTOM - GAP * (rows.len() as i32 - 1)).max(1);
    let weight = |r: &Vec<&Item>| r.iter().map(|i| i.share.max(1) as f32).sum::<f32>();
    let total: f32 = rows.iter().map(weight).sum();
    let min = |r: &Vec<&Item>| if r.len() > 1 { 96 } else { 52 };
    let mut hs: Vec<i32> = rows
        .iter()
        .map(|r| ((weight(r) / total) * avail as f32) as i32)
        .collect();
    // Every row gets at least a glance's height, taken from the largest.
    for k in 0..rows.len() {
        let need = min(&rows[k]) - hs[k];
        if need > 0 {
            hs[k] += need;
            let big = (0..hs.len()).max_by_key(|&j| hs[j]).unwrap_or(0);
            hs[big] -= need;
        }
    }
    let used: i32 = hs.iter().sum();
    if let Some(first) = hs.first_mut() {
        *first += avail - used;
    }
    let mut out = vec![];
    let (mut y, full) = (TOP, w - 2 * SIDE);
    for (r, rh) in rows.iter().zip(hs) {
        let n = r.len() as i32;
        let cw = (full - GAP * (n - 1)) / n;
        for (k, it) in r.iter().enumerate() {
            let x = SIDE + k as i32 * (cw + GAP);
            out.push((it.id.clone(), Rect { x, y, w: cw, h: rh }));
        }
        y += rh + GAP;
    }
    out
}

/// Draw activities at the given places, with what changed at the top and Ask below.
/// Returns the touchable regions (logical pixels).
pub fn surfaces(
    ui: &mut Ui,
    placed: &[(&Item, Rect)],
    cause: &str,
    hidden: usize,
    typed: &str,
) -> Vec<Hit> {
    let mut hits = vec![];
    let line = ui.fit(Size::Small, cause, ui.w - 2 * SIDE - 80);
    ui.text(Size::Small, SIDE + 6, 8, &line, DIM, 210);
    if hidden > 0 {
        let more = format!("{hidden} waiting");
        let mw = ui.width(Size::Small, &more);
        ui.text(Size::Small, ui.w - SIDE - 6 - mw, 8, &more, DIM, 170);
    }
    for (item, r) in placed {
        if r.h < 8 || r.w < 8 {
            continue;
        }
        let k = ui.s;
        ui.cv.clip = Some((r.x * k, r.y * k, r.w * k, r.h * k));
        surface(ui, item, *r, &mut hits);
        ui.cv.clip = None;
    }
    let (w, h) = (ui.w, ui.h);
    ask(ui, SIDE, h - BOTTOM / 2, w - 2 * SIDE, typed, &mut hits);
    hits
}

/// The whole phone screen without animation: lay out, then draw.
pub fn handheld(ui: &mut Ui, s: &Screen, typed: &str) -> Vec<Hit> {
    let places = layout(s, ui.w, ui.h);
    let all: Vec<&Item> = std::iter::once(&s.leader).chain(&s.rest).collect();
    let placed: Vec<(&Item, Rect)> = places
        .iter()
        .filter_map(|(id, r)| all.iter().find(|i| &i.id == id).map(|i| (*i, *r)))
        .collect();
    let hidden = all.len() - placed.len() + s.held as usize;
    surfaces(ui, &placed, &s.cause, hidden, typed)
}

/// A stable pseudo-random sequence from a task id, so its drawing is the same every frame.
struct Seed(u64);

impl Seed {
    fn new(id: &str) -> Self {
        Seed(id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
        }))
    }
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// How far along a deadline window is (0 at the start, 1 at the deadline).
fn progress(i: &Item) -> Option<f32> {
    let left = i.deadline_in?;
    (i.window > 0).then(|| 1.0 - (left as f32 / i.window as f32).clamp(0.0, 1.0))
}

/// One activity in its space: its own background and light, then its view at the level
/// of detail the space allows.
fn surface(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    ui.round(r.x, r.y, r.w, r.h, 18, 0x0d0f15, 235);
    ui.round(r.x, r.y, r.w, r.h, 18, i.light, 26);
    ui.glow(
        (r.x + r.w / 4) as f32,
        r.y as f32,
        r.w as f32 * 0.8,
        i.light,
        60,
    );
    hits.insert(
        0,
        Hit {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            input: format!("touch:{}", i.id),
        },
    );
    if r.h < 76 {
        return glance(ui, i, r, hits);
    }
    match i.form.as_str() {
        "trip" => trip(ui, i, r, hits),
        "media" => media(ui, i, r, hits),
        "product" => product(ui, i, r, hits),
        "social" => social(ui, i, r, hits),
        "audio" => audio(ui, i, r, hits),
        "message" => message(ui, i, r, hits),
        _ => text_view(ui, i, r, hits),
    }
}

/// A small space: one line with its light, what it is, the time left and one action.
fn glance(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let cy = r.y + r.h / 2;
    let x = r.x + 14;
    ui.arc(x as f32 + 3.0, cy as f32, 2.0, 4.0, 0.0, TAU, i.light, 255);
    let mut right = r.x + r.w - 14;
    if let Some(a) = i.actions.first().filter(|_| r.w > 220) {
        let aw = ui.width(Size::Body, a);
        right -= aw;
        link(ui, i, a, right, cy - ui.lh(Size::Body) / 2, hits);
        right -= 14;
    }
    let tail = match (i.deadline_in, i.lines.first()) {
        (Some(d), _) => countdown(d),
        (None, Some(l)) => l.clone(),
        _ => String::new(),
    };
    let tx = x + 16;
    let title_w = ui.width(Size::Body, &i.title).min(right - tx);
    let t = ui.fit(Size::Body, &i.title, title_w);
    let used = ui.text(Size::Body, tx, cy - ui.lh(Size::Body) / 2, &t, FG, 240);
    if !tail.is_empty() && tx + used + 30 < right {
        let tail = ui.fit(Size::Small, &tail, right - tx - used - 10);
        let soon = i.deadline_in.is_some_and(|d| d < 300);
        let ty = cy - ui.lh(Size::Small) / 2 + 1;
        ui.text(
            Size::Small,
            tx + used + 10,
            ty,
            &tail,
            if soon { AMBER } else { DIM },
            230,
        );
    }
}

fn link(ui: &mut Ui, i: &Item, a: &str, x: i32, y: i32, hits: &mut Vec<Hit>) -> i32 {
    let aw = ui.text(Size::Body, x, y, a, LINK, 255);
    hits.push(Hit {
        x: x - 6,
        y: y - 8,
        w: aw + 12,
        h: ui.lh(Size::Body) + 16,
        input: format!("act:{}:{a}", i.id),
    });
    aw
}

/// Actions at (x, y): the first as a light pill, the rest as links. Returns the height.
fn actions(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) -> i32 {
    let Some((first, more)) = i.actions.split_first() else {
        return 0;
    };
    let bh = 40;
    let bw = ui.width(Size::Body, first) + 36;
    ui.round(x, y, bw, bh, bh / 2, FG, 240);
    let ty = y + (bh - ui.lh(Size::Body)) / 2 + 1;
    ui.text(Size::Body, x + 18, ty, first, INK, 255);
    hits.push(Hit {
        x,
        y,
        w: bw,
        h: bh,
        input: format!("act:{}:{first}", i.id),
    });
    let mut lx = x + bw + 20;
    for a in more {
        if lx + ui.width(Size::Body, a) > x + w {
            break;
        }
        lx += link(ui, i, a, lx, ty, hits) + 20;
    }
    bh
}

/// Wrapped lines from (x, y) while they fit above `bottom`. Returns the y below them.
#[allow(clippy::too_many_arguments)]
fn lines(
    ui: &mut Ui,
    size: Size,
    text: &[String],
    x: i32,
    mut y: i32,
    w: i32,
    bottom: i32,
    c: u32,
    a: u32,
) -> i32 {
    let lh = ui.lh(size);
    for l in text {
        for part in ui.wrap(size, l, w) {
            if y + lh > bottom {
                return y;
            }
            ui.text(size, x, y, &part, c, a);
            y += lh;
        }
        y += 4;
    }
    y
}

fn deadline_bar(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32) -> i32 {
    let (Some(left), Some(p)) = (i.deadline_in, progress(i)) else {
        return 0;
    };
    let label = format!("{} left", countdown(left));
    let lw = ui.width(Size::Small, &label);
    ui.text(Size::Small, x + w - lw, y, &label, AMBER, 255);
    let by = y + ui.lh(Size::Small) + 2;
    let k = ui.s;
    ui.cv.round_rect(x * k, by * k, w * k, 3 * k, k, FG, 35);
    let done = ((w * k) as f32 * (1.0 - p)) as i32;
    ui.cv
        .round_rect(x * k, by * k, done.max(3 * k), 3 * k, k, AMBER, 255);
    ui.lh(Size::Small) + 8
}

/// Title sized to the space: large spaces get the large title.
fn title(ui: &mut Ui, i: &Item, r: Rect, x: i32, y: i32, w: i32) -> i32 {
    let size = if r.h > 300 { Size::Title } else { Size::Lead };
    let mut yy = y;
    for l in ui.wrap(size, &i.title, w).iter().take(2) {
        ui.text(size, x, yy, l, FG, 255);
        yy += ui.lh(size);
    }
    yy - y
}

/// Agendas, info and anything without a view of its own: its text, readable.
fn text_view(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let (x, w) = (r.x + 16, r.w - 32);
    let mut y = r.y + 14;
    y += title(ui, i, r, x, y, w) + 6;
    let has_acts = !i.actions.is_empty() && r.h > 150;
    let reserve = if has_acts { 58 } else { 10 } + if i.deadline_in.is_some() { 26 } else { 0 };
    let size = if r.h > 320 { Size::Lead } else { Size::Body };
    y = lines(ui, size, &i.lines, x, y, w, r.y + r.h - reserve, FG, 215);
    let mut by = (y + 6).max(r.y + r.h - reserve);
    if i.deadline_in.is_some() {
        by += deadline_bar(ui, i, x, by, w);
    }
    if has_acts {
        actions(ui, i, x, by + 4, w, hits);
    }
}

/// A trip: its map fills the space, the car on its route, with time left and actions.
fn trip(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let mut s = Seed::new(&i.id);
    let (x0, y0, w, h) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    for k in 0..7 {
        let y = y0 + h * (k as f32 + s.next()) / 7.0;
        let tilt = (s.next() - 0.5) * h * 0.2;
        ui.line(x0, y, x0 + w, y + tilt, 1.0 + s.next() * 3.0, FG, 14);
    }
    for k in 0..5 {
        let x = x0 + w * (k as f32 + s.next()) / 5.0;
        let tilt = (s.next() - 0.5) * w * 0.2;
        ui.line(x, y0, x + tilt, y0 + h, 1.0 + s.next() * 3.0, FG, 14);
    }
    let bend = s.next();
    let pts: Vec<(f32, f32)> = (0..=30)
        .map(|k| {
            let p = k as f32 / 30.0;
            let x = x0 + w * (0.55 + 0.4 * p) + (p * TAU).sin() * w * 0.06 * (0.5 + bend);
            let y = y0 + h * (0.95 - 0.85 * p) + (p * TAU * 0.5).sin() * h * 0.06;
            (x, y)
        })
        .collect();
    ui.curve(&pts, 3.0, ROUTE, 120);
    let at = pts[((progress(i).unwrap_or(0.1) * 30.0) as usize).min(30)];
    ui.glow(at.0, at.1, 30.0, ROUTE, 90);
    ui.arc(at.0, at.1, 5.0, 10.0, 0.0, TAU, FG, 250);
    let end = pts[30];
    ui.arc(end.0, end.1, 6.0, 2.0, 0.0, TAU, ROUTE, 220);

    let (x, tw) = (r.x + 16, r.w / 2);
    let mut y = r.y + 14;
    if let Some(left) = i.deadline_in {
        let (num, unit) = if left >= 60 {
            (left.div_ceil(60).to_string(), "min")
        } else {
            (left.to_string(), "s")
        };
        let big = if r.h > 260 { Size::Huge } else { Size::Title };
        let nw = ui.text(big, x, y, &num, FG, 255);
        let uy = y + ui.lh(big) - ui.lh(Size::Body) - 8;
        ui.text(Size::Body, x + nw + 4, uy, unit, FG, 210);
        y += ui.lh(big);
    }
    let t = ui.wrap(Size::Body, &i.title, tw);
    for l in t.iter().take(2) {
        ui.text(Size::Body, x, y, l, FG, 245);
        y += ui.lh(Size::Body);
    }
    y = lines(
        ui,
        Size::Small,
        &i.lines,
        x,
        y + 2,
        tw,
        r.y + r.h - 50,
        DIM,
        240,
    );
    let _ = y;
    if r.h > 150 {
        let mut lx = x;
        let ly = r.y + r.h - 14 - ui.lh(Size::Body);
        for a in &i.actions {
            lx += link(ui, i, a, lx, ly, hits) + 20;
        }
    }
}

/// Media: its frame fills the space, with how far it has played and a play mark.
fn media(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    // A big space centres the frame's play ring; a small one keeps it to the right.
    let roomy = r.h >= 180;
    let (cx, cy) = if roomy {
        ((r.x + r.w / 2) as f32, (r.y + r.h * 2 / 5) as f32)
    } else {
        ((r.x + r.w - 34) as f32, (r.y + 40) as f32)
    };
    let rad = if roomy {
        (r.h.min(r.w) as f32 * 0.22).max(18.0)
    } else {
        16.0
    };
    ui.glow(cx, cy, rad * 4.0, i.light, 140);
    ui.arc(cx, cy, rad, 2.0, 0.0, TAU, FG, 70);
    let played = progress(i).unwrap_or(0.52);
    ui.arc(cx, cy, rad, 4.0, 0.0, TAU * played, i.light, 255);
    let k = rad * 0.38;
    ui.triangle(
        [(cx - k * 0.7, cy - k), (cx - k * 0.7, cy + k), (cx + k, cy)],
        FG,
        240,
    );
    let x = r.x + 16;
    let mut y = r.y + r.h - 16 - ui.lh(Size::Small) - ui.lh(Size::Lead) - 10;
    let t = ui.fit(Size::Lead, &i.title, r.w - 32);
    ui.text(Size::Lead, x, y, &t, FG, 255);
    y += ui.lh(Size::Lead);
    if let Some(l) = i.lines.first() {
        let l = ui.fit(Size::Small, l, r.w - 32);
        ui.text(Size::Small, x, y, &l, FG, 200);
    }
    let by = r.y + r.h - 10;
    let k = ui.s;
    let bw = r.w - 32;
    ui.cv.round_rect(x * k, by * k, bw * k, 3 * k, k, FG, 50);
    let done = ((bw * k) as f32 * played) as i32;
    ui.cv
        .round_rect(x * k, by * k, done, 3 * k, k, i.light, 255);
    if let Some(a) = i.actions.first().filter(|_| roomy) {
        let aw = ui.width(Size::Body, a);
        link(ui, i, a, r.x + r.w - 16 - aw, r.y + 14, hits);
    }
}

/// A product: what it is, its price large, the facts, the time to decide, and Buy.
fn product(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let (x, w) = (r.x + 16, r.w - 32);
    let mut facts = i.lines.clone();
    let mut price = None;
    if let Some(first) = facts.first_mut()
        && let Some((p, more)) = first.split_once(" · ")
        && p.chars().any(|c| c.is_ascii_digit())
    {
        price = Some(p.to_string());
        *first = more.to_string();
    }
    let mut y = r.y + 14;
    y += title(ui, i, r, x, y, w);
    if let Some(p) = &price {
        let size = if r.h > 260 { Size::Huge } else { Size::Title };
        ui.glow(
            (x + 50) as f32,
            (y + ui.lh(size) / 2) as f32,
            90.0,
            i.light,
            80,
        );
        ui.text(size, x - 2, y, p, FG, 255);
        y += ui.lh(size);
    }
    let reserve = 58 + if i.deadline_in.is_some() { 26 } else { 0 };
    y = lines(
        ui,
        Size::Body,
        &facts,
        x,
        y + 4,
        w,
        r.y + r.h - reserve,
        FG,
        210,
    );
    let mut by = (y + 4).max(r.y + r.h - reserve);
    if i.deadline_in.is_some() {
        by += deadline_bar(ui, i, x, by, w);
    }
    actions(ui, i, x, by + 4, w, hits);
}

/// A feed: its newest posts, each with its author's light.
fn social(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let (x, w) = (r.x + 16, r.w - 32);
    let mut y = r.y + 14;
    y += title(ui, i, r, x, y, w) + 8;
    let lh = ui.lh(Size::Body);
    for (n, post) in i.lines.iter().enumerate() {
        if y + lh + 10 > r.y + r.h - 12 {
            break;
        }
        let mut s = Seed::new(post);
        let hue = [0xff7ab8, 0x5aa9ff, 0xffcf5a, 0x5affc8, 0x9b7bff][(s.next() * 5.0) as usize % 5];
        let cy = (y + lh / 2) as f32;
        ui.arc(x as f32 + 12.0, cy, 6.0, 12.0, 0.0, TAU, hue, 230);
        let name_end = post.find(' ').unwrap_or(post.len());
        let t = ui.fit(Size::Body, post, w - 34);
        ui.text(
            Size::Body,
            x + 32,
            y,
            &t,
            FG,
            if n == 0 { 245 } else { 205 },
        );
        let _ = name_end;
        y += lh + 12;
    }
    if let Some(a) = i.actions.first() {
        let aw = ui.width(Size::Body, a);
        link(ui, i, a, r.x + r.w - 16 - aw, r.y + 14, hits);
    }
}

/// Audio: a player line with a level meter.
fn audio(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = r.x + 16;
    let y = r.y + 16;
    for (k, f) in [0.5f32, 1.0, 0.7, 0.35, 0.8].iter().enumerate() {
        let bh = (28.0 * f) as i32;
        ui.round(x + k as i32 * 6, y + 28 - bh, 3, bh.max(3), 1, i.light, 230);
    }
    let tx = x + 44;
    let size = if r.w > 260 { Size::Lead } else { Size::Body };
    let t = ui.fit(size, &i.title, r.w - 76);
    ui.text(size, tx, y, &t, FG, 245);
    lines(
        ui,
        Size::Small,
        &i.lines,
        tx,
        y + ui.lh(size),
        r.w - 76,
        r.y + r.h - 8,
        DIM,
        230,
    );
    let _ = hits;
}

/// A message: the words in a bubble, and its replies ready to send.
fn message(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let (x, w) = (r.x + 16, r.w - 32);
    let lh = ui.lh(Size::Body);
    let words = ui.wrap(Size::Body, &i.title, w - 28);
    let bh = (words.len().min(3) as i32) * lh + 20;
    ui.round(x, r.y + 14, w, bh, 16, FG, 22);
    let mut y = r.y + 24;
    for l in words.iter().take(3) {
        ui.text(Size::Body, x + 14, y, l, FG, 245);
        y += lh;
    }
    y = r.y + 14 + bh + 10;
    y = lines(ui, Size::Small, &i.lines, x, y, w, r.y + r.h - 40, DIM, 230);
    let ly = (y + 6).min(r.y + r.h - 12 - lh);
    let mut lx = x;
    for a in &i.actions {
        if lx + ui.width(Size::Body, a) > x + w {
            break;
        }
        lx += link(ui, i, a, lx, ly, hits) + 20;
    }
}

/// Ask: a lit orb at the lower right; what is being typed shows beside it.
fn ask(ui: &mut Ui, x: i32, cy: i32, w: i32, typed: &str, hits: &mut Vec<Hit>) {
    let cx = (x + w) as f32 - ORB;
    ui.glow(cx, cy as f32, ORB * 2.2, 0x9fd0ff, 90);
    ui.arc(cx, cy as f32, ORB / 2.0, ORB, 0.0, TAU, 0xdcebff, 245);
    ui.glow(
        cx - ORB * 0.3,
        cy as f32 - ORB * 0.35,
        ORB * 0.6,
        0xffffff,
        200,
    );
    let lh = ui.lh(Size::Body);
    let tw = w - 2 * ORB as i32 - 16;
    if typed.is_empty() {
        ui.text(
            Size::Body,
            x + 8,
            cy - lh / 2,
            "Ask or say something",
            DIM,
            150,
        );
    } else {
        ui.round(x, cy - lh / 2 - 10, tw, lh + 20, (lh + 20) / 2, FG, 26);
        let t = ui.fit(Size::Body, &format!("{typed}|"), tw - 32);
        ui.text(Size::Body, x + 16, cy - lh / 2, &t, FG, 255);
    }
    hits.push(Hit {
        x,
        y: cy - BOTTOM / 2 + 4,
        w,
        h: BOTTOM - 8,
        input: ASK.into(),
    });
}
