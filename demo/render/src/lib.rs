//! Fabric demo renderer: turns a composed [`Screen`] into pixels for one kind of device.
//! The same code draws on the phone, laptop, TV and in the developer simulator.

pub mod canvas;
pub mod font;
pub mod image;
pub mod scene;
pub mod shape;
pub mod ui;

use canvas::Canvas;
use fabric_link::{Item, Screen};
use font::{Size, face};

pub const FG: u32 = 0xeef0f6;
pub const DIM: u32 = 0x8a90a2;
pub const AMBER: u32 = 0xffb84d;

/// The input of the Ask bar's hit: the device opens its keyboard, nothing goes to the hub.
pub const ASK: &str = "ask";

/// A touchable region and the input it sends to the hub.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub input: String,
}

impl Hit {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// The logical screen size the renderer lays out for, per device kind.
pub fn logical_size(kind: &str) -> (i32, i32) {
    match kind {
        "watch" => (240, 240),
        "tv" => (1280, 720),
        "tablet" => (820, 615),
        "laptop" => (1100, 690),
        _ => (390, 780),
    }
}

pub fn countdown(secs: u32) -> String {
    if secs >= 60 {
        format!("{} min", secs.div_ceil(60))
    } else {
        format!("{secs} s")
    }
}

/// Whether a kind of device shows several activities sharing its screen (phones and
/// tablets), laid out by `scene::layout` and animated by the device between moments.
pub fn shares_screen(kind: &str) -> bool {
    !matches!(kind, "watch" | "tv" | "laptop")
}

/// Draw the whole screen; `typed` is what the person is typing into Ask.
/// Returns the touchable regions.
pub fn draw(cv: &mut Canvas, kind: &str, s: &Screen, typed: &str) -> Vec<Hit> {
    draw_at(cv, kind, 1, s, typed)
}

/// Like [`draw`] on a canvas with `scale` device pixels per logical pixel (phones and
/// tablets; the other kinds draw at 1). Touch regions are in logical pixels.
pub fn draw_at(cv: &mut Canvas, kind: &str, scale: i32, s: &Screen, typed: &str) -> Vec<Hit> {
    cv.backdrop(s.leader.light);
    match kind {
        "watch" => watch(cv, s),
        "tv" => tv(cv, s),
        "laptop" => wide(cv, s, typed),
        _ => scene::handheld(&mut ui::Ui::new(cv, scale), s, typed),
    }
}

/// The leader sits forward on a frosted pane lit by its own task light; returns the y
/// below it. The block is laid out once on an empty canvas to measure it.
#[allow(clippy::too_many_arguments)]
fn leader_pane(
    cv: &mut Canvas,
    l: &Item,
    x: i32,
    y: i32,
    w: i32,
    title: Size,
    hits: &mut Vec<Hit>,
) -> i32 {
    let pad = 18;
    let bottom = leader_block(&mut Canvas::new(0, 0), l, x, y, w, title, &mut vec![]);
    let (px, py, pw, ph) = (x - pad, y - pad, w + 2 * pad, bottom - y + 2 * pad);
    cv.glow(
        (px + pw / 3) as f32,
        (py + ph / 2) as f32,
        pw as f32 * 0.7,
        l.light,
        70,
    );
    cv.round_rect(px, py, pw, ph, 22, FG, 16);
    // A thin line of the task's light along the top edge, inside the rounded corners.
    cv.round_rect(px + 22, py, pw - 44, 2, 1, l.light, 150);
    leader_block(cv, l, x, y, w, title, hits)
}

/// Height of one pane further back (see `rest_pane`).
fn rest_height(i: &Item) -> i32 {
    face(rest_size(i)).line_height() + 18
}

fn rest_size(i: &Item) -> Size {
    if i.depth <= 2 {
        Size::Body
    } else {
        Size::Small
    }
}

/// Leader title, lines, action pills and deadline bar, from (x, y) within `w`.
/// Returns the y below the block.
fn leader_block(
    cv: &mut Canvas,
    l: &Item,
    x: i32,
    mut y: i32,
    w: i32,
    title: Size,
    hits: &mut Vec<Hit>,
) -> i32 {
    let (tf, bf) = (face(title), face(Size::Body));
    for line in tf.wrap(&l.title, w).iter().take(2) {
        tf.draw(cv, x, y, line, FG, 255);
        y += tf.line_height();
    }
    hits.push(Hit {
        x,
        y: y - tf.line_height(),
        w,
        h: tf.line_height(),
        input: format!("touch:{}", l.id),
    });
    y += 6;
    for line in &l.lines {
        bf.draw(cv, x, y, &bf.fit(line, w), FG, 215);
        y += bf.line_height();
    }
    if let Some(left) = l.deadline_in {
        y += 8;
        let frac = if l.window == 0 {
            1.0
        } else {
            (left as f32 / l.window as f32).clamp(0.0, 1.0)
        };
        cv.round_rect(x, y, w, 4, 2, FG, 40);
        cv.round_rect(x, y, ((w as f32 * frac) as i32).max(4), 4, 2, AMBER, 255);
        let label = countdown(left);
        let sf = face(Size::Small);
        sf.draw(cv, x + w - sf.width(&label), y + 8, &label, AMBER, 255);
        y += 8 + sf.line_height();
    }
    if !l.actions.is_empty() {
        y += 10;
        let mut px = x;
        for a in &l.actions {
            let tw = bf.width(a) + 32;
            if px + tw > x + w {
                break;
            }
            cv.round_rect(px, y, tw, 40, 20, FG, 36);
            bf.draw(
                cv,
                px + 16,
                y + (40 - bf.ascent - bf.descent) / 2,
                a,
                FG,
                255,
            );
            hits.push(Hit {
                x: px,
                y,
                w: tw,
                h: 40,
                input: format!("act:{}:{a}", l.id),
            });
            px += tw + 8;
        }
        y += 40;
    }
    y
}

/// One pane further back: narrower, dimmer and smaller the deeper it sits, with a dot of
/// its own task light. Items that lead on another device say where. Returns its height
/// plus the gap below it.
fn rest_pane(cv: &mut Canvas, i: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) -> i32 {
    let f = face(rest_size(i));
    let inset = i32::from(i.depth.saturating_sub(1).min(4)) * 6;
    let (x, w, h) = (x + inset, w - 2 * inset, rest_height(i));
    let alpha = 230u32.saturating_sub(i.depth as u32 * 35).max(90);
    let elsewhere = !i.leads_on.is_empty();
    cv.round_rect(x, y, w, h, h / 2, FG, if elsewhere { 6 } else { 12 });
    cv.glow((x + 18) as f32, (y + h / 2) as f32, 12.0, i.light, alpha);
    cv.round_rect(x + 15, y + h / 2 - 3, 6, 6, 3, i.light, alpha);
    let mut text = i.title.clone();
    if let Some(left) = i.deadline_in {
        text += &format!(" · {}", countdown(left));
    }
    if elsewhere {
        text += &format!("  on your {}", i.leads_on);
    }
    let ty = y + (h - f.ascent - f.descent) / 2;
    f.draw(cv, x + 34, ty, &f.fit(&text, w - 48), FG, alpha);
    hits.push(Hit {
        x,
        y,
        w,
        h,
        input: format!("touch:{}", i.id),
    });
    h + 8
}

fn tv(cv: &mut Canvas, s: &Screen) -> Vec<Hit> {
    let mut hits = vec![];
    let pad = cv.w / 20;
    let sf = face(Size::Small);
    sf.draw(cv, pad, pad, &s.cause, DIM, 255);
    leader_pane(
        cv,
        &s.leader,
        pad,
        cv.h / 2,
        cv.w * 3 / 5,
        Size::Huge,
        &mut hits,
    );
    let (x, mut y) = (cv.w * 7 / 10, pad);
    for i in &s.rest {
        y += rest_pane(cv, i, x, y, cv.w - x - pad, &mut hits);
    }
    hits
}

/// Laptop: the leader on the left, everything further back in a column on the right, Ask
/// along the bottom of the leader's side.
fn wide(cv: &mut Canvas, s: &Screen, typed: &str) -> Vec<Hit> {
    let mut hits = vec![];
    let pad = cv.w / 22;
    let lw = cv.w * 11 / 20;
    let sf = face(Size::Small);
    sf.draw(cv, pad, pad, &sf.fit(&s.cause, lw), DIM, 255);
    leader_pane(cv, &s.leader, pad, cv.h / 5, lw, Size::Title, &mut hits);
    let (x, mut y) = (pad + lw + pad * 2, cv.h / 5 - 18);
    let rw = cv.w - x - pad;
    for i in &s.rest {
        y += rest_pane(cv, i, x, y, rw, &mut hits);
    }
    if s.held > 0 {
        let note = format!("{} held until a break", s.held);
        sf.draw(cv, x, y + 4, &note, DIM, 200);
    }
    ask_bar(cv, pad, cv.h - pad - 44, lw, typed, &mut hits);
    hits
}

/// The device's own setup prompt, shown only before it has a hub (pairing): a few lines
/// of instructions and the Ask bar to type into. Never used for the moment's content,
/// which only ever comes from the hub.
pub fn prompt(cv: &mut Canvas, lines: &[String], typed: &str) -> Vec<Hit> {
    prompt_at(cv, 1, lines, typed)
}

/// Like [`prompt`] at `scale` device pixels per logical pixel.
pub fn prompt_at(cv: &mut Canvas, scale: i32, lines: &[String], typed: &str) -> Vec<Hit> {
    cv.backdrop(0x5aa9ff);
    let mut ui = ui::Ui::new(cv, scale);
    let mut hits = vec![];
    let pad = (ui.w / 14).max(16);
    let w = ui.w - 2 * pad;
    let mut y = ui.h / 5;
    for (i, l) in lines.iter().enumerate() {
        let (f, c) = if i == 0 {
            (Size::Title, FG)
        } else {
            (Size::Body, DIM)
        };
        // Setup text must be read in full on a narrow phone, so it wraps instead of being cut.
        for part in ui.wrap(f, l, w) {
            ui.text(f, pad, y, &part, c, 255);
            y += ui.lh(f) + 2;
        }
        y += 8;
    }
    let ay = ui.h - pad - 44;
    hits.push(Hit {
        x: pad,
        y: ay,
        w,
        h: 44,
        input: ASK.into(),
    });
    ui.round(pad, ay, w, 44, 22, FG, 20);
    let (ask, color) = if typed.is_empty() {
        ("Tap here to type".to_string(), DIM)
    } else {
        (format!("{typed}|"), FG)
    };
    let t = ui.fit(Size::Body, &ask, w - 36);
    let ty = ay + (44 - ui.lh(Size::Body)) / 2;
    ui.text(Size::Body, pad + 18, ty, &t, color, 255);
    hits
}

fn ask_bar(cv: &mut Canvas, x: i32, y: i32, w: i32, typed: &str, hits: &mut Vec<Hit>) {
    hits.push(Hit {
        x,
        y,
        w,
        h: 44,
        input: ASK.into(),
    });
    let bf = face(Size::Body);
    cv.round_rect(x, y, w, 44, 22, FG, 20);
    let (ask, color) = if typed.is_empty() {
        ("Ask or say something".to_string(), DIM)
    } else {
        (format!("{typed}|"), FG)
    };
    bf.draw(cv, x + 18, y + 11, &bf.fit(&ask, w - 36), color, 255);
}

fn watch(cv: &mut Canvas, s: &Screen) -> Vec<Hit> {
    use std::f32::consts::TAU;
    let (cx, cy) = (cv.w as f32 / 2.0, cv.h as f32 / 2.0);
    let r = cv.w.min(cv.h) as f32 / 2.0 - 6.0;
    let l = &s.leader;
    if let Some(left) = l.deadline_in {
        let frac = if l.window == 0 {
            1.0
        } else {
            (left as f32 / l.window as f32).clamp(0.0, 1.0)
        };
        cv.arc(cx, cy, r, 6.0, 0.0, TAU, FG, 30);
        cv.arc(cx, cy, r, 6.0, 0.0, TAU * frac, AMBER, 255);
    }
    let (bf, sf) = (face(Size::Body), face(Size::Small));
    let w = cv.w * 7 / 10;
    let center = |cv: &mut Canvas, f: &font::Face, y: i32, t: &str, c: u32| {
        let t = f.fit(t, w);
        f.draw(cv, (cv.w - f.width(&t)) / 2, y, &t, c, 255);
    };
    let mut y = cv.h / 3;
    center(cv, bf, y, &l.title, FG);
    y += bf.line_height();
    if let Some(left) = l.deadline_in {
        center(cv, bf, y, &countdown(left), AMBER);
        y += bf.line_height();
    }
    if let Some(line) = l.lines.first() {
        center(cv, sf, y, line, FG);
    }
    if let Some(next) = s.rest.first() {
        center(cv, sf, cv.h * 3 / 4, &next.title, DIM);
    }
    cv.circle_mask();
    vec![Hit {
        x: 0,
        y: 0,
        w: cv.w,
        h: cv.h,
        input: format!("touch:{}", l.id),
    }]
}

#[cfg(test)]
mod tests;
