//! The Gate: interruptions wait for a natural break (docs/design/scenes.md). A task held
//! at the Gate is counted on screen but not shown until the step the person is in settles:
//!
//! - the person has not touched or said anything for [`QUIET`] seconds,
//! - nothing they can see is about to fall due (within [`SETTLING`] seconds), and
//! - the step the scene marks as busy (a race, a checkout) has ended.
//!
//! Now-level tasks never wait (see `Task::live`).

use crate::moment::Moment;

pub const QUIET: u64 = 45;
pub const SETTLING: u64 = 60;

pub fn at_break(m: &Moment, now: u64) -> bool {
    let quiet = m
        .tasks
        .iter()
        .filter_map(|t| t.last_touch)
        .chain(m.last_activity)
        .max()
        .is_none_or(|t| now.saturating_sub(t) >= QUIET);
    let settling = m
        .tasks
        .iter()
        .filter(|t| t.live())
        .filter_map(|t| t.deadline)
        .any(|d| d > now && d - now <= SETTLING);
    quiet && !settling && m.busy_until.is_none_or(|b| now >= b)
}

/// At a natural break, let every held task through and say so on screen.
/// Returns how many came through.
pub fn release(m: &mut Moment, now: u64) -> usize {
    if !m.tasks.iter().any(|t| t.held) || !at_break(m, now) {
        return 0;
    }
    let mut titles = vec![];
    for t in m.tasks.iter_mut().filter(|t| t.held) {
        t.held = false;
        titles.push(t.title.clone());
    }
    m.cause = match titles.as_slice() {
        [one] => format!("a natural break, so this came in: {one}"),
        many => format!("a natural break, so {} waiting items came in", many.len()),
    };
    titles.len()
}
