//! Keeping each screen steady while priorities move every second.
//!
//! The scheduler ranks every activity each second. The screen follows it in two ways:
//! - Sizes follow priority all the time, but glide: a share moves at most `GLIDE` points
//!   a second, so an activity whose deadline closes in grows steadily, never in jumps.
//! - Which activities show, and at what level, changes only when the new arrangement is
//!   clearly different and has held for `DWELL` seconds, so a moment that flips back and
//!   forth never changes the screen. Three things change it at once: the person (a
//!   touch, words, an answer), a Now-level alert taking the lead, and an activity leaving.
//!
//! Every activity keeps its place while it stays shown: the order of the others is the
//! order they came on screen, not their rank. A rank change therefore moves nothing; a
//! newcomer takes the place of the one it replaces, and a new leader swaps places with
//! the old one, which keeps the size its own priority gives it. Urgency also shows as
//! heat, drawn in place (see `scene::heat`).

use crate::moment::Moment;
use fabric_link::Role;

/// Seconds a new arrangement must hold before the screen takes it.
pub const DWELL: u64 = 5;
/// Share points an activity's size may move in one second.
pub const GLIDE: u8 = 3;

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
    /// Shown activities in their places: the leader first, then the others in the order
    /// they came on screen.
    shown: Vec<Slot>,
    /// The person's last activity already reflected on screen.
    seen: Option<u64>,
    /// A different arrangement waiting to hold, and since when.
    next: Option<(Vec<(&'static str, Role)>, u64)>,
    /// When shares last glided.
    glided: Option<u64>,
}

/// An arrangement as what matters for a change: the leader, and every shown activity with
/// its level, whatever its place.
fn shape(v: &[Slot]) -> Vec<(&'static str, Role)> {
    let mut s: Vec<_> = v.iter().map(|s| (s.id, s.role)).collect();
    if let Some((_, rest)) = s.split_first_mut() {
        rest.sort_by_key(|x| x.0);
    }
    s
}

/// `want` (leader first, then by rank) placed where the activities already are: the
/// others keep their order, a newcomer takes a leaver's place, and a new leader swaps
/// places with the old one.
fn keep_places(old: &[Slot], want: Vec<Slot>) -> Vec<Slot> {
    let Some((lead, rest)) = want.split_first() else {
        return want;
    };
    let stays = |id: &str| rest.iter().any(|w| w.id == id);
    // The places of the old screen's others, then the old leader's in the new leader's.
    let mut places: Vec<Option<&'static str>> = old
        .iter()
        .skip(1)
        .map(|s| Some(s.id).filter(|&id| id != lead.id || !stays(id)))
        .collect();
    if let Some(old_lead) = old.first().filter(|o| o.id != lead.id && stays(o.id))
        && let Some(k) = old.iter().skip(1).position(|s| s.id == lead.id)
    {
        places[k] = Some(old_lead.id);
    }
    for p in places.iter_mut() {
        if p.is_some_and(|id| !stays(id)) {
            *p = None;
        }
    }
    for w in rest {
        if !places.contains(&Some(w.id)) {
            match places.iter().position(Option::is_none) {
                Some(k) => places[k] = Some(w.id),
                None => places.push(Some(w.id)),
            }
        }
    }
    let mut out = vec![lead.clone()];
    out.extend(
        places
            .into_iter()
            .flatten()
            .filter_map(|id| rest.iter().find(|w| w.id == id).cloned()),
    );
    out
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
            self.shown = keep_places(&self.shown, want);
            self.next = None;
            self.seen = m.last_activity;
            self.glided = Some(now);
        } else {
            self.glide(&want, now);
        }
        self.shown.clone()
    }

    /// Move each shown activity's share towards what it should be now, a little a second.
    fn glide(&mut self, want: &[Slot], now: u64) {
        let secs = now.saturating_sub(self.glided.unwrap_or(now)).min(60);
        self.glided = Some(now);
        let step = (secs as u32 * GLIDE as u32).min(100) as u8;
        for s in &mut self.shown {
            if let Some(w) = want.iter().find(|w| w.id == s.id) {
                s.share = if w.share > s.share {
                    s.share.saturating_add(step).min(w.share)
                } else {
                    s.share.saturating_sub(step).max(w.share)
                };
            }
        }
    }
}
