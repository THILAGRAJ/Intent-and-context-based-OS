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
use crate::shape::{self, Shape};
use crate::ui::{Layer, Ui};
use crate::{AMBER, ASK, DIM, FG, Hit, countdown};
use fabric_link::{Item, Role, Screen};
use std::f32::consts::TAU;

mod fit;

/// The scene's base: a deep navy, lifted so the leader's light can fill it.
pub const BASE: u32 = 0x131824;
/// The shadow a front layer casts on the ones behind it.
const SHADOW: u32 = 0x05070c;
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
/// The side of the smallest square an activity's piece may have: less cannot hold its
/// words.
const MIN_PIECE: i32 = 120;
/// The least of the screen the activity in focus keeps.
const LEAD_LEAST: f32 = 0.4;
/// How much keeping activities where they were counts against a prettier arrangement.
const STAY: f32 = 2.5;
/// The least height of the leader's words room.
const LEAD_ROOM: i32 = 260;
/// Room above the leader's words for which app it is and why.
const LEAD_HEAD: i32 = 26;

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

/// A number from `id` that stays the same moment to moment: where around the screen an
/// activity tends to live, so it keeps its side as the situation changes.
fn home(id: &str) -> f32 {
    let mut h: u32 = 0x811c9dc5;
    for b in id.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x01000193);
    }
    (h % 10_000) as f32 / 10_000.0
}

/// Share the screen among the shown activities like cells in a dish, from the situation:
/// - every activity gets a piece whose area follows how much it matters now (its share
///   against the others shown), and together the pieces cover the whole screen, so no
///   space is left over and a more important activity is plainly larger;
/// - where a piece sits comes from the situation, not a template: the leader where the
///   eye lands first, what it is about and a question waiting for an answer beside it,
///   the rest around it on the side each tends to live on;
/// - borders fall wherever neighbours meet, at any angle, never as rows or columns;
/// - an activity too small to say anything waits, counted, until it matters more;
/// - background audio and the Ask orb run along the bottom edge.
///
/// As shares change, pieces swell and give way in place. See [`crate::shape`].
/// For tests: where an activity's words go inside its piece.
#[cfg(test)]
pub fn words_in(p: &Shape, i: &Item) -> Rect {
    words_room(p, i, false)
}

pub fn layout(s: &Screen, w: i32, h: i32) -> Vec<(String, Shape)> {
    layout_from(s, w, h, &[])
}

/// The same, moving on from the places activities have now (`before`): what stays
/// shown keeps near where it was, so when one activity rises only it and the room it
/// takes change; the rest stay steady instead of the whole screen rearranging.
pub fn layout_from(s: &Screen, w: i32, h: i32, before: &[(String, Shape)]) -> Vec<(String, Shape)> {
    let stage = stage_of(s);
    let st = stage.id.as_str();
    let items = shown(s);
    let level = |i: &Item| role(i, st);
    let mut others: Vec<&Item> = items
        .iter()
        .copied()
        .filter(|i| i.id != st && level(i) != Role::Ambient)
        .collect();
    // Nearest the leader: what it is about, then a question waiting for an answer, then
    // the more an activity matters, the nearer.
    others.sort_by_key(|i| {
        (
            i.near != st,
            i.form != "confirm",
            std::cmp::Reverse(i.share),
        )
    });
    let bottom = h - BOTTOM;
    let room = Rect {
        x: 0,
        y: TOP,
        w,
        h: bottom - TOP,
    };
    let room_area = (room.w * room.h) as f32;
    // Areas by share, the leader never under 40% of the screen, and every piece at least
    // the room its own essentials take (its name, what it is, its answers): an activity
    // owed less than that gets it from the others; one that cannot get it waits.
    // With `pics`, an activity's floor also holds its small picture.
    let least = |i: &Item, pics: bool| {
        let w = MIN_PIECE + 30;
        let h = if pics {
            fit::least(i, w)
        } else {
            fit::least_words(i, w)
        };
        ((h + 60) * w) as f32 * 1.5
    };
    // The areas for `kept`, and whether every one gets its floor.
    let share_out = |kept: &[&Item], pics: bool| {
        let least = |i: &Item| least(i, pics);
        let rest: f32 = kept.iter().map(|i| i.share.max(1) as f32).sum();
        let lead = (stage.share.max(1) as f32).max(rest * LEAD_LEAST / (1.0 - LEAD_LEAST));
        let total = lead + rest;
        let mut a: Vec<f32> = std::iter::once(lead)
            .chain(kept.iter().map(|i| i.share.max(1) as f32))
            .map(|v| v / total * room_area)
            .collect();
        // Raise the short ones; the rest give way in proportion to what they have.
        for _ in 0..4 {
            let short: f32 = kept
                .iter()
                .enumerate()
                .map(|(k, i)| (least(i) - a[k + 1]).max(0.0))
                .sum();
            if short <= 0.0 {
                break;
            }
            let spare: f32 = std::iter::once(a[0] - room_area * LEAD_LEAST)
                .chain(kept.iter().enumerate().map(|(k, i)| a[k + 1] - least(i)))
                .map(|v| v.max(0.0))
                .sum();
            let take = (short / spare.max(1.0)).min(1.0);
            a[0] -= (a[0] - room_area * LEAD_LEAST).max(0.0) * take;
            for (k, i) in kept.iter().enumerate() {
                let have = a[k + 1] - least(i);
                a[k + 1] = if have < 0.0 {
                    least(i)
                } else {
                    a[k + 1] - have * take
                };
            }
        }
        // A floor never turns importance upside down: what matters more is never smaller
        // than what matters less. The leader takes whatever is left.
        let floor = a.clone();
        for (k, i) in kept.iter().enumerate() {
            for (j, o) in kept.iter().enumerate() {
                if i.share >= o.share {
                    a[k + 1] = a[k + 1].max(floor[j + 1]);
                }
            }
        }
        a[0] = room_area - a[1..].iter().sum::<f32>();
        let fits = kept
            .iter()
            .enumerate()
            .all(|(k, i)| a[k + 1] >= least(i) * 0.97)
            && a[0] >= room_area * (LEAD_LEAST - 0.01);
        (a, fits)
    };
    let mut kept = others.clone();
    // Each round: share out the areas, try the arrangements, and keep the best; if even
    // the best leaves an activity without room for what it must say, the one that
    // matters least waits and the rest share again.
    let chosen = loop {
        let areas = loop {
            // Room for every picture if it can be had; pictures give way before any
            // activity has to wait.
            let (a, fits) = share_out(&kept, true);
            if fits || kept.is_empty() {
                break a;
            }
            let (a, fits) = share_out(&kept, false);
            if fits {
                break a;
            }
            // The one that matters least waits; a question waiting for an answer never does.
            match kept.iter().rposition(|i| i.form != "confirm") {
                Some(k) => {
                    kept.remove(k);
                }
                None => break a,
            }
        };
        // Where each would like to sit is chosen for how the whole screen will look: a few
        // ways of placing the leader and turning the others round it are each sketched, and
        // the one that reads best wins (see [`beauty`]). Nothing is a fixed spot: what wins
        // depends on what is shown and how much each matters.
        let lead_eye = match stage.form.as_str() {
            "media" | "trip" => 0.42,
            _ => 0.3,
        };
        let shown: Vec<&Item> = std::iter::once(stage).chain(kept.iter().copied()).collect();
        let mut best: Option<(f32, Vec<Shape>)> = None;
        let was = |id: &str| {
            before
                .iter()
                .find(|(b, _)| b == id)
                .map(|(_, p)| p.centre())
        };
        let mut tries = arrangements(room, st, &kept, &areas);
        // Staying where things are is always one of the ways tried.
        if shown.iter().any(|i| was(&i.id).is_some())
            && let Some(first) = tries.first().cloned()
        {
            let stay: Vec<shape::Want> = shown
                .iter()
                .zip(first)
                .map(|(i, w)| shape::Want {
                    at: was(&i.id).unwrap_or(w.at),
                    ..w
                })
                .collect();
            tries.push(stay);
        }
        let diag = ((room.w * room.w + room.h * room.h) as f32).sqrt();
        for (k, wants) in tries.into_iter().enumerate() {
            let cells = shape::settle(room, &wants);
            // Moving what was already on screen costs: a calm screen beats a slightly
            // prettier one that shuffles everything.
            let moved: f32 = shown
                .iter()
                .zip(&cells)
                .filter_map(|(i, c)| {
                    let (x0, y0) = was(&i.id)?;
                    let (x1, y1) = c.centre();
                    Some(((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() / diag)
                })
                .sum();
            let score = beauty(room, &cells, &shown, lead_eye) + 0.03 * home(&format!("{st}{k}"))
                - moved * STAY;
            if best.as_ref().is_none_or(|(b, _)| score > *b) {
                best = Some((score, cells));
            }
        }
        let cells = shape::flow(room, &best.map(|(_, c)| c).unwrap_or_default());
        let roomy = shown.iter().zip(&cells).skip(1).all(|(i, c)| {
            let r = words_room(c, i, false);
            r.h >= fit::least_words(i, r.w) && r.w >= MIN_PIECE
        });
        if roomy {
            break cells;
        }
        match kept.iter().rposition(|i| i.form != "confirm") {
            Some(k) => {
                kept.remove(k);
            }
            None => break cells,
        }
    };
    let pieces = chosen;
    let mut out: Vec<(String, Shape)> = std::iter::once(stage.id.clone())
        .chain(kept.iter().map(|i| i.id.clone()))
        .zip(pieces)
        .collect();
    for a in items
        .iter()
        .filter(|i| i.id != st && level(i) == Role::Ambient)
    {
        out.push((
            a.id.clone(),
            Shape::rect(Rect {
                x: 0,
                y: bottom + (BOTTOM - AMBIENT_H) / 2,
                // Room is left beside the orb for how many more are waiting.
                w: w - 2 * ORB as i32 - SIDE - 110,
                h: AMBIENT_H,
            }),
        ));
    }
    out
}

/// Ways the shown activities could sit: the leader at one of a few spots across the
/// screen, the others spread round the room's middle on the far side from it, turning
/// either way, the first of them (what the leader is about, a question waiting) next to it.
fn arrangements(room: Rect, st: &str, kept: &[&Item], areas: &[f32]) -> Vec<Vec<shape::Want>> {
    let (cx, cy) = (
        room.x as f32 + room.w as f32 * 0.5,
        room.y as f32 + room.h as f32 * 0.5,
    );
    let (rx, ry) = (room.w as f32 * 0.34, room.h as f32 * 0.36);
    let n = kept.len().max(1) as f32;
    let mut out = vec![];
    for fy in [0.2, 0.38, 0.56] {
        for fx in [0.28, 0.5, 0.72] {
            for turn in [1.0f32, -1.0] {
                let lead = (
                    room.x as f32 + room.w as f32 * fx,
                    room.y as f32 + room.h as f32 * fy,
                );
                let from = (lead.1 - cy).atan2(lead.0 - cx);
                let mut wants = vec![shape::Want {
                    at: lead,
                    area: areas[0],
                }];
                for (k, i) in kept.iter().enumerate() {
                    let jitter = (home(&format!("{st}{}", i.id)) - 0.5) * 0.4 / n;
                    let a = from
                        + turn
                            * std::f32::consts::PI
                            * (0.45 + 1.1 * ((k as f32 + 0.5) / n + jitter).clamp(0.0, 1.0));
                    wants.push(shape::Want {
                        at: (cx + rx * a.cos(), cy + ry * a.sin()),
                        area: areas[k + 1],
                    });
                }
                out.push(wants);
            }
        }
    }
    out
}

/// How well an arrangement reads, higher is better. Each piece should be a rounded,
/// open shape with room for its words (no slivers, no bands or columns), what is seen
/// (words and pictures) should sit balanced about the middle, not piled to one side, and the
/// leader should sit where the eye lands for what it is. `items` are the activities the
/// cells are for, leader first; `eye` is the leader's best height, as a part of the room.
fn beauty(room: Rect, cells: &[Shape], items: &[&Item], eye: f32) -> f32 {
    let mut score = 0.0;
    let (mut mx, mut my, mut mass) = (0.0f32, 0.0f32, 0.0f32);
    for (k, c) in cells.iter().enumerate() {
        if c.is_empty() {
            return f32::MIN;
        }
        let b = c.bounds();
        // Round and open, not long and thin; and never a band across the whole screen
        // or a column down it, which would stack the screen into rows.
        let squat = b.w.min(b.h) as f32 / b.w.max(b.h).max(1) as f32;
        score += squat.sqrt() * 0.8;
        if b.w as f32 > room.w as f32 * 0.86 || b.h as f32 > room.h as f32 * 0.86 {
            score -= 1.5;
        }
        // Room for its words: a piece that cannot hold its essentials costs a lot.
        let Some(item) = items.get(k) else {
            continue;
        };
        let r = words_room(c, item, k == 0);
        if k > 0 && (r.h < fit::least(item, r.w) || r.w < MIN_PIECE) {
            score -= 3.0;
        }
        // The leader's picture and name want a full, tall room to stand in.
        if k == 0 {
            score += (r.h as f32 / (LEAD_ROOM as f32 * 1.6)).min(1.0) * 0.8;
            // Its headline needs whole lines: a narrow leader cuts its own name.
            if r.w < 240 || r.h < LEAD_ROOM {
                score -= 3.0;
            }
        }
        // Where the words and pictures will be seen, the leader's counting most.
        let ink = (r.w * r.h) as f32 * if k == 0 { 1.5 } else { 1.0 };
        mx += (r.x as f32 + r.w as f32 / 2.0) * ink;
        my += (r.y as f32 + r.h as f32 / 2.0) * ink;
        mass += ink;
    }
    let n = cells.len() as f32;
    score /= n;
    let (gx, gy) = (mx / mass.max(1.0), my / mass.max(1.0));
    let off_x = (gx - (room.x as f32 + room.w as f32 / 2.0)) / room.w as f32;
    let off_y = (gy - (room.y as f32 + room.h as f32 / 2.0)) / room.h as f32;
    score -= off_x.abs() * 4.0 + off_y.abs() * 2.0;
    let (_, ly) = cells[0].centre();
    score -= ((ly - room.y as f32) / room.h as f32 - eye).abs() * 1.5;
    score
}

/// Draw the scene with activities at the given places: the leader's visual behind
/// everything, the other activities' pieces on it, what changed at the top and Ask below.
/// `stage` is the activity whose visual fills the background, `why` says what last
/// changed, and `hidden` counts the
/// activities not shown. Returns the touchable
/// regions.
pub fn paint(
    ui: &mut Ui,
    placed: &[(&Item, Shape)],
    stage: Option<&Item>,
    why: &str,
    hidden: usize,
    typed: &str,
) -> Vec<Hit> {
    let mut hits = vec![];
    let st = stage.map_or("", |s| s.id.as_str());
    tint(ui, placed, st);
    // Each other activity lights its piece of the scene in its app's colour, its light
    // flowing into its neighbours' with no edge, so different apps read as different
    // places on one scene. The leader's scene is drawn over this light, so nothing tints
    // the activity in focus.
    for (item, p) in placed {
        if item.id == st || role(item, st) == Role::Ambient || p.area() < 36 {
            continue;
        }
        let (cx, cy) = p.centre();
        let reach = (p.area() as f32).sqrt() * 0.85;
        // Quiet next to the leader's: one warm light leads the room, as in the samples.
        ui.glow(cx, cy, reach, item.light, 50);
        ui.glow(cx, cy - reach * 0.4, reach * 0.45, item.light, 28);
    }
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
    let stage_piece = stage.and_then(|st| placed.iter().find(|(i, _)| i.id == st.id));
    if let (Some(st), Some((_, p))) = (stage, stage_piece) {
        let full = ui.h * 3 / 5;
        backdrop(ui, st, words_room(p, st, true), full);
    }
    // Depth: the biggest activity is in front, sharp and bright; the others sit behind it,
    // softer and quieter the smaller they are. Depth follows size, so as pieces swell and
    // give way the focus moves with them. Back layers are drawn first, the front last.
    let most = placed
        .iter()
        .map(|(_, p)| p.area())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let mut order: Vec<(&Item, &Shape, f32)> = placed
        .iter()
        // An activity waiting on your answer is never pushed back, however small.
        .map(|(i, p)| {
            let front = if i.form == "confirm" {
                1.0
            } else {
                (p.area() as f32 / most).clamp(0.0, 1.0)
            };
            (*i, p, front)
        })
        .collect();
    order.sort_by(|a, b| a.2.total_cmp(&b.2));
    let k = ui.s;
    for (item, piece, front) in order {
        let level = role(item, st);
        if level == Role::Lead {
            lift(ui, piece);
        }
        let r = words_room(piece, item, level == Role::Lead);
        if r.h < 6 || r.w < 6 {
            continue;
        }
        if item.heat > 0 && !matches!(level, Role::Lead | Role::Ambient) {
            // Urgency glows in place, soft and unclipped, so it never shows an edge.
            let (cx, cy) = piece.centre();
            let a = 20 + item.heat as u32 * 70 / 100;
            ui.glow(cx, cy, r.h as f32 * 1.1, warm(item.light, item.heat), a);
        }
        let mask = crate::canvas::Mask {
            k,
            y: piece.y,
            rows: piece.rows.clone(),
        };
        // The leader is the front layer: nothing is drawn over it, so it is not cut to its
        // piece, and its button or picture never shows a border's curve through it. The
        // ones behind keep to their pieces.
        ui.cv.mask = (level != Role::Lead).then(|| mask.clone());
        ui.edge = (level != Role::Lead && level != Role::Ambient).then(|| piece.clone());
        hits.insert(0, touch(item, r));
        // Depth: the further back, the dimmer its words, and the furthest are a little
        // out of focus too, as a camera focused on the front sees them.
        ui.focus = 160 + (95.0 * front) as u32;
        let soft = depth_blur(front, k);
        if ui.effects && soft > 0 && level != Role::Ambient {
            // Behind the front: its pictures and decoration go softly out of focus, then
            // its words and buttons are drawn on top, sharp enough to read and press.
            ui.layer = Layer::Back;
            draw_item(ui, item, r, level, why, &mut vec![]);
            ui.cv.mask = None;
            ui.cv.blur_mask(&mask, soft);
            ui.cv.mask = Some(mask);
            ui.layer = Layer::Words;
        }
        draw_item(ui, item, r, level, why, &mut hits);
        let far = words_blur(front, k);
        if ui.effects
            && far > 0
            && level != Role::Ambient
            && let Some(m) = ui.cv.mask.take()
        {
            ui.cv.blur_mask(&m, far);
        }
        ui.layer = Layer::All;
        ui.cv.mask = None;
        ui.edge = None;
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

/// The scene's ground: the room's dark, each piece but the leader's faintly warmed by
/// its own app's colour, the colours melting into each other where pieces meet, so each
/// activity's place is felt without any line drawn round it.
fn tint(ui: &mut Ui, placed: &[(&Item, Shape)], st: &str) {
    let (w, h) = (ui.w.max(1), ui.h.max(1));
    let mut t = crate::canvas::Canvas::new(w, h);
    t.px.fill(BASE);
    for (item, p) in placed {
        if role(item, st) == Role::Ambient {
            continue;
        }
        // The leader's own scene lights its part (see `backdrop`); the others' places are
        // only faintly warmed by their app's colour, so the screen reads as one lit room
        // with each activity's light in it, as in the sample designs, not as patches.
        if item.id == st {
            continue;
        }
        let strength = 18;
        let c = crate::canvas::mix(BASE, item.light, strength);
        for (k, (a, b)) in p.rows.iter().enumerate() {
            let y = p.y + k as i32;
            if y < 0 || y >= h {
                continue;
            }
            for x in (*a).max(0)..(*b).min(w) {
                t.px[(y * w + x) as usize] = c;
            }
        }
    }
    if ui.effects {
        t.blur(16);
    }
    // Drawn at the panel's own scale, smoothly.
    let k = ui.s;
    let (cw, ch) = (ui.cv.w, ui.cv.h);
    if k == 1 {
        ui.cv.px.copy_from_slice(&t.px[..(cw * ch) as usize]);
        return;
    }
    for y in 0..ch {
        let fy = (y as f32 + 0.5) / k as f32 - 0.5;
        let y0 = (fy.floor() as i32).clamp(0, h - 1);
        let y1 = (y0 + 1).min(h - 1);
        let ty = ((fy - y0 as f32).clamp(0.0, 1.0) * 255.0) as u32;
        for x in 0..cw {
            let fx = (x as f32 + 0.5) / k as f32 - 0.5;
            let x0 = (fx.floor() as i32).clamp(0, w - 1);
            let x1 = (x0 + 1).min(w - 1);
            let tx = ((fx - x0 as f32).clamp(0.0, 1.0) * 255.0) as u32;
            let top = crate::canvas::mix(
                t.px[(y0 * w + x0) as usize],
                t.px[(y0 * w + x1) as usize],
                tx,
            );
            let low = crate::canvas::mix(
                t.px[(y1 * w + x0) as usize],
                t.px[(y1 * w + x1) as usize],
                tx,
            );
            ui.cv.px[(y * cw + x) as usize] = crate::canvas::mix(top, low, ty);
        }
    }
}

/// The leader floats over the others: a soft shadow falls from its piece onto the
/// activities behind it, so it reads as a layer in front, not a patch beside them.
fn lift(ui: &mut Ui, piece: &Shape) {
    if !ui.effects || piece.is_empty() {
        return;
    }
    let (w, h) = (ui.w.max(1), ui.h.max(1));
    // The shadow's shape: the piece, dropped a little, softened a lot.
    let drop = 10;
    let mut m = crate::canvas::Canvas::new(w, h);
    for (k, (a, b)) in piece.rows.iter().enumerate() {
        let y = piece.y + k as i32 + drop;
        if y < 0 || y >= h {
            continue;
        }
        for x in (*a).max(0)..(*b).min(w) {
            m.px[(y * w + x) as usize] = 255;
        }
    }
    m.blur(22);
    let k = ui.s.max(1);
    let (cw, ch) = (ui.cv.w, ui.cv.h);
    for y in 0..ch {
        let ly = (y / k).min(h - 1);
        for x in 0..cw {
            let lx = (x / k).min(w - 1);
            if piece.contains(lx, ly) {
                continue;
            }
            let a = m.px[(ly * w + lx) as usize] & 255;
            if a > 0 {
                let i = (y * cw + x) as usize;
                ui.cv.px[i] = crate::canvas::mix(ui.cv.px[i], SHADOW, a * 170 / 255);
            }
        }
    }
}

/// Where an activity's words and pictures go inside its piece: an upright room in it, wide
/// enough for whole lines (the leader's a little wider still) and tall enough for what
/// it must say at that width: its name, what it is, its answers.
fn words_room(p: &Shape, i: &Item, lead: bool) -> Rect {
    if lead {
        // The leader's picture and name stand in the fullest room its piece has.
        let best = [280, 240]
            .into_iter()
            .map(|w| p.inner_at_least(w, LEAD_ROOM))
            .max_by_key(|r| r.w * r.h)
            .filter(|r| r.h > 0);
        if let Some(r) = best {
            return r;
        }
    }
    let widths = [if lead { 240 } else { 170 }, 140, 110];
    // The leader's words are laid out from both ends of its room (name in the middle,
    // its answer at the foot), so it needs a fuller room than the others' essentials.
    let least = |w: i32, pics: bool| {
        if lead {
            LEAD_ROOM
        } else if pics {
            fit::least(i, w).max(96)
        } else {
            fit::least_words(i, w).max(96)
        }
    };
    // The widest room its essentials and picture fit in; else the widest its words fit
    // in (the picture gives way before the lines get narrow); else the widest that holds
    // a few lines; a narrow piece settles for narrower lines rather than none.
    let (wide, narrow) = (&widths[..2], &widths[2..]);
    let tries = wide
        .iter()
        .map(|&w| (w, true))
        .chain(wide.iter().map(|&w| (w, false)))
        .chain(narrow.iter().flat_map(|&w| [(w, true), (w, false)]));
    tries
        .map(|(w, pics)| p.inner_at_least(w, least(w, pics)))
        .find(|r| r.h > 0)
        .or_else(|| {
            widths
                .into_iter()
                .map(|w| p.inner_at_least(w, 96))
                .find(|r| r.h >= 96)
        })
        .unwrap_or_else(|| p.inner(90))
}

/// One activity's contents in its place, by how it takes part in the scene.
fn draw_item(ui: &mut Ui, item: &Item, r: Rect, level: Role, why: &str, hits: &mut Vec<Hit>) {
    match level {
        Role::Lead => {
            // What is in focus says which app it is and why it is in focus now.
            let mut head = kicker(item);
            if explains(item, why) {
                head = format!("{head} · {why}");
            }
            app_line_text(ui, item, r.x + SIDE, r.y + 6, r.w - 2 * SIDE, &head);
            let words = Rect {
                y: r.y + LEAD_HEAD,
                h: r.h - LEAD_HEAD,
                ..r
            };
            stage_words(ui, item, words, hits)
        }
        Role::Ambient => ambient(ui, item, r),
        _ => block(ui, item, r, hits),
    }
}

/// The blur, in device pixels at scale `k`, for a layer that far forward: none for the
/// front layer, a soft out-of-focus for the smallest, never so much that words are lost.
/// How out of focus the words of an activity this far back are: none for the front
/// ones, a touch for the furthest, never so much they cannot be read.
pub fn words_blur(front: f32, k: i32) -> i32 {
    if front >= 0.2 {
        return 0;
    }
    (k as f32 * 0.8).round().max(1.0) as i32
}

pub fn depth_blur(front: f32, k: i32) -> i32 {
    if front >= 0.9 {
        return 0;
    }
    ((1.0 - front) * 1.4 * k as f32).round() as i32
}

/// The whole screen without animation: lay out, then paint.
pub fn handheld(ui: &mut Ui, s: &Screen, typed: &str) -> Vec<Hit> {
    let places = layout(s, ui.w, ui.h);
    let all: Vec<&Item> = std::iter::once(&s.leader).chain(&s.rest).collect();
    let placed: Vec<(&Item, Shape)> = places
        .iter()
        .filter_map(|(id, p)| all.iter().find(|i| &i.id == id).map(|i| (*i, p.clone())))
        .collect();
    let hidden = all.len() - placed.len() + s.held as usize;
    paint(ui, &placed, Some(stage_of(s)), &s.cause, hidden, typed)
}

/// For tests: whether `i` fitted in a `w` x `h` place keeps every word whole.
#[cfg(test)]
pub fn fit_whole(i: &Item, w: i32, h: i32) -> bool {
    fit::whole(i, w, h)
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
    let k = (r.h as f32 / full.clamp(1, STAGE_MIN) as f32).clamp(0.1, 1.0);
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
            // The picture fills the room above the product's name.
            let top = r.y + LEAD_HEAD;
            let words = Rect {
                y: top,
                h: r.h - LEAD_HEAD,
                ..r
            };
            let above = (product_spots(ui, st, words).name - 8 - top).max(24);
            let (cx, cy) = ((r.x + r.w / 2) as f32, (top + above / 2) as f32);
            ui.glow(cx + w * 0.05, cy, w * 0.7, st.light, a(110));
            if let Some(img) = ui.image(&st.image) {
                let iw =
                    ((r.w as f32 * 0.78) as i32).min((above as u32 * img.w / img.h.max(1)) as i32);
                let ih = (iw as u32 * img.h / img.w.max(1)) as i32;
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
/// The app's own road when it gave one, else a sketch from the bottom to where it goes.
fn faint_route(ui: &mut Ui, i: &Item, r: Rect) {
    let (w, h) = (r.w as f32, r.h as f32);
    let real = road(i, w * 0.08, h * 0.05, w * 0.85, h * 0.9);
    let pts: Vec<(f32, f32)> = real.clone().unwrap_or_else(|| {
        (0..=30)
            .map(|k| {
                let p = k as f32 / 30.0;
                (
                    w * (0.08 + 0.85 * p) + (p * TAU).sin() * w * 0.04,
                    h * (1.0 - p),
                )
            })
            .collect()
    });
    ui.curve(&pts, 2.0, ROUTE, 60);
    // A real road starts where the person is; a sketch shows how far along the trip is.
    let at = match real {
        Some(_) => pts[0],
        None => pts[((progress(i).unwrap_or(0.1) * 30.0) as usize).min(30)],
    };
    ui.arc(at.0, at.1, 3.0, 6.0, 0.0, TAU, FG, 120);
}

/// The app's real road (`Item.route`, in a 0..1000 square) fitted, keeping its shape, into
/// the box at `x, y` sized `w` by `h`; None when the app gave no road.
fn road(i: &Item, x: f32, y: f32, w: f32, h: f32) -> Option<Vec<(f32, f32)>> {
    if i.route.len() < 4 {
        return None;
    }
    let side = w.min(h);
    let (x0, y0) = (x + (w - side) / 2.0, y + (h - side) / 2.0);
    Some(
        i.route
            .chunks_exact(2)
            .map(|p| {
                (
                    x0 + p[0] as f32 / 1000.0 * side,
                    y0 + p[1] as f32 / 1000.0 * side,
                )
            })
            .collect(),
    )
}

/// The trip's route across its space, with the car where the trip is now.
fn route(ui: &mut Ui, i: &Item, r: Rect) {
    if let Some(pts) = road(
        i,
        r.x as f32 + r.w as f32 * 0.6,
        r.y as f32 + r.h as f32 * 0.08,
        r.w as f32 * 0.34,
        r.h as f32 * 0.86,
    ) {
        return real_route(ui, &pts);
    }
    let mut s = Seed::new(&i.id);
    let bend = s.next();
    let (x0, y0, w, h) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    let pts: Vec<(f32, f32)> = (0..=40)
        .map(|k| {
            let p = k as f32 / 40.0;
            // It runs beside the trip's words (they keep the first three fifths), never
            // through them.
            let x = x0 + w * (0.64 + 0.28 * p) + (p * TAU).sin() * w * 0.04 * (0.5 + bend);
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

/// The app's real route, kept to its shape, beside the trip's words (they keep the first
/// three fifths), from where the person is (the glowing dot) to the end.
fn real_route(ui: &mut Ui, pts: &[(f32, f32)]) {
    ui.curve(pts, 9.0, ROUTE, 26);
    ui.curve(pts, 3.0, ROUTE, 150);
    let (at, end) = (pts[0], pts[pts.len() - 1]);
    ui.glow(at.0, at.1, 46.0, ROUTE, 120);
    ui.arc(at.0, at.1, 6.0, 12.0, 0.0, TAU, FG, 250);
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
    let x = r.x + SIDE;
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
        let t = whole_parts(ui, Size::Small, &first, tw - 40);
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
    let x = r.x + SIDE;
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
    ui.bar(x * k, y * k, w * k, 2 * k, k, FG, 60);
    let played = progress(i).unwrap_or(0.52);
    ui.bar(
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
        link(ui, i, a, r.x + r.w - SIDE - aw + 16, y, hits);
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

/// Where a product's name and its foot (time left, then its answer) go in its room.
struct Spots {
    size: Size,
    title: Vec<String>,
    name: i32,
    foot: i32,
}

/// The name sits low in the room, just above what it is and the foot (time left, then
/// its answer), so its picture takes all the room above the name.
fn product_spots(ui: &Ui, i: &Item, r: Rect) -> Spots {
    let w = r.w - 2 * SIDE;
    // The name as large as it fits in two lines with every word whole; never cut.
    let whole = |s: Size| {
        let rows = ui.wrap(s, &i.title, w);
        rows.len() <= 2
            && rows
                .iter()
                .all(|r| !r.ends_with('…') && ui.width(s, r) <= w)
    };
    // One line reads best, so a size smaller on one line beats a split name.
    let one = |s: Size| ui.width(s, &i.title) <= w;
    let size = [Size::Title, Size::Lead]
        .into_iter()
        .find(|s| one(*s))
        .or_else(|| {
            [Size::Title, Size::Lead, Size::Body]
                .into_iter()
                .find(|s| whole(*s))
        })
        .unwrap_or(Size::Body);
    let title = ui.wrap(size, &i.title, w);
    let rows = title.len().min(2);
    let last_w = title
        .get(rows.saturating_sub(1))
        .map_or(0, |l| ui.width(size, l));
    let price_below = price(i)
        .0
        .is_some_and(|p| last_w + 12 + ui.width(Size::Lead, &p) > w);
    let name_h = rows as i32 * ui.lh(size) + if price_below { ui.lh(Size::Lead) } else { 0 };
    let foot = r.y + r.h - 22 - ui.lh(Size::Lead) - ui.lh(Size::Small);
    // What it is (weight, rating, why it is here) runs between the name and the foot.
    let facts = 2 * ui.lh(Size::Small) + 6;
    // The picture keeps at least two fifths of the room; what it is gives way first.
    let name = (foot - 8 - name_h - facts)
        .max(r.y + r.h * 2 / 5)
        .min(foot - 8 - name_h)
        .max(r.y);
    Spots {
        size,
        title,
        name,
        foot,
    }
}

fn product_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = r.x + SIDE;
    let w = r.w - 2 * SIDE;
    let (price, facts) = price(i);
    let Spots {
        size,
        title,
        name: mut y,
        foot,
    } = product_spots(ui, i, r);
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
    deadline_bar(ui, i, x, foot, w);
    actions(ui, i, x, r.y + r.h - 10 - pill_h(ui), w, hits);
}

/// Anything without a visual of its own (an agenda, a message, a question to confirm):
/// its words carry the stage.
fn text_words(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let x = r.x + SIDE;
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

/// Any activity other than the leader: its pieces fitted to its place by the same rules
/// for every activity and screen (see [`fit`]), its app's name in its own light, and its
/// picture glowing beside or above its words.
fn block(ui: &mut Ui, i: &Item, r: Rect, hits: &mut Vec<Hit>) {
    let left = if r.x <= 0 { SIDE } else { INSIDE };
    let right = if r.x + r.w >= ui.w - 1 { SIDE } else { INSIDE };
    let p = fit::plan(i, r.w - left - right, r.h - 4);
    fit::draw(ui, i, r, &p, r.x + left, hits);
}

/// A visual piece drawn at any size: the app's picture, its video frame with how far it
/// played, a small live map with the car on its route, or the faces of the people in it.
fn piece_visual(ui: &mut Ui, i: &Item, piece: &str, r: Rect) {
    match piece {
        "map" => {
            // The route alone: the streets are already under the whole scene, and drawn
            // again here they would show this place's edges.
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
            ui.bar(bx * k, by * k, bw * k, k, k, FG, 70);
            ui.bar(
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

/// As many whole parts of a "a · b · c" line as fit in `max`: a minor part is left out
/// rather than a key one cut short. Only a first part too long on its own is shortened.
fn whole_parts(ui: &Ui, size: Size, text: &str, max: i32) -> String {
    let mut out = String::new();
    for part in text.split(" · ") {
        let next = if out.is_empty() {
            part.to_string()
        } else {
            format!("{out} · {part}")
        };
        if ui.width(size, &next) > max {
            break;
        }
        out = next;
    }
    if out.is_empty() {
        ui.fit(size, text, max)
    } else {
        out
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
    let t = whole_parts(ui, Size::Small, &words, r.w - SIDE - 30);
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
    ui.bar(x * k, by * k, w * k, 2 * k, k, FG, 40);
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
