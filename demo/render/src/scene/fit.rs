//! Fitting an activity's pieces into any place, the same way for every activity, screen
//! and device.
//!
//! An activity is a list of pieces in the order that matters: its app, its one telling
//! figure, what it is, a note linking it to the leader, how its time runs, its facts, a
//! voice wave, its picture and its actions. A place is filled by trying type scales from
//! the largest down. Every scale mixes sizes (a large light figure, a middle title, small
//! facts), so even a small place says several things at once. The largest scale at which
//! the essentials fit wins; the other pieces join in their order while they fit whole, and
//! what room is left goes to the picture, or as air between the groups of words. A piece
//! that does not fit is left out, never cut mid-word.
//!
//! [`need`] measures with the same rules, so the layout gives each activity the room its
//! content needs instead of guessing.

use super::*;
use crate::font::face;

/// One type scale: the sizes of the figure, the title and the facts, and how much of each
/// it may show.
struct Scale {
    figure: Size,
    title: Size,
    fact: Size,
    title_rows: usize,
    facts: usize,
}

/// From the largest down. Never as large as the leader's own words, so the activity in
/// focus stays the largest thing on the screen.
const SCALES: [Scale; 4] = [
    Scale {
        figure: Size::Title,
        title: Size::Lead,
        fact: Size::Body,
        title_rows: 3,
        facts: 4,
    },
    Scale {
        figure: Size::Title,
        title: Size::Lead,
        fact: Size::Small,
        title_rows: 2,
        facts: 3,
    },
    Scale {
        figure: Size::Lead,
        title: Size::Body,
        fact: Size::Small,
        title_rows: 2,
        facts: 2,
    },
    Scale {
        figure: Size::Lead,
        title: Size::Body,
        fact: Size::Small,
        title_rows: 2,
        facts: 1,
    },
];

/// The least height a picture is worth showing at.
const PIC_MIN: i32 = 56;
/// Air between groups of words, at most, when a place has room to spare.
const AIR_MAX: i32 = 28;

/// What is drawn, in order, with its rows of text already wrapped.
#[derive(Debug)]
enum Part {
    Kicker,
    Figure(String, String, Size),
    Title(Vec<String>, Size),
    Note(Vec<String>),
    Time,
    Facts(Vec<String>, Size),
    Voice,
    Actions(Vec<Vec<String>>),
}

/// How close words come to a shape's edge.
const EDGE_PAD: i32 = 18;

/// How an activity fills a place: its parts, the words' width and where its picture goes.
pub(super) struct Plan {
    parts: Vec<Part>,
    /// Width of the words, and the picture beside them (its side) or above them.
    text_w: i32,
    pic: Option<Rect>,
    /// Extra air between parts.
    air: i32,
}

fn lh(s: Size) -> i32 {
    face(s).line_height()
}

fn wrap(s: Size, t: &str, w: i32) -> Vec<String> {
    face(s).wrap(t, w.max(1))
}

fn width(s: Size, t: &str) -> i32 {
    face(s).width(t)
}

fn height(p: &Part) -> i32 {
    match p {
        Part::Kicker => lh(Size::Small) + 4,
        Part::Figure(_, _, s) => lh(*s) - 4,
        Part::Title(rows, s) => rows.len() as i32 * lh(*s) + 2,
        Part::Note(rows) => rows.len() as i32 * lh(Size::Small) + 2,
        Part::Time => lh(Size::Small) + 6,
        Part::Facts(rows, s) => rows.len() as i32 * lh(*s) + 3,
        Part::Voice => 20,
        Part::Actions(rows) => rows.len() as i32 * (lh(Size::Body) + 8),
    }
}

/// The actions laid out in rows across `w`, a new row when the next does not fit.
fn action_rows(i: &Item, w: i32) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = vec![];
    let mut at = w;
    for a in &i.actions {
        let aw = width(Size::Body, a) + 22;
        if at + aw > w || rows.is_empty() {
            rows.push(vec![]);
            at = 0;
        }
        rows.last_mut().unwrap().push(a.clone());
        at += aw;
    }
    rows
}

/// The parts of `i` at scale `s` in a `w`-wide column with `room` height, or None when its
/// essentials (app, what it is, its actions) do not fit whole at this scale.
fn parts_at(i: &Item, s: &Scale, w: i32, room: i32) -> Option<Vec<Part>> {
    let all = pieces(i);
    let wants = |p: &str| all.contains(&p);
    let title = wrap(s.title, &i.title, w);
    if title.len() > s.title_rows {
        return None;
    }
    let mut must = vec![Part::Kicker, Part::Title(title, s.title)];
    let actions = if wants("actions") && !i.actions.is_empty() {
        let rows = action_rows(i, w);
        (rows.len() <= 2).then_some(Part::Actions(rows))
    } else {
        None
    };
    let mut used: i32 = must.iter().map(height).sum::<i32>() + actions.as_ref().map_or(0, height);
    if used > room {
        return None;
    }
    // Optional parts, in the order that matters, each whole or not at all.
    let mut extra: Vec<Part> = vec![];
    let add = |p: Part, used: &mut i32, extra: &mut Vec<Part>| {
        let h = height(&p);
        if *used + h <= room {
            *used += h;
            extra.push(p);
        }
    };
    if let Some((fig, unit)) = figure(i)
        && width(s.figure, &fig) + 6 + width(Size::Small, &unit) <= w
    {
        add(Part::Figure(fig, unit, s.figure), &mut used, &mut extra);
    }
    if !i.note.is_empty() {
        let rows = wrap(Size::Small, &i.note, w);
        if rows.len() <= 2 {
            add(Part::Note(rows), &mut used, &mut extra);
        }
    }
    if i.deadline_in.is_some() {
        add(Part::Time, &mut used, &mut extra);
    }
    if wants("facts") || wants("faces") {
        let (price, facts) = price(i);
        let mut rows = vec![];
        for f in price.into_iter().chain(facts).take(s.facts) {
            let r = wrap(s.fact, &f, w);
            let h = r.len() as i32 * lh(s.fact);
            if used + h + 3 > room {
                break;
            }
            used += h;
            rows.extend(r);
        }
        if !rows.is_empty() {
            extra.push(Part::Facts(rows, s.fact));
            used += 3;
        }
    }
    if wants("voice") {
        add(Part::Voice, &mut used, &mut extra);
    }
    // Order as read: app, figure, title, note, time, facts, voice, actions.
    let fig = extra
        .iter()
        .position(|p| matches!(p, Part::Figure(..)))
        .map(|k| extra.remove(k));
    let mut out = vec![must.remove(0)];
    out.extend(fig);
    out.append(&mut must);
    out.append(&mut extra);
    out.extend(actions);
    Some(out)
}

/// How `i` fills a `w` x `h` place, in logical pixels.
pub(super) fn plan(i: &Item, w: i32, h: i32) -> Plan {
    let pic = visual_piece(i).is_some();
    // A wide place puts the picture beside the words; a narrow one above them.
    let side = pic && w >= 260;
    let pic_w = if side {
        (w * 2 / 5).min(h - 8).max(PIC_MIN)
    } else {
        0
    };
    let text_w = w - if side { pic_w + 14 } else { 0 };
    let room_for = |top_pic: i32| h - 4 - top_pic;
    let top_min = if pic && !side { PIC_MIN + 8 } else { 0 };
    // Words come first: a picture above them is left out sooner than what they say.
    let chosen = [top_min, 0].into_iter().find_map(|above| {
        SCALES
            .iter()
            .find_map(|s| parts_at(i, s, text_w, room_for(above)))
    });
    // Nothing fits whole: the smallest scale with its title cut to its rows.
    let parts = chosen.unwrap_or_else(|| {
        let s = &SCALES[3];
        let mut t = wrap(s.title, &i.title, text_w);
        t.truncate(1);
        vec![Part::Kicker, Part::Title(t, s.title)]
    });
    let used: i32 = parts.iter().map(height).sum();
    let spare = (h - 4 - used).max(0);
    let pic = if !pic {
        None
    } else if side {
        Some(Rect {
            x: w - pic_w,
            y: (h - pic_w) / 2,
            w: pic_w,
            h: pic_w,
        })
    } else if spare >= PIC_MIN {
        // The picture takes the room the words leave: the place is filled.
        let ph = spare - 8;
        Some(Rect {
            x: 0,
            y: 0,
            w: text_w,
            h: ph,
        })
    } else {
        None
    };
    let left = spare - pic.filter(|_| !side).map_or(0, |p| p.h + 8);
    let gaps = (parts.len() as i32 - 1).max(1);
    let air = (left / gaps).clamp(0, AIR_MAX);
    Plan {
        parts,
        text_w,
        pic,
        air,
    }
}

/// The height `i`'s essentials alone need (its app, what it is, its answers) at the
/// smallest scale in a `w`-wide place: less than this and it cannot be shown.
pub(super) fn least(i: &Item, w: i32) -> i32 {
    // An activity with a picture of its own shows it, if only small, when there is room:
    // it is what makes it recognisable at a glance.
    let picture = if visual_piece(i).is_some() {
        PIC_MIN + 8
    } else {
        0
    };
    least_words(i, w) + picture
}

/// The same without its picture: the least it can be shown at all.
pub(super) fn least_words(i: &Item, w: i32) -> i32 {
    let tw = (w - 2 * SIDE).max(80);
    let s = &SCALES[SCALES.len() - 1];
    // The place's own margins: what `plan` and the drawing keep clear above and below.
    let margins = 8;
    margins
        + parts_at(i, s, tw, i32::MAX / 2).map_or(lh(s.title) * 3, |parts| {
            parts
                .iter()
                .filter(|p| matches!(p, Part::Kicker | Part::Title(..) | Part::Actions(..)))
                .map(height)
                .sum()
        })
}

/// Draw `i` in place `r` as `p` plans it. The words are inset from the screen's edges.
pub(super) fn draw(ui: &mut Ui, i: &Item, r: Rect, p: &Plan, x: i32, hits: &mut Vec<Hit>) {
    // Inside a shape the words gather round its middle, so the block sits where the shape
    // is fullest rather than at the top of a box.
    let total: i32 = p.parts.iter().map(|q| height(q) + p.air).sum::<i32>()
        + p.pic
            .filter(|v| v.y == 0 && v.x == 0)
            .map_or(0, |v| v.h + 8);
    let top = match ui.edge.as_ref() {
        Some(e) => {
            let cy = e.centre().1 as i32;
            (cy - total / 2).clamp(r.y, (r.y + r.h - total).max(r.y))
        }
        None => r.y,
    };
    let mut y = top + 2;
    if let Some(v) = p.pic {
        let mut vr = Rect {
            x: x + v.x,
            y: top + v.y,
            ..v
        };
        if v.x == 0 {
            vr.x = ui.line_x(x, vr.y, vr.w, vr.h, EDGE_PAD);
        }
        let (cx, cy) = ((vr.x + vr.w / 2) as f32, (vr.y + vr.h / 2) as f32);
        // Its own light spills round the picture, past the place, so it shows no edge.
        ui.glow(
            cx,
            cy,
            vr.w.max(vr.h) as f32 * 1.3,
            i.light,
            130 + i.heat as u32,
        );
        if let Some(piece) = visual_piece(i) {
            piece_visual(ui, i, piece, vr);
        }
        if v.x == 0 && v.y == 0 {
            y += vr.h + 8;
        }
    }
    let w = p.text_w;
    let strong = 225 + i.heat as u32 * 30 / 100;
    // Each line sits in the middle of the shape at its own height, so the words take the
    // outline of their shape: a slanted border slants the text, a round one rounds it.
    for part in &p.parts {
        match part {
            Part::Kicker => {
                let mut k = kicker(i);
                if ui.width(Size::Small, &k) > w - 22 {
                    k = if i.app.is_empty() { &i.form } else { &i.app }.to_lowercase();
                }
                let kw = (ui.width(Size::Small, &k) + 22).min(w);
                let lx = ui.line_x(x, y, kw, ui.lh(Size::Small), EDGE_PAD);
                app_line_text(ui, i, lx, y, kw, &k);
            }
            Part::Figure(fig, unit, s) => {
                let fw = ui.width(*s, fig) + 6 + ui.width(Size::Small, unit);
                let lx = ui.line_x(x, y, fw, ui.lh(*s), EDGE_PAD);
                let nw = ui.text(*s, lx, y, fig, FG, 250);
                let uy = y + ui.lh(*s) - ui.lh(Size::Small) - 8;
                ui.text(Size::Small, lx + nw + 6, uy, unit, ink(i.light), 240);
            }
            Part::Title(rows, s) => rows_in(ui, rows, *s, x, y, FG, strong),
            Part::Note(rows) => rows_in(ui, rows, Size::Small, x, y, NOTE, 200),
            Part::Time => {
                let tw = w.min(220);
                let lx = ui.line_x(x, y, tw, 14, EDGE_PAD);
                time_line(ui, i, lx, y + 2, tw);
            }
            Part::Facts(rows, s) => rows_in(ui, rows, *s, x, y, DIM, 195),
            Part::Voice => {
                let lx = ui.line_x(x, y, w.min(90), 14, EDGE_PAD);
                waves(ui, i, lx, y + 2, w.min(90), 14)
            }
            Part::Actions(rows) => {
                let mut ay = y + 4;
                for row in rows {
                    let rw: i32 = row
                        .iter()
                        .map(|a| ui.width(Size::Body, a) + 22)
                        .sum::<i32>()
                        - 22;
                    let mut lx = ui.line_x(x, ay, rw, ui.lh(Size::Body), EDGE_PAD);
                    for a in row {
                        lx += link(ui, i, a, lx, ay, hits) + 22;
                    }
                    ay += ui.lh(Size::Body) + 8;
                }
            }
        }
        y += height(part) + p.air;
    }
}

/// Lines of words, each in the middle of the shape at its own height.
fn rows_in(ui: &mut Ui, rows: &[String], s: Size, x: i32, y: i32, c: u32, a: u32) {
    let mut ty = y;
    for t in rows {
        let tw = ui.width(s, t);
        let lx = ui.line_x(x, ty, tw, ui.lh(s), EDGE_PAD);
        ui.text(s, lx, ty, t, c, a);
        ty += ui.lh(s);
    }
}

/// How much of a `w` x `h` place `i`'s plan fills, from 0 to 1.
#[cfg(test)]
pub(super) fn filled(i: &Item, w: i32, h: i32) -> f32 {
    let p = plan(i, w, h);
    let words: i32 =
        p.parts.iter().map(height).sum::<i32>() + p.air * (p.parts.len() as i32 - 1).max(0);
    let pic = p
        .pic
        .map_or(0, |v| if v.x == 0 && w > v.w { 0 } else { v.h + 8 });
    let side = p.pic.filter(|v| v.x > 0).map_or(0, |v| v.h);
    ((words + pic).max(side) as f32 / h as f32).min(1.0)
}

/// Whether every word of `i`'s plan in a `w`-wide place is drawn whole.
#[cfg(test)]
pub(super) fn whole(i: &Item, w: i32, h: i32) -> bool {
    let p = plan(i, w, h);
    p.parts.iter().all(|part| match part {
        Part::Title(rows, s) | Part::Facts(rows, s) => rows
            .iter()
            .all(|r| !r.ends_with('…') && width(*s, r) <= p.text_w),
        Part::Note(rows) => rows.iter().all(|r| !r.ends_with('…')),
        _ => true,
    })
}
