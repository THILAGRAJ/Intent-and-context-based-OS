//! Keeping each screen calm while priorities move every second.
//!
//! The scheduler ranks every activity each second, but a screen that reshuffled on every
//! small change would pull the eye and move buttons under a finger. So the arrangement
//! (which activities show, in what order, at what level) changes only when the new one is
//! clearly different and has held for `DWELL` seconds; a moment that flips back and forth
//! never changes the screen. Three things change it at once: the person (a touch, words,
//! an answer), a Now-level alert taking the lead, and an activity leaving. Between those
//! steps urgency still shows, as heat drawn in place (see `scene::heat`).

use crate::moment::Moment;
use fabric_link::Role;

/// Seconds a new arrangement must hold before the screen takes it.
pub const DWELL: u64 = 5;

/// One shown activity: its id, level and share of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: &'static str,
    pub role: Role,
    pub share: u8,
}

/// What one device shows, kept between moments.
#[derive(Default)]
pub struct Calm {
    shown: Vec<Slot>,
    /// The person's last activity already reflected on screen.
    seen: Option<u64>,
    /// A different arrangement waiting to hold, and since when.
    next: Option<(Vec<(&'static str, Role)>, u64)>,
}

fn shape(v: &[Slot]) -> Vec<(&'static str, Role)> {
    v.iter().map(|s| (s.id, s.role)).collect()
}

impl Calm {
    /// The arrangement to show now, given the one the scheduler wants (leader first).
    pub fn settle(&mut self, want: Vec<Slot>, m: &Moment, now: u64) -> Vec<Slot> {
        let live = |id: &str| m.tasks.iter().any(|t| t.id == id && t.live());
        let lead_alert = want.first().is_some_and(|w| {
            self.shown.first().map(|s| s.id) != Some(w.id)
                && m.tasks.iter().any(|t| t.id == w.id && t.now_level)
        });
        let at_once = self.shown.is_empty()
            || m.last_activity != self.seen
            || lead_alert
            || self.shown.iter().any(|s| !live(s.id));
        let wanted = shape(&want);
        let take = if at_once {
            true
        } else if wanted == shape(&self.shown) {
            // Same arrangement: shares stay as drawn, so nothing creeps.
            self.next = None;
            false
        } else {
            match &self.next {
                Some((w, since)) if *w == wanted => now >= since + DWELL,
                _ => {
                    self.next = Some((wanted, now));
                    false
                }
            }
        };
        if take {
            self.shown = want;
            self.next = None;
            self.seen = m.last_activity;
        }
        self.shown.clone()
    }
}
