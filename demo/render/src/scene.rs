//! Phone and tablet screens as one scene, redrawn each moment from pieces of many apps.
//!
//! The hub decides everything about a moment: which activities show, the level each holds
//! (`Item::role`: lead, large, small, ambient), which of its app's pieces it brings
//! (`Item::pieces`: an arrival time, a map, a photo, a price, a button), how urgent it is
//! now (`Item::heat`) and the lines that link them (`Item::note`). This module only paints
//! that decision as one picture. The leading activity's own visual (its map, its video,
//! its product) is the scene's background; every other activity's pieces float on it in a
//! place of their own: a corner, beside the leader's visual, a side of the screen, or
//! sharing a band with another. Nothing is a card, a box or a row of a list, and no two
//! activities are drawn from one template: each draws only the pieces it brought, so a
//! smaller activity shows fewer pieces, not a smaller box.
//!
//! [`layout`] places each activity; the device animates between layouts, so activities
//! grow, shrink, hand over the background and leave smoothly. [`paint`] draws the scene
//! at given places. Urgency is drawn in place (glow, warmth, weight), so the layout stays
//! still while it rises. Costly effects follow `Ui::effects`, so a slow device keeps the
//! same scene with less glow.

use crate::font::Size;
use crate::ui::Ui;
use crate::{AMBER, ASK, DIM, FG, Hit, countdown};
use fabric_link::{Item, Role, Screen};
use std::f32::consts::TAU;

/// The scene's base: a deep navy, lifted so the leader's light can fill it.
pub const BASE: u32 = 0x131824;
const LINK: u32 = 0x8cc4ff;
const NOTE: u32 = 0x9fb8d8;
const ROUTE: u32 = 0x9fc8ff;
const ORB: f32 = 34.0;
/// Space above the scene (what changed) and below it (Ask).
const TOP: i32 = 14;
const BOTTOM: i32 = 56;
/// Text inset from the screen's edges.
const SIDE: i32 = 22;
/// Text inset from an edge shared with another activity.
const INSIDE: i32 = 10;
const AMBIENT_H: i32 = 26;
/// The least height the leader keeps.
const STAGE_MIN: i32 = 240;
/// The least room an activity beside or under the leader needs to say anything.
const ARM_MIN_W: i32 = 140;
const ARM_MIN_H: i32 = 88;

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

    /// The same place just past the side of a `w`-wide screen nearest to it: where an
    /// activity slides in from or out to.
    pub fn offscreen(&self, w: i32) -> Rect {
        let x = if self.x + self.w / 2 < w / 2 {
            -self.w
        } else {
            w
        };
        Rect { x, ..*self }
    }
}

/// The level an item holds here. Items from an older hub carry no levels: the first leads
/// and the rest are small.
fn role(i: &Item, stage: &str) -> Role {
    if i.id == stage {
        Role::Lead
    } else {
        match Role::of(i.role) {
            Role::Lead => Role::Large,
            r => r,
        }
    }
}

/// The pieces an item brings: the hub's choice, or for an older hub the usual few.
fn pieces(i: &Item) -> Vec<&str> {
    if !i.pieces.is_empty() {
        return i.pieces.iter().map(String::as_str).collect();
    }
    let mut v = vec!["title", "facts", "actions"];
    if !i.image.is_empty() {
        v.insert(0, "picture");
    }
    v
}

/// The visual piece an item brings, if any: a picture, a video frame, a map or faces.
fn visual_piece(i: &Item) -> Option<&str> {
    pieces(i)
        .into_iter()
        .find(|p| matches!(*p, "picture" | "video" | "map" | "faces"))
}

/// The activity whose visual fills the background: the shown one the hub made the lead,
/// or else the one with the largest share.
fn stage_of(s: &Screen) -> &Item {
    let all = || std::iter::once(&s.leader).chain(&s.rest);
    all()
        .find(|i| i.share > 0 && Role::of(i.role) == Role::Lead)
        .or_else(|| all().filter(|i| i.share > 0).max_by_key(|i| i.share))
        .unwrap_or(&s.leader)
}

fn shown(s: &Screen) -> Vec<&Item> {
    let mut v: Vec<&Item> = std::iter::once(&s.leader)
        .chain(&s.rest)
        .filter(|i| i.share > 0)
        .collect();
    if v.is_empty() {
        v.push(&s.leader);
    }
    v
}

/// Whether an activity shows as a glance at the top of the scene: something on its way
/// or on a clock (a ride, an order), small enough not to lead, as the sample designs put
/// "14 min" and "Shoes in your bag" above everything else.
fn glance(i: &Item, stage: &str) -> bool {
    i.id != stage
        && i.near != stage
        && matches!(i.form.as_str(), "trip" | "product")
        && i.deadline_in.is_some()
        && matches!(role(i, stage), Role::Small | Role::Large)
}

/// About how tall the leader's words and pieces are at width `w`, so its place fits them
/// with no empty middle. An estimate from the text's length; drawing fits it exactly.
fn need(i: &Item, w: i32) -> i32 {
    let tw = (w - 2 * SIDE).max(80);
    // Rows a text takes at about `cw` pixels a character.
    let rows = |t: &str, cw: i32| t.chars().count() as i32 * cw / tw + 1;
    let mut h = 26 + 24;
    h += match i.form.as_str() {
        "product" => 170 + rows(&i.title, 22).min(2) * 48 + 34 + 2 * 22 + 30 + 56,
        "trip" => 64 + 30 + 34 + i.lines.len() as i32 * 22 + 70,
        "media" => 260 + 48 + 40 + 40,
        _ => {
            rows(&i.title, 22).min(3) * 48
                + 10
                + i.lines.iter().map(|l| rows(l, 13) * 34 + 3).sum::<i32>()
                + 56
                + if i.deadline_in.is_some() { 30 } else { 0 }
        }
    };
    if !i.note.is_empty() {
        h += 22;
    }
    h
}

/// Split `r` among `items`, side by side when `across`, else one above another: each keeps room for its words, and
/// the rest goes in proportion to share, so a more important activity is larger.
fn split(r: Rect, items: &[&Item], across: bool) -> Vec<(String, Rect)> {
    let (mut at, len) = if across { (r.x, r.w) } else { (r.y, r.h) };
    let least = if across { ARM_MIN_W } else { ARM_MIN_H };
    let n = items.len() as i32;
    let spare = (len - least * n).max(0);
    // The first, more important, weighs double: the second is clearly larger than the
    // third, never the same size.
    let weight = |k: usize, i: &Item| i.share.max(1) as i32 * if k == 0 { 2 } else { 1 };
    let total: i32 = items
        .iter()
        .enumerate()
        .map(|(k, i)| weight(k, i))
        .sum::<i32>()
        .max(1);
    let end = at + len;
    let mut out = vec![];
    for (k, i) in items.iter().enumerate() {
        let size = if k + 1 == items.len() {
            end - at
        } else if spare == 0 {
            len / n
        } else {
            least + spare * weight(k, i) / total
        };
        let p = if across {
            Rect {
                x: at,
                w: size,
                ..r
            }
        } else {
            Rect {
                y: at,
                h: size,
                ..r
            }
        };
        out.push((i.id.clone(), p));
        at += size;
    }
    out
}

/// Place every shown activity on a `w` x `h` scene from the situation, never in a column:
/// - the leader takes room in proportion to how much it matters against the others shown,
///   at least half the scene, its visual lighting the whole room;
/// - the others share what it leaves: beside it, the one it is about and anything on a
///   clock; under it, the rest side by side; each sized by its own share;
/// - a leader whose visual wants the width (a picture, a video, a route) keeps it when
///   few others are shown, and they sit side by side beneath it;
/// - background audio and the Ask orb run along the bottom edge.
///
/// As shares change, the leader grows and the others give way at their shared edges, so
/// a rising activity grows in place and only the activities a change concerns move.
/// Nothing has a frame: activities are told apart by their own light, their app's name
/// and the space between them.
pub fn layout(s: &Screen, w: i32, h: i32) -> Vec<(String, Rect)> {
    let stage = stage_of(s);
    let st = stage.id.as_str();
    let items = shown(s);
    let level = |i: &Item| role(i, st);
    let mut others: Vec<&Item> = items
        .iter()
        .copied()
        .filter(|i| i.id != st && level(i) != Role::Ambient)
        .collect();
    // What the leader is about comes first, then a question waiting for an answer, then
    // the hub's order.
    others.sort_by_key(|i| (i.near != st, i.form != "confirm"));
    let bottom = h - BOTTOM;
    let room = Rect {
        x: 0,
        y: TOP,
        w,
        h: bottom - TOP,
    };
    let mut out = vec![];
    if others.is_empty() {
        out.push((stage.id.clone(), room));
    } else {
        // The leader's part of the room, from its share against the others shown.
        let total: u32 = std::iter::once(stage)
            .chain(others.iter().copied())
            .map(|i| i.share.max(1) as u32)
            .sum();
        let part = (stage.share.max(1) as f32 / total as f32).clamp(0.5, 0.82);
        let wants_width = matches!(stage.form.as_str(), "product" | "media" | "trip");
        // Beside the leader: what it is about and what runs on a clock, never all of them.
        // Beside the leader: one activity, what it is about or else the first, and only
        // when it leaves others to sit under it, so the side never becomes a column.
        let beside_n = usize::from(!(wants_width && others.len() <= 2) && others.len() > 1);
        let fw = if beside_n == 0 {
            1.0
        } else {
            part.sqrt().clamp(0.55, 0.62)
        };
        let lead_w = ((w as f32 * fw) as i32).min(w - if beside_n > 0 { ARM_MIN_W } else { 0 });
        // Under it, side by side, only as many as keep their words whole.
        let fit = (w / ARM_MIN_W).clamp(1, 3) as usize;
        let under: Vec<&Item> = others[beside_n..]
            .iter()
            .copied()
            .take(fit.min(2))
            .collect();
        let mut lead_h = if under.is_empty() {
            room.h
        } else {
            // Only the room its content needs, up to what its share allows: a leader never
            // keeps empty space the others could use.
            // It stays the largest: more than half the height over a single other, and
            // over two sharing the width, enough to stay larger than either.
            let by_share = (room.h as f32 * part / fw) as i32;
            let least = if under.len() == 1 {
                room.h / 2 + 1
            } else {
                room.h * 2 / 5
            };
            need(stage, lead_w)
                .min(by_share)
                .max(least)
                .clamp(STAGE_MIN, room.h - ARM_MIN_H)
        };
        let mut under = under;
        if room.h - lead_h < ARM_MIN_H {
            under.clear();
            lead_h = room.h;
        }
        out.push((
            stage.id.clone(),
            Rect {
                x: 0,
                y: TOP,
                w: lead_w,
                h: lead_h,
            },
        ));
        if beside_n > 0 {
            let side = Rect {
                x: lead_w,
                y: TOP,
                w: w - lead_w,
                h: lead_h,
            };
            out.extend(split(side, &others[..beside_n], false));
        }
        if !under.is_empty() {
            let low = Rect {
                x: 0,
                y: TOP + lead_h,
                w,
                h: room.h - lead_h,
            };
            // Under the leader they always sit side by side, never one under another.
            out.extend(split(low, &under, true));
        }
    }
    for a in items
        .iter()
        .filter(|i| i.id != st && level(i) == Role::Ambient)
    {
        out.push((
            a.id.clone(),
            Rect {
                x: 0,
                y: bottom + (BOTTOM - AMBIENT_H) / 2,
                // Room is left beside the orb for how many more are waiting.
                w: w - 2 * ORB as i32 - SIDE - 110,
                h: AMBIENT_H,
            },
        ));
    }
    out
}

/// Draw the scene with activities at the given places: the leader's visual behind
/// everything, the other activities' pieces on it, what changed at the top and Ask below.
/// `stage` is the activity whose visual fills the background, `why` says what last
/// changed, and `hidden` counts the
/// activities not shown. Returns the touchable
/// regions.
pub fn paint(
    ui: &mut Ui,
    placed: &[(&Item, Rect)],
    stage: Option<&Item>,
    why: &str,
    hidden: usize,
    typed: &str,
) -> Vec<Hit> {
    let mut hits = vec![];
    ui.cv.px.fill(BASE);
    let stage_rect = stage.and_then(|st| placed.iter().find(|(i, _)| i.id == st.id).map(|p| p.1));
    if let (Some(st), Some(r)) = (stage, stage_rect) {
        let full = ui.h * 3 / 5;
        backdrop(ui, st, r, full);
    }
    let st = stage.map_or("", |s| s.id.as_str());
    // A trip on screen keeps its streets faintly under the whole scene, leading or not.
    if let Some((trip, _)) = placed.iter().find(|(i, _)| i.form == "trip" && i.id != st) {
        let (w, h) = (ui.w as f32, ui.h as f32);
        streets(ui, trip, 0.0, 0.0, w, h, 10);
        // Its route runs faintly across the scene, from the bottom to where it is going.
        let r = Rect {
            x: 0,
            y: 0,
            w: ui.w,
            h: ui.h,
        };
        faint_route(ui, trip, r);
    }
    // Each other activity lights its own part of the scene in its app's colour, its light
    // flowing into its neighbours' with no edge, so different apps read as different
    // places on one screen.
    for (item, r) in placed {
        if item.id == st || role(item, st) == Role::Ambient || r.w < 6 || r.h < 6 {
            continue;
        }
        let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
        let reach = r.w.max(r.h) as f32 * 0.75;
        ui.glow(cx, cy, reach, item.light, 95);
        ui.glow(cx, (r.y + 18) as f32, reach * 0.45, item.light, 60);
    }
    for (item, r) in placed {
        if r.h < 6 || r.w < 6 {
            continue;
        }
        let level = role(item, st);
        if item.heat > 0 && !matches!(level, Role::Lead | Role::Ambient) {
            // Urgency glows in place, soft and unclipped, so it never shows an edge.
            let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
            let a = 20 + item.heat as u32 * 70 / 100;
            ui.glow(cx, cy, r.h as f32 * 1.1, warm(item.light, item.heat), a);
        }
        let k = ui.s;
        ui.cv.clip = Some((r.x * k, r.y * k, r.w * k, r.h * k));
        hits.insert(0, touch(item, *r));
        // The leader is in focus; the others are drawn quieter, a smaller one more so.
        ui.focus = match level {
            Role::Lead => 255,
            Role::Large => 225,
            _ => 205,
        };
        match level {
            Role::Lead => {
                // What is in focus says which app it is and why it is in focus now.
                let mut head = kicker(item);
                if explains(item, why) {
                    head = format!("{head} · {why}");
                }
                app_line_text(ui, item, SIDE, r.y + 6, r.w - 2 * SIDE, &head);
                let words = Rect {
                    y: r.y + 26,
                    h: r.h - 26,
                    ..*r
                };
                stage_words(ui, item, words, &mut hits)
            }
            _ if item.near == st && !st.is_empty() && r.w > 300 => near(ui, item, *r, &mut hits),
            Role::Ambient => ambient(ui, item, *r),
            _ if glance(item, st) => {
                // A glance names its app too, with the app's mark.
                let left = if r.x <= 0 { SIDE } else { INSIDE };
                app_line(ui, item, r.x + left, r.y + 6, r.w - left - INSIDE);
                let words = Rect {
                    y: r.y + 24,
                    h: r.h - 24,
                    ..*r
                };
                glance_words(ui, item, words, &mut hits)
            }
            level => block(ui, item, *r, level, &mut hits),
        }
        ui.cv.clip = None;
        ui.focus = 255;
    }
    if hidden > 0 && typed.is_empty() {
        // Nothing goes missing silently: what is not shown is counted, quietly.
        let more = format!("{hidden} more waiting");
        let mw = ui.width(Size::Small, &more);
        let y = ui.h - BOTTOM / 2 - ui.lh(Size::Small) / 2;
        let x = ui.w - SIDE - 2 * ORB as i32 - 8 - mw;
        ui.text(Size::Small, x, y, &more, DIM, 200);
    }
    ask(ui, typed, &mut hits);
    hits
}

/// The whole screen without animation: lay out, then paint.
pub fn handheld(ui: &mut Ui, s: &Screen, typed: &str) -> Vec<Hit> {
    let places = layout(s, ui.w, ui.h);
    let all: Vec<&Item> = std::iter::once(&s.leader).chain(&s.rest).collect();
    let placed: Vec<(&Item, Rect)> = places
        .iter()
        .filter_map(|(id, r)| all.iter().find(|i| &i.id == id).map(|i| (*i, *r)))
        .collect();
    let hidden = all.len() - placed.len() + s.held as usize;
    paint(ui, &placed, Some(stage_of(s)), &s.cause, hidden, typed)
}

/// The stage of a screen, for a device that animates between scenes.
pub fn stage(s: &Screen) -> &Item {
    stage_of(s)
}

fn touch(i: &Item, r: Rect) -> Hit {
    Hit {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        input: format!("touch:{}", i.id),
    }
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

/// A product's price, when its first line starts with one ("₹8,999 · 212 g").
fn price(i: &Item) -> (Option<String>, Vec<String>) {
    let mut facts = i.lines.clone();
    if let Some(first) = facts.first_mut()
        && let Some((p, more)) = first.split_once(" · ")
        && p.chars().any(|c| c.is_ascii_digit())
        && p.len() < 16
    {
        let p = p.to_string();
        *first = more.to_string();
        return (Some(p), facts);
    }
    (None, facts)
}

// ---- The background: the stage's own visual ------------------------------------------

/// The stage's visual across the scene, strongest in its own space and fading into the
/// base below it, so everything else floats on the same picture.
fn backdrop(ui: &mut Ui, st: &Item, r: Rect, full: i32) {
    // While an activity grows into the stage its visual grows in strength with it, so the
    // background is handed over in place rather than swapped.
    let k = (r.h as f32 / full.max(1) as f32).clamp(0.1, 1.0);
    let a = |v: u32| (v as f32 * k) as u32;
    let (w, h) = (ui.w as f32, ui.h as f32);
    if st.form == "trip" {
        streets(ui, st, 0.0, 0.0, w, h, a(16));
    }
    match st.form.as_str() {
        "trip" => route(ui, st, r),
        "media" => {
            let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h * 2 / 5) as f32);
            ui.glow(cx, cy, w * 0.75, st.light, a(200));
            ui.glow(cx, cy, w * 0.35, 0xfff1d8, a(70));
            if let Some(img) = ui.image(&st.image) {
                let ih = (r.h as f32 * 0.62) as i32;
                let iw = (ih as u32 * img.w / img.h) as i32;
                let y = r.y + r.h * 2 / 5 - ih / 2;
                ui.picture(img, cx as i32 - iw / 2, y, iw, ih, a(255));
            }
        }
        "product" => {
            let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h / 4) as f32);
            ui.glow(cx + w * 0.05, cy, w * 0.7, st.light, a(110));
            if let Some(img) = ui.image(&st.image) {
                let iw = (r.w as f32 * 0.78) as i32;
                let ih = (iw as u32 * img.h / img.w) as i32;
                ui.picture(
                    img,
                    cx as i32 - iw / 2 + 10,
                    cy as i32 - ih / 2,
                    iw,
                    ih,
                    a(255),
                );
            }
        }
        _ => {
            ui.glow(w * 0.2, (r.y + 40) as f32, w * 0.9, st.light, a(90));
            ui.glow(w * 0.9, (r.y + r.h) as f32, w * 0.6, st.light, a(30));
        }
    }
    // Below the stage the scene settles into the calm base.
    let s = ui.s;
    let end = (r.y + r.h) * s;
    ui.cv.fade_rows(end - 90 * s, end + 30 * s, BASE, 150);
    let below = end + 30 * s;
    let (cw, ch) = (ui.cv.w, ui.cv.h);
    ui.cv.fill_rect(0, below, cw, ch - below, BASE, 150);
    // The room stays lit in the leader's colour, as the sample designs light it.
    ui.glow(w * 0.3, h * 0.55, w * 1.3, st.light, a(70));
    ui.glow(w * 0.8, h * 0.2, w * 0.9, st.light, a(40));
    if st.form == "trip" {
        // The map stays faintly under everything while the ride is on.
        streets(ui, st, 0.0, (r.y + r.h) as f32, w, h, a(10));
    }
}

/// Streets drawn from the trip's id, so they stay the same frame to frame. Each one
/// bends gently, as real streets do, so the map never reads as a grid.
fn streets(ui: &mut Ui, i: &Item, x0: f32, y0: f32, w: f32, h: f32, a: u32) {
    let mut s = Seed::new(&i.id);
    let street = |ui: &mut Ui, s: &mut Seed, across: bool, at: f32| {
        let (tilt, bend, phase) = ((s.next() - 0.5) * 0.6, (s.next() - 0.5) * 0.3, s.next());
        let thick = 1.0 + s.next() * 4.0;
        let pts: Vec<(f32, f32)> = (0..=12)
            .map(|k| {
                let p = k as f32 / 12.0;
                let off = tilt * p + bend * ((p + phase) * TAU * 0.5).sin();
                if across {
                    (x0 + w * p, y0 + h * (at + off * w / h))
                } else {
                    (x0 + w * (at + off * h / w), y0 + h * p)
                }
            })
            .collect();
        ui.curve(&pts, thick, FG, a);
    };
    // One family of streets flowing across the scene, and two long roads cutting
    // diagonally through it: never a lattice.
    for k in 0..7 {
        let at = (k as f32 + s.next()) / 7.0;
        street(ui, &mut s, true, at);
    }
    for k in 0..2 {
        let at = 0.2 + 0.5 * k as f32 + s.next() * 0.2;
        street(ui, &mut s, false, at);
    }
}

/// A trip's route as a faint line across the scene, for when it is not the stage.
fn faint_route(ui: &mut Ui, i: &Item, r: Rect) {
    let (w, h) = (r.w as f32, r.h as f32);
    let pts: Vec<(f32, f32)> = (0..=30)
        .map(|k| {
            let p = k as f32 / 30.0;
            (
                w * (0.08 + 0.85 * p) + (p * TAU).sin() * w * 0.04,
                h * (1.0 - p),
            )
        })
        .collect();
    ui.curve(&pts, 2.0, ROUTE, 60);
    let at = pts[((progress(i).unwrap_or(0.1) * 30.0) as usize).min(30)];
    ui.arc(at.0, at.1, 3.0, 6.0, 0.0, TAU, FG, 120);
}

/// The trip's route across its space, with the car where the trip is now.
fn route(ui: &mut Ui, i: &Item, r: Rect) {
    let mut s = Seed::new(&i.id);
    let bend = s.next();
    let (x0, y0, w, h) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    let pts: Vec<(f32, f32)> = (0..=40)
        .map(|k| {
            let p = k as f32 / 40.0;
            let x = x0 + w * (0.45 + 0.45 * p) + (p * TAU).sin() * w * 0.05 * (0.5 + bend);
            let y = y0 + h * (1.05 - 0.95 * p) + (p * TAU * 0.5).sin() * h * 0.05;
            (x, y)
        })
        .collect();
    ui.curve(&pts, 9.0, ROUTE, 26);
    ui.curve(&pts, 3.0, ROUTE, 150);
    let at = pts[((progress(i).unwrap_or(0.1) * 40.0) as usize).min(40)];
    ui.glow(at.0, at.1, 46.0, ROUTE, 120);
    ui.arc(at.0, at.1, 6.0, 12.0, 0.0, TAU, FG, 250);
    let end = pts[40];
    ui.arc(end.0, end.1, 7.0, 2.5, 0.0, TAU, ROUTE, 230);
}

// ---- The stage's words -----------------------------------------------------------------

fn stage_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    match i.form.as_str() {
        "trip" => trip_words(ui, i, r, hits),
        "media" => media_words(ui, i, r, hits),
        "product" => product_words(ui, i, r, hits),
        _ => text_words(ui, i, r, hits),
    }
}

/// Minutes (or seconds) left, large: "14 min".
fn big_time(ui: &mut Ui, left: u32, x: i32, y: i32, size: Size) -> i32 {
    let (num, unit) = if left >= 60 {
        (left.div_ceil(60).to_string(), "min")
    } else {
        (left.to_string(), "s")
    };
    let nw = ui.text(size, x, y, &num, FG, 255);
    let uy = y + ui.lh(size) - ui.lh(Size::Body) - 8;
    ui.text(Size::Body, x + nw + 5, uy, unit, FG, 220);
    ui.lh(size)
}

fn trip_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = SIDE;
    let tw = r.w * 3 / 5;
    let mut y = r.y + 8;
    let arriving = i.deadline_in.is_some_and(|d| d < 120);
    if arriving {
        // Nearly there: where the person gets out leads, large.
        for l in ui.wrap(Size::Huge, &i.title, r.w - 2 * SIDE).iter().take(2) {
            ui.text(Size::Huge, x, y, l, FG, 255);
            y += ui.lh(Size::Huge);
        }
        if let Some(left) = i.deadline_in {
            y += 2;
            ui.text(
                Size::Body,
                x,
                y,
                &format!("In {}", countdown(left)),
                FG,
                230,
            );
            y += ui.lh(Size::Body);
        }
    } else {
        if let Some(left) = i.deadline_in {
            y += big_time(ui, left, x, y, Size::Huge);
        }
        for l in ui.wrap(Size::Body, &i.title, tw).iter().take(2) {
            ui.text(Size::Body, x, y, l, FG, 245);
            y += ui.lh(Size::Body);
        }
    }
    y += 6;
    if let Some(img) = ui.image(&i.image) {
        ui.picture(img, x, y, 30, 30, 255);
        let first = i.lines.first().cloned().unwrap_or_default();
        let t = ui.fit(Size::Small, &first, tw - 40);
        ui.text(Size::Small, x + 40, y + 7, &t, FG, 220);
        y += 38;
        y = lines(
            ui,
            Size::Small,
            &i.lines[1.min(i.lines.len())..],
            x,
            y,
            tw,
            r.y + r.h - 20 - pill_h(ui),
            DIM,
            240,
        );
    } else {
        y = lines(
            ui,
            Size::Small,
            &i.lines,
            x,
            y,
            tw,
            r.y + r.h - 20 - pill_h(ui),
            DIM,
            240,
        );
    }
    y = note(ui, i, x, y + 4, tw, r.y + r.h - 18 - pill_h(ui));
    let _ = y;
    let ay = r.y + r.h - 12 - pill_h(ui);
    actions(ui, i, x, ay, r.w - 2 * SIDE, hits);
}

fn media_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = SIDE;
    let w = r.w - 2 * SIDE;
    if ui.image(&i.image).is_none() {
        // No frame from the app: its play mark stands in.
        let (cx, cy) = ((r.w / 2) as f32, (r.y + r.h * 2 / 5) as f32);
        let rad = (r.h.min(r.w) as f32 * 0.16).max(18.0);
        ui.arc(cx, cy, rad, 2.0, 0.0, TAU, FG, 80);
        ui.arc(
            cx,
            cy,
            rad,
            4.0,
            -TAU / 4.0,
            TAU * progress(i).unwrap_or(0.52),
            FG,
            230,
        );
        let k = rad * 0.38;
        ui.triangle(
            [(cx - k * 0.7, cy - k), (cx - k * 0.7, cy + k), (cx + k, cy)],
            FG,
            240,
        );
    }
    let title = ui.wrap(Size::Title, &i.title, w);
    let below = ui.lh(Size::Small) * 2 + 24 + if i.note.is_empty() { 0 } else { 20 };
    let mut y = r.y + r.h - below - ui.lh(Size::Title) * title.len().min(2) as i32;
    for l in title.iter().take(2) {
        ui.text(Size::Title, x, y, l, FG, 255);
        y += ui.lh(Size::Title);
    }
    y += 6;
    let k = ui.s;
    ui.cv.round_rect(x * k, y * k, w * k, 2 * k, k, FG, 60);
    let played = progress(i).unwrap_or(0.52);
    ui.cv.round_rect(
        x * k,
        y * k,
        (w as f32 * played) as i32 * k,
        2 * k,
        k,
        FG,
        230,
    );
    y += 10;
    // Its action sits with the video's own controls, leaving the top corner free.
    let aw = i
        .actions
        .first()
        .map_or(0, |a| ui.width(Size::Body, a) + 16);
    if let Some(a) = i.actions.first() {
        link(ui, i, a, r.w - SIDE - aw + 16, y, hits);
    }
    y = lines(
        ui,
        Size::Small,
        &i.lines,
        x,
        y,
        w - aw,
        r.y + r.h - 4,
        FG,
        200,
    );
    note(ui, i, x, y, w, r.y + r.h);
}

fn product_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = SIDE;
    let w = r.w - 2 * SIDE;
    let (price, facts) = price(i);
    let mut y = r.y + r.h / 2 - 10;
    // The name whole on one line, a size smaller if it must be, never broken mid-name.
    let size = if ui.width(Size::Title, &i.title) <= w || ui.width(Size::Lead, &i.title) > w {
        Size::Title
    } else {
        Size::Lead
    };
    let title = ui.wrap(size, &i.title, w);
    let rows = title.len().min(2);
    for (n, l) in title.iter().take(2).enumerate() {
        let tw = ui.text(size, x, y, l, FG, 255);
        y += ui.lh(size);
        // The price follows the name, on its line when there is room, else under it.
        if n + 1 == rows
            && let Some(p) = &price
        {
            let pw = ui.width(Size::Lead, p);
            let (px, py) = if tw + 12 + pw <= w {
                (x + tw + 12, y - ui.lh(Size::Lead) - 4)
            } else {
                y += ui.lh(Size::Lead);
                (x, y - ui.lh(Size::Lead))
            };
            ui.text(Size::Lead, px, py, p, FG, 230);
        }
    }
    y += 4;
    y = lines(ui, Size::Small, &facts, x, y, w, r.y + r.h - 70, FG, 205);
    y = note(ui, i, x, y + 2, w, r.y + r.h - 64);
    let _ = y;
    let by = r.y + r.h - 22 - ui.lh(Size::Lead) - ui.lh(Size::Small);
    deadline_bar(ui, i, x, by, w);
    actions(ui, i, x, r.y + r.h - 10 - pill_h(ui), w, hits);
}

/// Anything without a visual of its own (an agenda, a message, a question to confirm):
/// its words carry the stage.
fn text_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = SIDE;
    let w = r.w - 2 * SIDE;
    let mut y = r.y + 14;
    for l in ui.wrap(Size::Title, &i.title, w).iter().take(3) {
        ui.text(Size::Title, x, y, l, FG, 255);
        y += ui.lh(Size::Title);
    }
    y += 10;
    let reserve = 30 + ui.lh(Size::Lead) + if i.deadline_in.is_some() { 30 } else { 0 };
    let bottom = r.y + r.h - reserve;
    let lead = ui.lh(Size::Lead);
    for (n, l) in i.lines.iter().enumerate() {
        let size = if n == 0 || r.h > 420 {
            Size::Lead
        } else {
            Size::Body
        };
        let (c, a) = if l.contains("waiting") || l.contains("spends") {
            (AMBER, 255)
        } else {
            (FG, 225)
        };
        y = lines(ui, size, std::slice::from_ref(l), x, y, w, bottom, c, a);
        if y + lead > bottom {
            break;
        }
    }
    y = note(ui, i, x, y + 2, w, bottom);
    // Its clock and actions follow its words, leaving no empty middle.
    let mut by =
        (y + 12).min(r.y + r.h - 12 - pill_h(ui) - if i.deadline_in.is_some() { 30 } else { 0 });
    if i.deadline_in.is_some() {
        deadline_bar(ui, i, x, by, w);
        by += 30;
    }
    actions(ui, i, x, by, w, hits);
}

// ---- Activities on the scene: each draws only the pieces it brought ---------------------

/// An activity's light warmed toward amber as its urgency rises.
fn warm(light: u32, heat: u8) -> u32 {
    crate::canvas::mix(light, AMBER, heat as u32 * 255 / 100)
}

/// Whether what last changed explains why `i` is in focus: it is about `i`, or something
/// else left and `i` took its place. Anything else would mislead, so it is not said.
fn explains(i: &Item, why: &str) -> bool {
    let why = why.to_lowercase();
    let title = i.title.to_lowercase();
    !why.is_empty()
        && (why.contains(&title)
            || title
                .split_whitespace()
                .any(|w| w.len() > 3 && why.contains(w))
            || ["ended", "done", "cancelled", "undone"]
                .iter()
                .any(|e| why.contains(e)))
}

/// The app an activity comes from, as the small coloured word over its passage
/// ("videos, playing"), so activities from different apps read as different apps.
fn kicker(i: &Item) -> String {
    let app = if i.app.is_empty() { &i.form } else { &i.app };
    let mut k = app.to_lowercase();
    if i.form == "media" {
        k.push_str(", playing");
    }
    k
}

/// The one figure that says most about an activity, and the word that goes with it:
/// the minutes left, how far a video has played, or a price.
fn figure(i: &Item) -> Option<(String, String)> {
    if let Some(left) = i.deadline_in {
        return Some(if left >= 60 {
            (left.div_ceil(60).to_string(), "min to go".into())
        } else {
            (left.to_string(), "s to go".into())
        });
    }
    let first = i.lines.first()?;
    if let Some((_, played)) = first.split_once(" · ")
        && let Some((at, of)) = played.split_once(" of ")
    {
        return Some((at.to_string(), format!("of {of}")));
    }
    price(i).0.map(|p| (p, String::new()))
}

/// The app's mark: a small disc in its colour with its initial, so an app is known at a
/// glance by colour and letter, not only by a word.
fn app_mark(ui: &mut Ui, i: &Item, x: i32, cy: i32) -> i32 {
    let name = if i.app.is_empty() { &i.form } else { &i.app };
    let r = 8.0;
    let (mx, my) = (x as f32 + r, cy as f32);
    ui.glow(mx, my, r * 2.2, i.light, 110);
    ui.arc(mx, my, r / 2.0, r, 0.0, TAU, i.light, 255);
    let c = name
        .chars()
        .next()
        .unwrap_or(' ')
        .to_uppercase()
        .to_string();
    let cw = ui.width(Size::Small, &c);
    let lh = ui.lh(Size::Small);
    ui.text(Size::Small, mx as i32 - cw / 2, cy - lh / 2, &c, BASE, 255);
    (r * 2.0) as i32 + 6
}

/// The app's mark and `text` beside it, in the app's colour.
fn app_line_text(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, text: &str) {
    let cy = y + ui.lh(Size::Small) / 2;
    let mw = app_mark(ui, i, x, cy);
    let t = ui.fit(Size::Small, text, w - mw);
    ui.text(Size::Small, x + mw, y, &t, ink(i.light), 250);
}

/// The app's mark and name, as a glance's first line.
fn app_line(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32) {
    let k = kicker(i);
    app_line_text(ui, i, x, y, w, &k);
}

/// An activity's light made readable as words on the dark scene.
fn ink(light: u32) -> u32 {
    crate::canvas::mix(light, FG, 70)
}

/// A thin line that drains or fills with time, its words at the right ("in 30 min").
fn time_line(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32) -> i32 {
    let Some(left) = i.deadline_in else {
        return y;
    };
    let label = format!("in {}", countdown(left));
    let lw = ui.width(Size::Small, &label);
    let bw = w - lw - 12;
    let by = y + ui.lh(Size::Small) / 2;
    let c = warm(i.light, i.heat);
    ui.round(x, by, bw, 2, 1, FG, 45);
    let done = progress(i).map_or(bw, |p| (bw as f32 * (1.0 - p)) as i32);
    ui.round(x, by, done.max(2), 2, 1, ink(c), 235);
    ui.text(Size::Small, x + w - lw, y, &label, ink(c), 240);
    y + ui.lh(Size::Small) + 4
}

/// Any activity under the leader, as the sample designs draw them: a passage of words,
/// not a box. Its app's name in its own light, what it is, one line of what matters, how
/// its time runs, and its actions as bold words; its picture glows beside it. A larger
/// level says more.
fn block(ui: &mut Ui, i: &Item, r: Rect, level: Role, hits: &mut Vec<Hit>) {
    // A large place says more, whatever level the hub gave.
    let large = level == Role::Large || r.w * r.h > 50_000;
    let all = pieces(i);
    let left = if r.x <= 0 { SIDE } else { INSIDE };
    let right = if r.x + r.w >= ui.w - 1 { SIDE } else { INSIDE };
    let x = r.x + left;
    let mut w = r.w - left - right;
    let mut y = r.y + 2;
    let tall = r.h > r.w + 40;
    if let (Some(v), true) = (visual_piece(i), tall) {
        // In a tall place its picture glows above its words.
        let vh = (r.h * 2 / 5).clamp(40, w);
        let (cx, cy) = ((x + w / 2) as f32, (y + vh / 2) as f32);
        let clip = ui.cv.clip.take();
        ui.glow(cx, cy, vh as f32 * 1.2, i.light, 120 + i.heat as u32);
        ui.cv.clip = clip;
        let vr = Rect { x, y, w, h: vh };
        piece_visual(ui, i, v, vr);
        y += vh + 8;
    } else if let Some(v) = visual_piece(i) {
        // The picture grows with the place, up to two fifths of its width.
        let vs = (r.h - 16).clamp(40, 220).min(w * 2 / 5);
        let vx = x + w - vs;
        let (cx, cy) = ((vx + vs / 2) as f32, (r.y + r.h / 2) as f32);
        // Its own light spills round the picture, as the runner's spotlight does, past
        // the activity's place so it never shows an edge.
        let clip = ui.cv.clip.take();
        ui.glow(cx, cy, vs as f32 * 2.0, i.light, 140 + i.heat as u32);
        ui.cv.clip = clip;
        let vr = Rect {
            x: vx,
            y: r.y + (r.h - vs) / 2,
            w: vs,
            h: vs,
        };
        piece_visual(ui, i, v, vr);
        w -= vs + 14;
    }
    let bottom = r.y + r.h - 2;
    // Its app's name, and what it is doing when there is room for that too.
    let mut k = kicker(i);
    if ui.width(Size::Small, &k) > w - 22 {
        k = if i.app.is_empty() { &i.form } else { &i.app }.to_lowercase();
    }
    app_line_text(ui, i, x, y, w, &k);
    y += ui.lh(Size::Small) + 4;
    // Words grow with the place, so a larger place is filled, not left half empty.
    let area = r.w * r.h;
    let size = if area > 90_000 {
        Size::Title
    } else if large {
        Size::Lead
    } else {
        Size::Body
    };
    let strong = 225 + i.heat as u32 * 30 / 100;
    // Its one telling figure, large and light, with a small word beside it: type of
    // several sizes says at a glance what matters even in a small place.
    if let Some((fig, unit)) = figure(i)
        && r.h >= 140
    {
        let fsize = if area > 45_000 && w >= 150 {
            Size::Huge
        } else {
            Size::Title
        };
        let fw = ui.text(fsize, x, y, &fig, FG, 250);
        let uy = y + ui.lh(fsize) - ui.lh(Size::Small) - 8;
        let u = ui.fit(Size::Small, &unit, (w - fw - 6).max(0));
        ui.text(Size::Small, x + fw + 6, uy, &u, ink(i.light), 240);
        y += ui.lh(fsize) - 4;
    }
    // In a narrow place the title takes two lines rather than losing its words.
    let narrow = w < 170;
    let rows = if narrow {
        ui.wrap(size, &i.title, w).into_iter().take(2).collect()
    } else {
        vec![ui.fit(size, &i.title, w)]
    };
    for t in rows {
        ui.text(size, x, y, &t, FG, strong);
        y += ui.lh(size);
    }
    y += 2;
    let has_actions = all.contains(&"actions") && !i.actions.is_empty();
    // In a narrow place a second answer goes under the first, so both stay in reach.
    let action_rows = if !has_actions {
        0
    } else if narrow && i.actions.len() > 1 {
        2
    } else {
        1
    };
    let row_h = ui.lh(Size::Body) + 8;
    let end = bottom - action_rows * row_h;
    if !i.note.is_empty() && y + ui.lh(Size::Small) <= end {
        let keep = if narrow { 2 } else { 1 };
        for n in ui.wrap(Size::Small, &i.note, w).into_iter().take(keep) {
            if y + ui.lh(Size::Small) > end {
                break;
            }
            ui.text(Size::Small, x, y, &n, NOTE, 245);
            y += ui.lh(Size::Small);
        }
        y += 2;
    }
    if i.deadline_in.is_some() && y + ui.lh(Size::Small) <= end {
        y = time_line(ui, i, x, y + 2, w);
    }
    if all.contains(&"facts") || all.contains(&"faces") {
        let (price, facts) = price(i);
        let mut text: Vec<String> = price.into_iter().collect();
        text.extend(facts);
        let keep = if area > 45_000 {
            4
        } else if large {
            2
        } else {
            1
        };
        let fsize = if area > 90_000 {
            Size::Body
        } else {
            Size::Small
        };
        y = lines(
            ui,
            fsize,
            &text[..keep.min(text.len())],
            x,
            y,
            w,
            end,
            DIM,
            240,
        );
    }
    if all.contains(&"voice") && y + 18 <= end {
        waves(ui, i, x, y + 2, w.min(90), 14);
        y += 20;
    }
    if has_actions {
        // Its actions follow its words, where the eye already is.
        let mut ay = (y + 4).min(end + 4);
        let mut lx = x;
        let mut row = 1;
        for a in &i.actions {
            if lx > x && lx + ui.width(Size::Body, a) > x + w {
                if row == action_rows {
                    break;
                }
                row += 1;
                ay += row_h;
                lx = x;
            }
            lx += link(ui, i, a, lx, ay, hits) + 22;
        }
    }
}

/// Something on its way or on a clock, as a glance along the top of the scene: a ride
/// as its minutes, driver and links; an order as its picture, name, Buy and the time
/// left to order. A glance sharing the top with another keeps only its essentials.
fn glance_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let shared = r.w < ui.w - 1;
    let left = if r.x <= 0 { SIDE } else { INSIDE };
    let right = if r.x + r.w >= ui.w - 1 { SIDE } else { INSIDE };
    let (x, w) = (r.x + left, r.w - left - right);
    let y = r.y + 8;
    if i.form == "trip" {
        let Some(secs) = i.deadline_in else {
            return;
        };
        let (num, unit) = if secs >= 60 {
            (secs.div_ceil(60).to_string(), "min")
        } else {
            (secs.to_string(), "s")
        };
        let nw = ui.width(Size::Huge, &num);
        let uw = ui.width(Size::Body, unit);
        let hh = ui.lh(Size::Huge);
        let sl = ui.lh(Size::Small);
        if shared {
            // At the right of the strip, the minutes right-aligned and the driver under.
            let tx = x + w - nw - uw - 5;
            big_time(ui, secs, tx, y, Size::Huge);
            let mut ly = y + hh;
            let first = i.lines.first().cloned().unwrap_or_default();
            // Each line whole, wrapped rather than cut.
            for t in [i.title.clone(), first] {
                for part in ui.wrap(Size::Small, &t, w).into_iter().take(2) {
                    let tw = ui.width(Size::Small, &part);
                    ui.text(Size::Small, x + w - tw, ly, &part, DIM, 235);
                    ly += sl;
                }
            }
            // Its actions stay in reach, one under another at the right.
            for a in &i.actions {
                let aw = ui.width(Size::Body, a);
                if ly + ui.lh(Size::Body) > r.y + r.h || aw > w {
                    break;
                }
                link(ui, i, a, x + w - aw, ly + 4, hits);
                ly += ui.lh(Size::Body) + 6;
            }
            // Room left over shows where the car is on its way, live, so the place is
            // filled with something worth seeing.
            let left = r.y + r.h - ly - 12;
            if left > 70 {
                let m = Rect {
                    x,
                    y: ly + 8,
                    w,
                    h: left,
                };
                // The route alone, with no streets, so no edge shows.
                let route = Item {
                    image: String::new(),
                    ..i.clone()
                };
                visual(ui, &route, m);
            }
            return;
        }
        big_time(ui, secs, x, y, Size::Huge);
        let tx = x + nw + uw + 18;
        let tw = x + w - tx;
        let t = ui.fit(Size::Small, &i.title, tw);
        ui.text(Size::Small, tx, y + 8, &t, FG, 235);
        if let Some(l) = i.lines.get(1) {
            let l = ui.fit(Size::Small, l, tw);
            ui.text(Size::Small, tx, y + 8 + sl, &l, DIM, 230);
        }
        let mut ly = y + hh + 4;
        let driver = i.lines.first().cloned().unwrap_or_default();
        if let Some(img) = ui.image(&i.image) {
            ui.picture(img, x, ly, 28, 28, 255);
            let d = ui.fit(Size::Small, &driver, w - 40);
            ui.text(Size::Small, x + 38, ly + 6, &d, FG, 225);
            ly += 34;
        } else {
            let d = ui.fit(Size::Small, &driver, w);
            ui.text(Size::Small, x, ly, &d, FG, 225);
            ly += sl + 4;
        }
        let mut lx = x;
        for a in &i.actions {
            if lx + ui.width(Size::Body, a) > x + w {
                break;
            }
            lx += link(ui, i, a, lx, ly, hits) + 22;
        }
        return;
    }
    // An order on a clock: its picture, then what it is, Buy and the time left.
    let ph = (r.h - 24).min(44);
    let pw = (ph * 2).min(w / 3);
    if let Some(img) = ui.image(&i.image) {
        let (iw, ih) = fit_in(img.w, img.h, pw, ph);
        ui.glow(
            (x + pw / 2) as f32,
            (y + ph / 2) as f32,
            pw as f32 * 0.8,
            i.light,
            70,
        );
        ui.picture(img, x + (pw - iw) / 2, y + (ph - ih) / 2, iw, ih, 255);
    }
    let tx = x + pw + 12;
    let tw = x + w - tx;
    let title = if shared {
        i.title.clone()
    } else {
        match price(i).0 {
            Some(p) => format!("{}, {p}", i.title),
            None => i.title.clone(),
        }
    };
    let mut ly = y;
    for part in ui.wrap(Size::Small, &title, tw).into_iter().take(2) {
        ui.text(Size::Small, tx, ly, &part, FG, 240);
        ly += ui.lh(Size::Small);
    }
    ly += 2;
    if let Some(a) = i.actions.first() {
        link(ui, i, a, tx, ly, hits);
        ly += ui.lh(Size::Body) + 2;
    }
    time_line(ui, i, tx, ly, tw);
}

/// A visual piece drawn at any size: the app's picture, its video frame with how far it
/// played, a small live map with the car on its route, or the faces of the people in it.
fn piece_visual(ui: &mut Ui, i: &Item, piece: &str, r: Rect) {
    match piece {
        "map" => {
            streets(ui, i, r.x as f32, r.y as f32, r.w as f32, r.h as f32, 40);
            visual(
                ui,
                &Item {
                    image: String::new(),
                    ..i.clone()
                },
                r,
            );
        }
        "faces" => faces(ui, i, r),
        "video" => {
            visual(ui, i, r);
            let k = ui.s;
            let played = progress(i).unwrap_or(0.52);
            let (bx, by, bw) = (r.x + 6, r.y + r.h - 4, r.w - 12);
            ui.cv.round_rect(bx * k, by * k, bw * k, k, k, FG, 70);
            ui.cv.round_rect(
                bx * k,
                by * k,
                ((bw as f32 * played) as i32).max(1) * k,
                k,
                k,
                FG,
                230,
            );
        }
        _ => visual(ui, i, r),
    }
}

/// The people in an activity, as overlapping lit circles with their initials, from the
/// names its lines start with ("Neha ran 10K", "Dev: who's in").
fn faces(ui: &mut Ui, i: &Item, r: Rect) {
    let names: Vec<char> = i
        .lines
        .iter()
        .filter_map(|l| l.chars().next().filter(|c| c.is_alphabetic()))
        .take(3)
        .collect();
    let rad = (r.h as f32 * 0.24).clamp(9.0, 22.0);
    let cy = (r.y + r.h / 2) as f32;
    let mut s = Seed::new(&i.id);
    for (k, c) in names.iter().enumerate() {
        let cx = r.x as f32 + rad + k as f32 * rad * 1.3;
        let hue = crate::canvas::mix(i.light, 0x5aa9ff, (s.next() * 200.0) as u32);
        ui.arc(
            cx,
            cy,
            rad / 2.0,
            rad,
            0.0,
            TAU,
            crate::canvas::mix(BASE, hue, 140),
            255,
        );
        ui.arc(cx, cy, rad, 1.5, 0.0, TAU, BASE, 255);
        let t = c.to_string();
        let tw = ui.width(Size::Small, &t);
        ui.text(
            Size::Small,
            cx as i32 - tw / 2,
            cy as i32 - ui.lh(Size::Small) / 2,
            &t,
            FG,
            250,
        );
    }
}

/// A short voice wave in the activity's light: something is being read or played.
fn waves(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, h: i32) {
    let mut s = Seed::new(&i.id);
    let mut bx = x;
    while bx < x + w {
        let bh = ((h as f32) * (0.25 + 0.75 * s.next())) as i32;
        ui.round(bx, y + (h - bh) / 2, 2, bh.max(2), 1, i.light, 220);
        bx += 5;
    }
}

/// Joined to the stage's view: its picture small, what it is, Fabric's link to the stage,
/// and its first action.
fn near(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = SIDE;
    let tx = x + 96;
    visual(
        ui,
        i,
        Rect {
            x,
            y: r.y + 6,
            w: 84,
            h: r.h - 12,
        },
    );
    let (price, _) = price(i);
    let head = match price {
        Some(p) => format!("{}, {p}", i.title),
        None => i.title.clone(),
    };
    let right = r.w - SIDE;
    let act_w = i
        .actions
        .first()
        .map_or(0, |a| ui.width(Size::Body, a) + 16);
    let t = ui.fit(Size::Body, &head, right - tx - act_w);
    ui.text(Size::Body, tx, r.y + 8, &t, FG, 250);
    let sub = if i.note.is_empty() {
        i.lines
            .get(1)
            .or(i.lines.first())
            .cloned()
            .unwrap_or_default()
    } else {
        i.note.clone()
    };
    let s = ui.fit(Size::Small, &sub, right - tx - act_w);
    ui.text(Size::Small, tx, r.y + 10 + ui.lh(Size::Body), &s, NOTE, 240);
    if let Some(a) = i.actions.first() {
        let aw = ui.width(Size::Body, a);
        link(ui, i, a, right - aw, r.y + 8, hits);
    }
    if let (Some(left), Some(p)) = (i.deadline_in, progress(i)) {
        let by = r.y + r.h - 10;
        let bw = right - tx - 70;
        let k = ui.s;
        ui.cv.round_rect(tx * k, by * k, bw * k, 2 * k, k, FG, 40);
        ui.cv.round_rect(
            tx * k,
            by * k,
            ((bw as f32 * (1.0 - p)) as i32).max(2) * k,
            2 * k,
            k,
            AMBER,
            255,
        );
        let t = countdown(left);
        let tw = ui.width(Size::Small, &t);
        ui.text(
            Size::Small,
            right - tw,
            by - ui.lh(Size::Small) / 2,
            &t,
            AMBER,
            255,
        );
    }
}

/// Background audio: level bars and a quiet line.
fn ambient(ui: &mut Ui, i: &Item, r: Rect) {
    let x = SIDE;
    let cy = r.y + r.h / 2;
    for (k, f) in [0.5f32, 1.0, 0.7, 0.4].iter().enumerate() {
        let bh = ((14.0 * f) as i32).max(3);
        ui.round(x + k as i32 * 5, cy + 7 - bh, 3, bh, 1, i.light, 230);
    }
    let words = if i.note.is_empty() {
        match i.lines.first() {
            Some(l) => format!("{} · {l}", i.title),
            None => i.title.clone(),
        }
    } else {
        format!("{} · {}", i.title, i.note)
    };
    let t = ui.fit(Size::Small, &words, r.w - 2 * SIDE - 30);
    ui.text(
        Size::Small,
        x + 28,
        cy - ui.lh(Size::Small) / 2,
        &t,
        DIM,
        230,
    );
}

/// A small picture of what an activity is, for when it is not the stage.
fn visual(ui: &mut Ui, i: &Item, r: Rect) {
    if let Some(img) = ui.image(&i.image) {
        if i.form == "media" {
            // A video frame is lit by its own glow, as on the stage.
            let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
            ui.glow(cx, cy, r.w as f32 * 0.7, i.light, 170);
        }
        let (iw, ih) = fit_in(img.w, img.h, r.w, r.h);
        ui.picture(img, r.x + (r.w - iw) / 2, r.y + (r.h - ih) / 2, iw, ih, 255);
        return;
    }
    let (cx, cy) = ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
    match i.form.as_str() {
        "trip" => {
            let pts: Vec<(f32, f32)> = (0..=12)
                .map(|k| {
                    let p = k as f32 / 12.0;
                    (
                        r.x as f32 + r.w as f32 * p,
                        cy + r.h as f32 * 0.35 * (1.0 - 2.0 * p) + (p * TAU).sin() * 6.0,
                    )
                })
                .collect();
            ui.curve(&pts, 2.0, ROUTE, 170);
            let at = pts[((progress(i).unwrap_or(0.2) * 12.0) as usize).min(12)];
            ui.arc(at.0, at.1, 3.0, 6.0, 0.0, TAU, FG, 250);
        }
        _ => {
            ui.glow(cx, cy, r.h as f32 * 0.8, i.light, 120);
            mark(ui, i, cx as i32, cy as i32, (r.h as f32 * 0.25).min(16.0));
        }
    }
}

fn fit_in(w: u32, h: u32, bw: i32, bh: i32) -> (i32, i32) {
    let k = (bw as f32 / w as f32).min(bh as f32 / h as f32);
    ((w as f32 * k) as i32, (h as f32 * k) as i32)
}

/// What kind of activity this is, as a small drawn mark centred at (cx, cy).
fn mark(ui: &mut Ui, i: &Item, cx: i32, cy: i32, r: f32) {
    let (x, y) = (cx as f32, cy as f32);
    if let Some(img) = ui.image(&i.image) {
        if i.form == "media" {
            ui.glow(x, y, r * 2.2, i.light, 170);
        }
        let s = (r * 2.0) as i32;
        let (iw, ih) = fit_in(img.w, img.h, s + 8, s);
        ui.picture(img, cx - iw / 2, cy - ih / 2, iw, ih, 255);
        return;
    }
    match i.form.as_str() {
        "media" => {
            ui.arc(x, y, r, 1.5, 0.0, TAU, i.light, 200);
            let k = r * 0.45;
            ui.triangle(
                [(x - k * 0.7, y - k), (x - k * 0.7, y + k), (x + k, y)],
                FG,
                230,
            );
        }
        "trip" => {
            ui.curve(
                &[
                    (x - r, y + r * 0.6),
                    (x - r * 0.2, y),
                    (x + r * 0.3, y + r * 0.2),
                    (x + r, y - r * 0.6),
                ],
                2.0,
                ROUTE,
                220,
            );
            ui.arc(x + r, y - r * 0.6, 2.0, 4.0, 0.0, TAU, FG, 240);
        }
        "agenda" => {
            for k in 0..3 {
                let w = [1.6, 1.1, 1.4][k] * r;
                ui.round(
                    cx - r as i32,
                    cy - (r * 0.7) as i32 + k as i32 * (r * 0.6) as i32,
                    w as i32,
                    2,
                    1,
                    i.light,
                    230,
                );
            }
        }
        "social" => {
            for (k, c) in [0xff7ab8u32, 0x5aa9ff, 0xffcf5a].iter().enumerate() {
                ui.arc(
                    x - r * 0.6 + k as f32 * r * 0.6,
                    y,
                    r * 0.35,
                    r * 0.7,
                    0.0,
                    TAU,
                    *c,
                    235,
                );
            }
        }
        "audio" => {
            for (k, f) in [0.5f32, 1.0, 0.7].iter().enumerate() {
                let bh = (r * 1.4 * f) as i32;
                ui.round(
                    cx - (r * 0.6) as i32 + k as i32 * (r * 0.5) as i32,
                    cy + (r * 0.7) as i32 - bh,
                    2,
                    bh.max(2),
                    1,
                    i.light,
                    230,
                );
            }
        }
        _ => {
            ui.glow(x, y, r * 1.6, i.light, 130);
            ui.arc(x, y, r * 0.3, r * 0.6, 0.0, TAU, i.light, 255);
        }
    }
}

// ---- Shared pieces -----------------------------------------------------------------------

fn link(ui: &mut Ui, i: &Item, a: &str, x: i32, y: i32, hits: &mut Vec<Hit>) -> i32 {
    let aw = ui.text(Size::Body, x, y, a, LINK, 255);
    hits.push(Hit {
        x: x - 8,
        y: y - 12,
        w: aw + 16,
        h: ui.lh(Size::Body) + 24,
        input: format!("act:{}:{a}", i.id),
    });
    aw
}

/// Height of the button an activity's first action is drawn as.
fn pill_h(ui: &Ui) -> i32 {
    ui.lh(Size::Body) + 16
}

/// The actions at (x, y). The first is the one to take: a white pill with dark words
/// and its activity's light glowing under it, the one thing on the scene that is plainly
/// a button. The rest are bold links beside it. Each is a generous touch target.
fn actions(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, hits: &mut Vec<Hit>) {
    let Some((first, more)) = i.actions.split_first() else {
        return;
    };
    let ph = pill_h(ui);
    let pw = ui.width(Size::Body, first) + 40;
    ui.glow(
        (x + pw / 2) as f32,
        (y + ph / 2) as f32,
        pw as f32 * 0.9,
        i.light,
        70 + i.heat as u32,
    );
    let k = ui.s;
    ui.cv
        .round_rect(x * k, y * k, pw * k, ph * k, ph * k / 2, 0xf7f4ee, 250);
    ui.text(Size::Body, x + 20, y + 8, first, BASE, 255);
    hits.push(Hit {
        x: x - 6,
        y: y - 8,
        w: pw + 12,
        h: ph + 16,
        input: format!("act:{}:{first}", i.id),
    });
    let mut lx = x + pw + 22;
    for a in more {
        if lx + ui.width(Size::Body, a) > x + w {
            break;
        }
        lx += link(ui, i, a, lx, y + 8, hits) + 24;
    }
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
        y += 3;
    }
    y
}

/// Fabric's linking line, if any, in its own quiet colour. Returns the y below it.
fn note(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32, bottom: i32) -> i32 {
    if i.note.is_empty() || y + ui.lh(Size::Small) > bottom {
        return y;
    }
    lines(
        ui,
        Size::Small,
        std::slice::from_ref(&i.note),
        x,
        y,
        w,
        bottom,
        NOTE,
        245,
    )
}

fn deadline_bar(ui: &mut Ui, i: &Item, x: i32, y: i32, w: i32) {
    let (Some(left), Some(p)) = (i.deadline_in, progress(i)) else {
        return;
    };
    let label = format!("{} left", countdown(left));
    let lw = ui.width(Size::Small, &label);
    ui.text(Size::Small, x + w - lw, y, &label, AMBER, 255);
    let by = y + ui.lh(Size::Small) + 3;
    let k = ui.s;
    ui.cv.round_rect(x * k, by * k, w * k, 2 * k, k, FG, 40);
    let done = ((w * k) as f32 * (1.0 - p)) as i32;
    ui.cv
        .round_rect(x * k, by * k, done.max(2 * k), 2 * k, k, AMBER, 255);
}

/// Ask: a lit orb at the lower right, as in the sample designs, with no bar or box. What
/// is being typed or said shows beside it.
fn ask(ui: &mut Ui, typed: &str, hits: &mut Vec<Hit>) {
    let cy = ui.h - BOTTOM / 2;
    let cx = (ui.w - SIDE) as f32 - ORB * 0.6;
    ui.glow(cx, cy as f32, ORB * 2.4, 0x9fd0ff, 90);
    ui.arc(cx, cy as f32, ORB / 2.0, ORB, 0.0, TAU, 0xdcebff, 245);
    ui.glow(
        cx - ORB * 0.3,
        cy as f32 - ORB * 0.35,
        ORB * 0.6,
        0xffffff,
        200,
    );
    if !typed.is_empty() {
        let lh = ui.lh(Size::Body);
        let tw = cx as i32 - ORB as i32 - 12 - SIDE;
        let t = ui.fit(Size::Body, &format!("{typed}|"), tw);
        ui.text(Size::Body, SIDE, cy - lh / 2, &t, FG, 255);
    }
    let hx = cx as i32 - ORB as i32 - 20;
    hits.push(Hit {
        x: hx,
        y: cy - BOTTOM / 2,
        w: ui.w - hx,
        h: BOTTOM,
        input: ASK.into(),
    });
}
