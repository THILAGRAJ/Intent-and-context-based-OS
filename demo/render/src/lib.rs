//! Fabric demo renderer: turns a composed [`Screen`] into pixels for one kind of device.
//! The same code draws on the phone, laptop, TV and in the developer simulator.

pub mod canvas;
pub mod font;

use canvas::Canvas;
use fabric_link::{Item, Screen};
use font::{Size, face};

pub const FG: u32 = 0xeef0f6;
pub const DIM: u32 = 0x8a90a2;
pub const AMBER: u32 = 0xffb84d;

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

/// Draw the whole screen; `typed` is what the person is typing into Ask.
/// Returns the touchable regions.
pub fn draw(cv: &mut Canvas, kind: &str, s: &Screen, typed: &str) -> Vec<Hit> {
    cv.backdrop(s.leader.light);
    match kind {
        "watch" => watch(cv, s),
        "tv" => tv(cv, s),
        _ => handheld(cv, s, typed),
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
                input: a.clone(),
            });
            px += tw + 8;
        }
        y += 40;
    }
    y
}

/// One line for an item further back: dimmer and smaller the deeper it sits.
fn rest_line(cv: &mut Canvas, i: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) -> i32 {
    let f = face(if i.depth <= 2 {
        Size::Body
    } else {
        Size::Small
    });
    let alpha = 230u32.saturating_sub(i.depth as u32 * 35).max(90);
    let mut text = i.title.clone();
    if let Some(left) = i.deadline_in {
        text += &format!(" · {}", countdown(left));
    }
    if !i.leads_on.is_empty() {
        text += &format!("  on your {}", i.leads_on);
    }
    f.draw(cv, x, y, &f.fit(&text, w), FG, alpha);
    let h = f.line_height() + 8;
    hits.push(Hit {
        x,
        y: y - 4,
        w,
        h,
        input: format!("touch:{}", i.id),
    });
    h
}

fn handheld(cv: &mut Canvas, s: &Screen, typed: &str) -> Vec<Hit> {
    let mut hits = vec![];
    let pad = (cv.w / 14).max(16);
    let w = cv.w - 2 * pad;
    let sf = face(Size::Small);
    sf.draw(cv, pad, pad, &sf.fit(&s.cause, w), DIM, 255);
    leader_block(cv, &s.leader, pad, cv.h / 7, w, Size::Title, &mut hits);

    // The rest sits above the ask bar at the bottom, nearest first from the top of that band.
    let ask_y = cv.h - pad - 44;
    let bf = face(Size::Body);
    let rows = s.rest.len() as i32 + i32::from(s.held > 0);
    let mut y = ask_y - 16 - rows * (bf.line_height() + 8);
    for i in &s.rest {
        y += rest_line(cv, i, pad, y, w, &mut hits);
    }
    if s.held > 0 {
        sf.draw(
            cv,
            pad,
            y + 4,
            &format!("{} held until a break", s.held),
            DIM,
            200,
        );
    }
    cv.round_rect(pad, ask_y, w, 44, 22, FG, 20);
    let (ask, color) = if typed.is_empty() {
        ("Ask or say something".to_string(), DIM)
    } else {
        (format!("{typed}|"), FG)
    };
    let shown = bf.fit(&ask, w - 36);
    bf.draw(cv, pad + 18, ask_y + 11, &shown, color, 255);
    hits
}

fn tv(cv: &mut Canvas, s: &Screen) -> Vec<Hit> {
    let mut hits = vec![];
    let pad = cv.w / 20;
    let sf = face(Size::Small);
    sf.draw(cv, pad, pad, &s.cause, DIM, 255);
    leader_block(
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
        y += rest_line(cv, i, x, y, cv.w - x - pad, &mut hits);
    }
    hits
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
