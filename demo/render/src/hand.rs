//! Phone and tablet screens. One composition per moment, laid out from what each task is
//! (its `form`), never from a fixed template: a trip runs along the top over a map of its
//! route, the leader takes the middle with a visual made for its kind, the rest follow as
//! plain text further back, audio sits on a single line at the bottom, and Ask is a lit
//! orb. Nothing here is a picture prepared in advance: shapes are drawn from the task's
//! own data (its id, light and deadline) every time.

use crate::font::Size;
use crate::ui::Ui;
use crate::{AMBER, ASK, DIM, FG, Hit, countdown};
use fabric_link::{Item, Screen};
use std::f32::consts::TAU;

/// Text links (actions that are not the main one).
const LINK: u32 = 0x8cc4ff;
/// The route on the map.
const ROUTE: u32 = 0x9fc8ff;
/// Dark text on a light pill.
const INK: u32 = 0x111318;
const ORB: f32 = 24.0;

pub fn handheld(ui: &mut Ui, scr: &Screen, typed: &str) -> Vec<Hit> {
    let mut hits = vec![];
    let pad = (ui.w / 14).max(16);
    let w = ui.w - 2 * pad;
    let l = &scr.leader;
    let trip = std::iter::once(l)
        .chain(&scr.rest)
        .find(|i| i.form == "trip" && i.leads_on.is_empty());
    let audio = scr.rest.iter().find(|i| i.form == "audio");
    let is = |i: &Item, o: Option<&Item>| o.is_some_and(|o| o.id == i.id);
    let rest: Vec<&Item> = scr
        .rest
        .iter()
        .filter(|i| !is(i, trip) && !is(i, audio))
        .collect();

    if let Some(t) = trip {
        map(ui, t);
    }
    let mut y = pad;
    if let Some(t) = trip.filter(|t| t.id != l.id) {
        y = trip_strip(ui, t, pad, y, w, &mut hits) + 14;
    }
    if !scr.cause.is_empty() {
        let c = ui.fit(Size::Small, &scr.cause, w);
        ui.text(Size::Small, pad, y, &c, DIM, 200);
        y += ui.lh(Size::Small) + 10;
    }
    y = hero(ui, l, pad, y, w, &mut hits);

    // The bottom: Ask's orb on the right, audio and anything held on the left.
    let orb_y = ui.h - pad - ORB as i32;
    let mut bottom = orb_y - ORB as i32 - 8;
    ask(
        ui,
        pad,
        orb_y,
        w,
        typed,
        audio.is_none() && scr.held == 0,
        &mut hits,
    );
    if let Some(a) = audio {
        audio_line(ui, a, pad, orb_y - 9, w - 2 * ORB as i32 - 12, &mut hits);
    }
    if scr.held > 0 {
        let at = if audio.is_some() {
            bottom - 4
        } else {
            orb_y - 8
        };
        let note = format!("{} held until a break", scr.held);
        ui.text(Size::Small, pad, at, &note, DIM, 170);
        bottom = at - 12;
    }

    y += 26;
    for i in rest {
        let h = block_height(ui, i, w);
        if y + h > bottom {
            break;
        }
        block(ui, i, pad, y, w, &mut hits);
        y += h + 18;
    }
    hits
}

/// A stable pseudo-random sequence from a task id, so its map looks the same every frame.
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

/// Faint streets and the trip's route across the whole screen, with where the trip is now.
fn map(ui: &mut Ui, t: &Item) {
    let mut r = Seed::new(&t.id);
    let (w, h) = (ui.w as f32, ui.h as f32);
    for k in 0..9 {
        let y = h * (k as f32 + r.next()) / 9.0;
        let tilt = (r.next() - 0.5) * h * 0.12;
        ui.line(-10.0, y, w + 10.0, y + tilt, 1.0 + r.next() * 2.0, FG, 9);
    }
    for k in 0..6 {
        let x = w * (k as f32 + r.next()) / 6.0;
        let tilt = (r.next() - 0.5) * w * 0.25;
        ui.line(x, -10.0, x + tilt, h + 10.0, 1.0 + r.next() * 2.0, FG, 9);
    }
    // The route: a gentle S from the lower left to the upper right.
    let (bend1, bend2) = (r.next(), r.next());
    let pts: Vec<(f32, f32)> = (0..=40)
        .map(|i| {
            let p = i as f32 / 40.0;
            let x = w * (0.1 + 0.8 * p) + (p * TAU).sin() * w * (0.1 + 0.2 * bend1);
            let y = h * (1.02 - 1.04 * p) + (p * TAU * 0.5).sin() * h * 0.08 * bend2;
            (x, y)
        })
        .collect();
    ui.curve(&pts, 1.6, ROUTE, 38);
    let done = match t.deadline_in {
        Some(left) if t.window > 0 => 1.0 - (left as f32 / t.window as f32).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let (x, y) = pts[((done * 40.0) as usize).min(40)];
    ui.glow(x, y, 26.0, ROUTE, 70);
    ui.arc(x, y, 4.0, 8.0, 0.0, TAU, FG, 230);
}

/// The trip along the top: minutes left large, what and where beside it, its actions as
/// links. Returns the y below it.
fn trip_strip(ui: &mut Ui, t: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) -> i32 {
    let mut tx = x;
    if let Some(left) = t.deadline_in {
        let (num, unit) = if left >= 60 {
            (left.div_ceil(60).to_string(), "min")
        } else {
            (left.to_string(), "s")
        };
        tx += ui.text(Size::Title, x, y, &num, FG, 255) + 3;
        let unit_y = y + ui.lh(Size::Title) - ui.lh(Size::Body) - 6;
        tx += ui.text(Size::Body, tx, unit_y, unit, FG, 200) + 18;
    }
    let tw = x + w - tx;
    let mut ty = y + 4;
    let title = ui.fit(Size::Body, &t.title, tw);
    ui.text(Size::Body, tx, ty, &title, FG, 235);
    ty += ui.lh(Size::Body);
    for line in t.lines.iter().take(2) {
        let line = ui.fit(Size::Small, line, tw);
        ui.text(Size::Small, tx, ty, &line, DIM, 230);
        ty += ui.lh(Size::Small);
    }
    let mut bottom = ty.max(y + ui.lh(Size::Title));
    hits.push(Hit {
        x,
        y,
        w,
        h: bottom - y,
        input: format!("touch:{}", t.id),
    });
    if !t.actions.is_empty() {
        bottom += 8;
        links(ui, t, &t.actions, x, bottom, w, hits);
        bottom += ui.lh(Size::Body);
    }
    bottom
}

/// Actions as a row of text links. Returns the x after the last one.
fn links(
    ui: &mut Ui,
    t: &Item,
    acts: &[String],
    x: i32,
    y: i32,
    w: i32,
    hits: &mut Vec<Hit>,
) -> i32 {
    let mut lx = x;
    let lh = ui.lh(Size::Body);
    for a in acts {
        let aw = ui.width(Size::Body, a);
        if lx + aw > x + w {
            break;
        }
        ui.text(Size::Body, lx, y, a, LINK, 255);
        hits.push(Hit {
            x: lx - 6,
            y: y - 8,
            w: aw + 12,
            h: lh + 16,
            input: format!("act:{}:{a}", t.id),
        });
        lx += aw + 22;
    }
    lx
}

/// The leader: a visual made for its kind, then its title, facts, deadline and actions.
/// Returns the y below it.
fn hero(ui: &mut Ui, l: &Item, x: i32, mut y: i32, w: i32, hits: &mut Vec<Hit>) -> i32 {
    let top = y;
    // A product leads with its price, large; the rest of that line stays as a fact.
    let mut lines = l.lines.clone();
    let mut price = None;
    if l.form == "product"
        && let Some(first) = lines.first_mut()
        && let Some((p, more)) = first.split_once(" · ")
        && p.chars().any(|c| c.is_ascii_digit())
    {
        price = Some(p.to_string());
        *first = more.to_string();
    }
    let art = match (l.form.as_str(), &price) {
        ("media", _) => ui.h * 22 / 100,
        (_, Some(_)) => ui.lh(Size::Huge) + 8,
        _ => 0,
    };
    if l.form == "media" {
        let (cx, cy) = ((x + w / 2) as f32, (y + art / 2) as f32);
        ui.glow(cx, cy, art as f32 * 1.1, l.light, 120);
        play_ring(ui, l, cx, cy, art as f32 * 0.36);
        y += art + 14;
    } else {
        ui.glow(
            (x + w / 4) as f32,
            (y + 40) as f32,
            w as f32 * 0.9,
            l.light,
            70,
        );
        y += 8;
    }
    let tf = Size::Title;
    for line in ui.wrap(tf, &l.title, w).iter().take(3) {
        ui.text(tf, x, y, line, FG, 255);
        y += ui.lh(tf);
    }
    if let Some(p) = &price {
        ui.glow((x + 40) as f32, (y + art / 2) as f32, 90.0, l.light, 90);
        ui.text(Size::Huge, x - 2, y, p, FG, 255);
        y += art;
    }
    y += 6;
    // Agendas and messages are read, so their lines are larger and kept whole.
    let reading = l.form == "agenda" || l.form == "message";
    let lf = if reading { Size::Lead } else { Size::Body };
    for line in &lines {
        for part in ui
            .wrap(lf, line, w)
            .iter()
            .take(if reading { 3 } else { 2 })
        {
            ui.text(lf, x, y, part, FG, if reading { 235 } else { 205 });
            y += ui.lh(lf);
        }
        y += if reading { 8 } else { 2 };
    }
    hits.push(Hit {
        x,
        y: top,
        w,
        h: y - top,
        input: format!("touch:{}", l.id),
    });
    if let Some(left) = l.deadline_in {
        y += 10;
        let frac = if l.window == 0 {
            1.0
        } else {
            (left as f32 / l.window as f32).clamp(0.0, 1.0)
        };
        let label = format!("{} left", countdown(left));
        let lw = ui.width(Size::Small, &label);
        ui.text(Size::Small, x + w - lw, y, &label, AMBER, 255);
        y += ui.lh(Size::Small) + 2;
        // In device pixels, so the bar visibly drains every second even on a small screen.
        let k = ui.s;
        ui.cv.round_rect(x * k, y * k, w * k, 3 * k, k, FG, 35);
        let done = ((w * k) as f32 * frac) as i32;
        ui.cv
            .round_rect(x * k, y * k, done.max(3 * k), 3 * k, k, AMBER, 255);
        y += 6;
    }
    if let Some((first, more)) = l.actions.split_first() {
        y += 14;
        let bw = ui.width(Size::Body, first) + 40;
        let bh = 42;
        ui.round(x, y, bw, bh, bh / 2, FG, 240);
        let ty = y + (bh - ui.lh(Size::Body)) / 2 + 1;
        ui.text(Size::Body, x + 20, ty, first, INK, 255);
        hits.push(Hit {
            x,
            y,
            w: bw,
            h: bh,
            input: format!("act:{}:{first}", l.id),
        });
        links(ui, l, more, x + bw + 22, ty, w - bw - 22, hits);
        y += bh;
    }
    y
}

/// A media item: a ring with how far it has played and a play mark.
fn play_ring(ui: &mut Ui, l: &Item, cx: f32, cy: f32, r: f32) {
    ui.arc(cx, cy, r, 2.0, 0.0, TAU, FG, 60);
    let played = match l.deadline_in {
        Some(left) if l.window > 0 => 1.0 - (left as f32 / l.window as f32).clamp(0.0, 1.0),
        _ => 0.5,
    };
    ui.arc(cx, cy, r, 4.0, 0.0, TAU * played.max(0.02), l.light, 255);
    let k = r * 0.32;
    ui.triangle(
        [(cx - k * 0.7, cy - k), (cx - k * 0.7, cy + k), (cx + k, cy)],
        FG,
        240,
    );
}

fn block_height(ui: &Ui, i: &Item, w: i32) -> i32 {
    let tf = if i.depth <= 1 { Size::Lead } else { Size::Body };
    let line = if i.lines.is_empty() && i.actions.is_empty() {
        0
    } else {
        ui.lh(Size::Small)
    };
    let _ = w;
    ui.lh(tf) + line
}

/// A task further back: plain text, dimmer the deeper it sits, with a touch of its light.
/// Messages show their first reply as a link, so it can be answered without opening it.
fn block(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) {
    let tf = if i.depth <= 1 { Size::Lead } else { Size::Body };
    let alpha = 235u32.saturating_sub(i.depth as u32 * 30).max(110);
    let th = ui.lh(tf);
    ui.glow(x as f32 + 3.0, (y + th / 2) as f32, 10.0, i.light, alpha);
    ui.arc(
        x as f32 + 3.0,
        (y + th / 2) as f32,
        1.5,
        3.0,
        0.0,
        TAU,
        i.light,
        255,
    );
    let tx = x + 16;
    let tw = w - 16;
    let mut tail = String::new();
    if let Some(left) = i.deadline_in {
        tail = format!("  {}", countdown(left));
    }
    let tail_w = ui.width(Size::Small, &tail);
    let title = ui.fit(tf, &i.title, tw - tail_w);
    let used = ui.text(tf, tx, y, &title, FG, alpha);
    if !tail.is_empty() {
        let soon = i.deadline_in.is_some_and(|d| d < 600);
        let ty = y + th - ui.lh(Size::Small) - 3;
        ui.text(
            Size::Small,
            tx + used,
            ty,
            &tail,
            if soon { AMBER } else { DIM },
            alpha,
        );
    }
    let mut h = th;
    let mut sub = i.lines.first().cloned().unwrap_or_default();
    if !i.leads_on.is_empty() {
        sub = format!("On your {}", i.leads_on);
    }
    if !sub.is_empty() || !i.actions.is_empty() {
        let mut sx = tx;
        let reply = (i.form == "message").then(|| i.actions.first()).flatten();
        let room = tw - reply.map_or(0, |r| ui.width(Size::Body, r) + 16);
        if !sub.is_empty() {
            let sub = ui.fit(Size::Small, &sub, room);
            sx += ui.text(Size::Small, sx, y + th, &sub, DIM, alpha) + 12;
        }
        if let Some(r) = reply {
            links(
                ui,
                i,
                std::slice::from_ref(r),
                sx,
                y + th - 2,
                x + w - sx,
                hits,
            );
        }
        h += ui.lh(Size::Small);
    }
    hits.insert(
        0,
        Hit {
            x,
            y: y - 6,
            w,
            h: h + 12,
            input: format!("touch:{}", i.id),
        },
    );
}

/// Audio: one quiet line with a small level meter.
fn audio_line(ui: &mut Ui, a: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) {
    let lh = ui.lh(Size::Small);
    for (k, f) in [0.5f32, 1.0, 0.7, 0.35].iter().enumerate() {
        let bh = ((lh as f32 - 4.0) * f) as i32;
        let bx = x + k as i32 * 4;
        ui.round(bx, y + lh - 2 - bh, 2, bh.max(2), 1, a.light, 220);
    }
    let mut text = a.title.clone();
    if let Some(l) = a.lines.first() {
        text = format!("{text} · {l}");
    }
    let text = ui.fit(Size::Small, &text, w - 24);
    ui.text(Size::Small, x + 24, y, &text, DIM, 220);
    hits.push(Hit {
        x,
        y: y - 8,
        w,
        h: lh + 16,
        input: format!("touch:{}", a.id),
    });
}

/// Ask: a lit orb at the lower right. What is being typed shows beside it.
fn ask(ui: &mut Ui, x: i32, cy: i32, w: i32, typed: &str, hint: bool, hits: &mut Vec<Hit>) {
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
    if !typed.is_empty() {
        ui.round(x, cy - lh / 2 - 10, tw, lh + 20, (lh + 20) / 2, FG, 26);
        let t = ui.fit(Size::Body, &format!("{typed}|"), tw - 32);
        ui.text(Size::Body, x + 16, cy - lh / 2, &t, FG, 255);
    } else if hint {
        ui.text(Size::Body, x, cy - lh / 2, "Ask or say something", DIM, 160);
    }
    hits.push(Hit {
        x: (cx - ORB * 1.4) as i32,
        y: cy - (ORB * 1.4) as i32,
        w: (ORB * 2.8) as i32,
        h: (ORB * 2.8) as i32,
        input: ASK.into(),
    });
    if hint || !typed.is_empty() {
        hits.push(Hit {
            x,
            y: cy - lh,
            w: tw,
            h: 2 * lh,
            input: ASK.into(),
        });
    }
}
