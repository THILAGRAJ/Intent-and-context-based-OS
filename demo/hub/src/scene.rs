//! How each activity takes part in one shared scene, decided by the hub per moment.
//!
//! A screen is one scene, not a grid. The leading activity's visual becomes the scene's
//! background and its words lead; every other shown activity floats on it in the form
//! that fits what it is and what the person needs from it now. There is no fixed ladder
//! of sizes: a pending purchase keeps its facts and buttons, a countdown can shrink to a
//! number, music is a quiet line, and an activity the leader is about joins the leader's
//! own view ("the shoe in this video"). Devices only paint what is decided here, so a
//! weak device draws the same decisions with fewer effects.
//!
//! Inputs are the tasks (leader first) and their shares from `space::shares`; nothing
//! here knows any particular scene or app.

use crate::moment::Task;
use fabric_link::Role;

/// Below this share an activity is reduced to a glance (a mark and a word).
const GLANCE: u8 = 12;
/// From this share an activity keeps a few lines of its own.
const BLOCK: u8 = 22;
/// A deadline this close keeps an activity readable, whatever its share.
const SOON: u64 = 10 * 60;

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
pub fn parts(tasks: &[&Task], shares: &[u8], now: u64) -> Vec<Option<Part>> {
    let Some(&stage) = tasks.first() else {
        return vec![];
    };
    tasks
        .iter()
        .zip(shares)
        .enumerate()
        .map(|(i, (t, &share))| {
            if share == 0 {
                return None;
            }
            if i == 0 {
                return Some(Part {
                    role: Role::Stage,
                    near: None,
                });
            }
            Some(part(t, stage, share, now))
        })
        .collect()
}

fn part(t: &Task, stage: &Task, share: u8, now: u64) -> Part {
    let alone = |role| Part { role, near: None };
    // Something waiting for an answer keeps its words and buttons clear.
    if t.id == crate::actions::CONFIRM {
        return alone(Role::Block);
    }
    // What the leading activity is about joins its view, with its actions.
    if t.done_at.is_none() && featured_in(t, stage) {
        return Part {
            role: Role::Line,
            near: Some(stage.id),
        };
    }
    if t.form == "audio" {
        return alone(Role::Ambient);
    }
    // A finished activity keeps one line while it can be undone.
    if t.done_at.is_some() {
        return alone(Role::Line);
    }
    let soon = t
        .deadline
        .is_some_and(|d| d.saturating_sub(now) <= SOON && d > now);
    let role = if share >= BLOCK {
        Role::Block
    } else if share >= GLANCE || soon || !t.actions.is_empty() && share >= GLANCE / 2 {
        Role::Line
    } else {
        Role::Glance
    };
    alone(role)
}
