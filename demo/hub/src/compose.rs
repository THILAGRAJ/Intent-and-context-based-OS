//! Rule-based screen composer (ADR 0002 rule 12): same inputs, same screens.
//!
//! Rules kept here:
//! - exactly one leader on every device;
//! - every live task is placed on at least one device (nothing disappears);
//! - tasks held at the Gate are not shown, only counted;
//! - a Now-level task leads on every device;
//! - a validated AI suggestion (`ai::leader_for`) may pick a device's leader, never against
//!   the rules above or the person's own recent touch.

use crate::moment::{Moment, Task};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: u64,
    pub kind: String,
}

#[derive(Debug, PartialEq)]
pub struct Placed {
    pub task: &'static str,
    /// 1 is just behind the leader; higher is further back and dimmer.
    pub depth: u32,
    /// The device kind where this task currently leads, if elsewhere.
    pub leads_on: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Screen {
    pub device: u64,
    pub leader: &'static str,
    pub rest: Vec<Placed>,
    pub held: usize,
}

/// Devices that can hold the full moment come first; glanceable ones last.
fn rank(kind: &str) -> u8 {
    match kind {
        "phone" => 0,
        "laptop" => 1,
        "tablet" => 2,
        "tv" => 3,
        _ => 4,
    }
}

/// How many background tasks each kind of device can show.
fn capacity(kind: &str) -> usize {
    match kind {
        "watch" => 1,
        "tv" => 2,
        _ => usize::MAX,
    }
}

pub fn compose(moment: &Moment, devices: &[Device], now: u64) -> Vec<Screen> {
    let mut live: Vec<&Task> = moment.tasks.iter().filter(|t| t.live()).collect();
    live.sort_by(|a, b| b.score(now).cmp(&a.score(now)).then(a.id.cmp(b.id)));
    let held = moment.tasks.len() - live.len();
    let Some(&top) = live.first() else {
        return vec![];
    };
    let mut devs: Vec<&Device> = devices.iter().collect();
    devs.sort_by_key(|d| (rank(&d.kind), d.id));

    // Leaders: best fitting task not yet leading elsewhere; a Now-level task leads everywhere.
    let mut leaders: Vec<(&Device, &Task)> = vec![];
    for d in &devs {
        let fitting = || live.iter().copied().filter(|t| t.fits(&d.kind));
        let pick = if top.now_level {
            top
        } else if let Some(t) = crate::ai::leader_for(moment, &d.kind, now) {
            t
        } else {
            fitting()
                .find(|t| leaders.iter().all(|(_, l)| l.id != t.id))
                .or_else(|| fitting().next())
                .unwrap_or(top)
        };
        leaders.push((d, pick));
    }

    let leads_on = |id: &str, here: u64| {
        leaders
            .iter()
            .find(|(d, t)| t.id == id && d.id != here)
            .map(|(d, _)| d.kind.clone())
    };

    leaders
        .iter()
        .enumerate()
        .map(|(i, (d, lead))| {
            // The first device carries every live task; others carry what fits.
            let rest: Vec<Placed> = live
                .iter()
                .filter(|t| t.id != lead.id && (i == 0 || t.fits(&d.kind)))
                .take(if i == 0 {
                    usize::MAX
                } else {
                    capacity(&d.kind)
                })
                .enumerate()
                .map(|(n, t)| Placed {
                    task: t.id,
                    depth: n as u32 + 1,
                    leads_on: leads_on(t.id, d.id),
                })
                .collect();
            Screen {
                device: d.id,
                leader: lead.id,
                rest,
                held: if i == 0 { held } else { 0 },
            }
        })
        .collect()
}
