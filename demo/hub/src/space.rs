//! How much of a screen each activity gets, decided per moment.
//!
//! A screen is one surface shared by the activities that matter now. Each gets a share
//! (percent of the screen) from how much it matters at this moment: urgency (a deadline
//! closing in), what the person just touched, importance, and a lift for the leader.
//! Only as many activities as the device can hold are shown at all; the rest get no space
//! until the context brings them back. A finished activity shrinks, then steps aside to a
//! thin strip while it can still be undone, and leaves when it no longer can.

use crate::moment::Task;

/// Seconds a finished activity stays on screen (small) before it steps aside.
pub const DONE_SHOWN: u64 = 15;
/// No shown activity is smaller than this share.
const MIN: f32 = 7.0;

/// How many activities a kind of device shows at once: what fits the screen and what a
/// person can follow at a time. Background audio is a footer line and is not counted.
pub fn room(kind: &str) -> usize {
    match kind {
        "watch" => 1,
        "tv" => 3,
        "phone" => 4,
        _ => 5,
    }
}

fn undoable(t: &Task) -> bool {
    t.actions.contains(&crate::actions::UNDO)
}

/// Shares (0 to 100, summing to 100 over the shown ones) for `tasks`, the leader first.
pub fn shares(tasks: &[&Task], kind: &str, now: u64) -> Vec<u8> {
    let weight = |i: usize, t: &Task| -> f32 {
        if let Some(d) = t.done_at {
            return if now < d + DONE_SHOWN {
                1.0
            } else if undoable(t) {
                0.01 // the smallest strip, so Undo stays in reach
            } else {
                0.0
            };
        }
        let mut w = t.score(now) as f32;
        if i == 0 {
            w *= 1.6;
        }
        // Background audio needs a line, never a large part of the screen.
        if t.form == "audio" {
            w = w.min(120.0);
        }
        w.max(1.0)
    };
    let w: Vec<f32> = tasks
        .iter()
        .enumerate()
        .map(|(i, t)| weight(i, t))
        .collect();
    let mut order: Vec<usize> = (0..tasks.len()).filter(|&i| w[i] > 0.0).collect();
    order.sort_by(|&a, &b| w[b].total_cmp(&w[a]).then(a.cmp(&b)));
    let mut counted = 0;
    order.retain(|&i| {
        counted += usize::from(tasks[i].form != "audio");
        counted <= room(kind)
    });
    // The leader is always shown, and so is anything that can still be undone.
    let pinned = (0..tasks.len())
        .filter(|&i| w[i] > 0.0 && (i == 0 || (tasks[i].done_at.is_some() && undoable(tasks[i]))));
    for i in pinned.collect::<Vec<_>>() {
        if !order.contains(&i) {
            if let Some(drop) = order
                .iter()
                .rposition(|&o| o != 0 && !(tasks[o].done_at.is_some() && undoable(tasks[o])))
            {
                order.remove(drop);
            }
            order.push(i);
        }
    }
    let total: f32 = order.iter().map(|&i| w[i]).sum();
    let mut out = vec![0u8; tasks.len()];
    if total <= 0.0 {
        return out;
    }
    // Proportional, with a floor; then scale the rest so the shown ones fill the screen.
    let raw: Vec<(usize, f32)> = order
        .iter()
        .map(|&i| (i, (w[i] / total * 100.0).max(MIN)))
        .collect();
    let sum: f32 = raw.iter().map(|r| r.1).sum();
    for (i, s) in raw {
        out[i] = (s / sum * 100.0).round().clamp(1.0, 100.0) as u8;
    }
    out
}
