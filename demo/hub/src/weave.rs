//! Lines Fabric writes to tie the activities of a moment together.
//!
//! Each rule reads only task data (what a task is about, what it mentions, its form,
//! deadlines and touches) and writes a short, factual line. Nothing here is free text from
//! a model: an AI may later suggest wording, but these fixed rules decide what is said,
//! so a line can never claim something the data does not show.

use crate::moment::Task;
use crate::scene::featured_in;
use std::collections::HashMap;

/// A touch this recent means the person is still with that activity.
const RECENT: u64 = 5 * 60;

/// What a medium is called in a sentence ("the shoe in this video").
fn medium(t: &Task) -> &'static str {
    match t.form {
        "media" => "video",
        "social" => "post",
        "message" => "message",
        "audio" => "track",
        _ => "one",
    }
}

fn minutes(secs: u64) -> String {
    match secs.div_ceil(60) {
        1 => "1 min".into(),
        m => format!("{m} min"),
    }
}

/// One line per task that has something to say, keyed by task id. `tasks` are the shown
/// tasks, the leader first.
pub fn notes(tasks: &[&Task], now: u64) -> HashMap<&'static str, String> {
    let mut out: HashMap<&'static str, String> = HashMap::new();
    let mut say = |id: &'static str, line: String| {
        out.entry(id).or_insert(line);
    };
    let leader = tasks.first().copied();
    let recent = |t: &Task| {
        t.last_touch
            .is_some_and(|at| now.saturating_sub(at) <= RECENT)
    };
    for &a in tasks {
        // A thing featured in another activity: say where it appears.
        for &b in tasks {
            if a.id != b.id && a.done_at.is_none() && featured_in(a, b) {
                let noun = a.keywords.first().copied().unwrap_or("one");
                say(a.id, format!("The {noun} in this {}.", medium(b)));
            }
        }
        match a.form {
            // Music steps back while the person watches something.
            "audio" => {
                if let Some(m) = leader.filter(|m| m.form == "media" && recent(m)) {
                    say(a.id, format!("Lowered while {} plays", m.title));
                }
            }
            // A video the person left: it waits where they stopped.
            "media" if leader.is_some_and(|l| l.id != a.id) && a.last_touch.is_some() => {
                say(a.id, "Paused where you left it, kept for later".into());
            }
            // A meeting after a trip: how much time the trip leaves.
            "agenda" => {
                let (Some(starts), Some(trip)) = (
                    a.deadline,
                    tasks
                        .iter()
                        .find(|t| t.form == "trip" && t.deadline.is_some()),
                ) else {
                    continue;
                };
                let arrive = trip.deadline.unwrap_or(0);
                if starts > arrive && arrive > now {
                    say(
                        a.id,
                        format!("You arrive {} before it starts", minutes(starts - arrive)),
                    );
                }
            }
            _ => {}
        }
    }
    out
}
