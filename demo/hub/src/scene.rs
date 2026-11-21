//! What each shown activity contributes to the one shared screen, decided by the hub.
//!
//! A screen is not a set of app screens: it is redrawn each moment from pieces of several
//! apps (a ride's arrival time and map, a shop's photo, price and Buy, a video's frame).
//! Each activity's level (lead, large, small, ambient) decides how many of its pieces show,
//! most important first, so less space means fewer pieces, never a smaller box. Urgency is
//! sent apart as heat, which a device draws in place every second while levels change only
//! in clear steps (see `calm`).
//!
//! Inputs are the tasks (leader first) and their shares from `space::shares`; nothing here
//! knows any particular scene or app.

use crate::moment::{Moment, Task};
use fabric_link::Role;

/// From this share an activity is large: several of its pieces at a good size.
const LARGE: u8 = 22;
/// A deadline further than this adds no heat.
const HORIZON: u64 = 15 * 60;

/// One activity's part in the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub role: Role,
    /// The activity whose view it joins, if any.
    pub near: Option<&'static str>,
}

/// Whether `a` is about something `b` mentions (a product featured in a video).
pub fn featured_in(a: &Task, b: &Task) -> bool {
    a.about.iter().any(|x| b.mentions.contains(x))
}

/// The part each task plays, in the order given (the leader first). Tasks with a share of
/// 0 are not shown and get `None`.
pub fn parts(tasks: &[&Task], shares: &[u8]) -> Vec<Option<Part>> {
    let Some(&stage) = tasks.first() else {
        return vec![];
    };
    tasks
        .iter()
        .zip(shares)
        .enumerate()
        .map(|(i, (t, &share))| match (i, share) {
            (_, 0) => None,
            (0, _) => Some(Part {
                role: Role::Lead,
                near: None,
            }),
            _ => Some(part(t, stage, share)),
        })
        .collect()
}

fn part(t: &Task, stage: &Task, share: u8) -> Part {
    let alone = |role| Part { role, near: None };
    // Something waiting for an answer keeps its facts and buttons clear.
    if t.id == crate::actions::CONFIRM {
        return alone(Role::Large);
    }
    // What the leading activity is about joins its view, with its actions.
    if t.done_at.is_none() && featured_in(t, stage) {
        return Part {
            role: Role::Small,
            near: Some(stage.id),
        };
    }
    if t.form == "audio" {
        return alone(Role::Ambient);
    }
    if t.done_at.is_none() && share >= LARGE {
        alone(Role::Large)
    } else {
        alone(Role::Small)
    }
}

/// The usual pieces of a form, most important first, for apps that do not list their own.
fn usual(t: &Task) -> Vec<&'static str> {
    let v: &[&'static str] = match t.form {
        "trip" => &["time", "title", "map", "picture", "facts", "actions"],
        "product" => &["picture", "title", "actions", "facts", "time"],
        "media" => &["video", "title", "facts", "actions"],
        "agenda" => &["title", "time", "facts", "actions", "voice"],
        "social" => &["faces", "title", "facts", "actions"],
        "audio" => &["voice", "title", "facts"],
        _ => &["title", "facts", "actions"],
    };
    v.to_vec()
}

/// How many pieces a level keeps.
fn room(role: Role, near: bool) -> usize {
    match role {
        Role::Lead => usize::MAX,
        Role::Large => 5,
        // Beside the leader, a featured thing keeps its picture, name and action.
        Role::Small if near => 3,
        Role::Small => 2,
        Role::Ambient => 2,
    }
}

/// The pieces `t` shows at its level, most important first. A time piece needs a real
/// deadline still ahead, and buttons need actions: names with nothing to draw are skipped
/// before counting.
pub fn pieces(t: &Task, part: &Part, now: u64) -> Vec<&'static str> {
    let listed = if t.pieces.is_empty() {
        usual(t)
    } else {
        t.pieces.clone()
    };
    let has = |p: &str| match p {
        "time" => t.deadline.is_some_and(|d| d > now) && t.done_at.is_none(),
        "picture" | "video" => !t.image.is_empty(),
        "facts" | "faces" => !t.lines.is_empty(),
        "actions" => !t.actions.is_empty(),
        _ => true,
    };
    let mut out: Vec<&'static str> = listed.into_iter().filter(|p| has(p)).collect();
    // A picture says a lot in little space, so leading with one costs no words.
    let pictured = out
        .first()
        .is_some_and(|p| matches!(*p, "picture" | "video" | "map" | "faces"));
    // Whatever else gives way, an answer the person owes keeps its buttons.
    let owes = t.id == crate::actions::CONFIRM || t.done_at.is_some();
    out.truncate(
        room(part.role, part.near.is_some()) + usize::from(pictured && part.role == Role::Small),
    );
    if owes && !t.actions.is_empty() && !out.contains(&"actions") {
        out.push("actions");
    }
    if !out.contains(&"title") && part.role != Role::Lead {
        out.insert(out.len().min(1), "title");
    }
    out
}

/// How urgent `t` is now, 0 to 100, from general facts only: a deadline closing in, an
/// answer the person owes, a Now-level alert, a link to what the person is doing.
pub fn heat(t: &Task, m: &Moment, leader: &Task, now: u64) -> u8 {
    if t.done_at.is_some() {
        return 0;
    }
    let mut h: f32 = 0.0;
    if let Some(d) = t.deadline.filter(|&d| d > now) {
        h = h.max(1.0 - (d - now).min(HORIZON) as f32 / HORIZON as f32);
    }
    if t.now_level
        || t.id == crate::actions::CONFIRM
        || m.pending.as_ref().is_some_and(|p| p.task == t.id)
    {
        h = 1.0;
    }
    if t.id != leader.id && featured_in(t, leader) {
        h = h.max(0.4);
    }
    (h * 100.0).round() as u8
}
