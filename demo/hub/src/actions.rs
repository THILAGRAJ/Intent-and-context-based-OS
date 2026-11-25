//! Actions (stage D8): what happens when the person presses an action on a screen.
//!
//! Fixed rules, never a model, decide (ADR 0007 rule 7):
//! - An action runs only if the task really offers it.
//! - Its effect comes from the validated app description; an action the description does
//!   not know counts as Unknown.
//! - Anything with an effect other than None asks first, on the very device where it was
//!   pressed, showing the task's facts unchanged. The question expires after a minute, and
//!   if the facts change before the yes, Fabric asks again with the new ones.
//! - Everything that runs lands in the Timeline with what it replaced, and can be undone
//!   for five minutes, except a message sent or a thing shared, which cannot be unsent.

use crate::apps::{carry_out, describe::Description, describe::Effect};
use crate::moment::{Moment, Task};

pub const CONFIRM: &str = "confirm";
pub const UNDO: &str = "Undo";
pub const ASK_SECS: u64 = 60;
pub const UNDO_SECS: u64 = 5 * 60;

/// An action waiting for the person's yes.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub task: &'static str,
    pub action: String,
    pub effect: Effect,
    /// The device that asked; only it can confirm.
    pub on: Asker,
    pub until: u64,
    /// The facts the question showed. A yes counts only for these.
    pub shown: (String, Vec<String>),
}

/// The device an action came from: its kind (where a question may show) and its link id
/// (which device exactly). Recorded inputs use id 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asker {
    pub kind: &'static str,
    pub id: u64,
}

/// One thing Fabric did, with the task as it was before, for undo.
#[derive(Clone, Debug)]
pub struct Entry {
    pub at: u64,
    pub task: &'static str,
    pub action: String,
    pub effect: Effect,
    pub before: Task,
    pub undone: bool,
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    Run,
    AskFirst,
}

/// The whole rule: only an action with no effect at all runs without asking.
pub fn decide(effect: Effect) -> Decision {
    match effect {
        Effect::None => Decision::Run,
        _ => Decision::AskFirst,
    }
}

pub fn effect_of(catalog: &[Description], app: &str, action: &str) -> Effect {
    catalog
        .iter()
        .find(|d| d.app == app)
        .and_then(|d| d.actions.iter().find(|a| names(a.name, action)))
        .map_or(Effect::Unknown, |a| a.effect)
}

/// An action is its described verb, alone or followed by what it is for ("Settle with"
/// covers "Settle with Ravi").
fn names(verb: &str, action: &str) -> bool {
    action == verb
        || action
            .strip_prefix(verb)
            .is_some_and(|r| r.starts_with(' '))
}

fn why(effect: Effect) -> &'static str {
    match effect {
        Effect::None => "",
        Effect::Money => "This spends money",
        Effect::Send => "This sends a message for you",
        Effect::Share => "This shares with someone new",
        Effect::Delete => "This deletes something",
        Effect::Unknown => "Fabric can't tell what this does, so it asks",
    }
}

/// Whether an action's result can be taken back, and so offers Undo. Only spending and
/// deleting can. Reading, playing or opening changes nothing; a sent message or a share
/// cannot be taken back; and what Fabric cannot tell was asked about first.
pub fn undoable(effect: Effect) -> bool {
    matches!(effect, Effect::Money | Effect::Delete)
}

/// Handle `act:<task>:<action>` from the device `from`. Returns false if the input
/// is not an action or refers to nothing that exists.
pub fn act(m: &mut Moment, catalog: &[Description], from: Asker, input: &str, now: u64) -> bool {
    let Some((task, action)) = input.strip_prefix("act:").and_then(|r| r.split_once(':')) else {
        return false;
    };
    m.last_activity = Some(now);
    if task == CONFIRM {
        return answer(m, from, action, now);
    }
    if action == UNDO {
        return undo(m, task, now);
    }
    let Some(t) = m.tasks.iter().find(|t| t.id == task) else {
        return false;
    };
    // A screen can only offer what the task offers; anything else is refused.
    if !t.actions.contains(&action) {
        return false;
    }
    let (id, effect) = (t.id, effect_of(catalog, t.app, action));
    match decide(effect) {
        Decision::Run => run(m, id, action, effect, now),
        Decision::AskFirst => ask(m, id, action, effect, from, now),
    }
    true
}

fn ask(m: &mut Moment, task: &'static str, action: &str, effect: Effect, from: Asker, now: u64) {
    let t = m
        .tasks
        .iter()
        .find(|t| t.id == task)
        .expect("checked")
        .clone();
    m.tasks.retain(|t| t.id != CONFIRM);
    let mut q = Task::new(CONFIRM, &format!("{action}: {}?", t.title), t.light, 9);
    // The facts exactly as the app gave them (prices and recipients are must-show).
    q.lines = t.lines.clone();
    q.lines.push(why(effect).into());
    q.actions = vec!["Confirm", "Cancel"];
    q.fits = vec![from.kind];
    q.last_touch = Some(now);
    q.due_in(now, ASK_SECS);
    m.tasks.push(q);
    m.pending = Some(Pending {
        task,
        action: action.into(),
        effect,
        on: from,
        until: now + ASK_SECS,
        shown: (t.title.clone(), t.lines.clone()),
    });
    m.cause = format!("asking before: {} {}", action.to_lowercase(), t.title);
}

fn answer(m: &mut Moment, from: Asker, answer: &str, now: u64) -> bool {
    let Some(p) = m.pending.clone() else {
        return false;
    };
    // Only the device that asked can answer, and only while the question stands.
    if p.on != from || now > p.until {
        return false;
    }
    m.pending = None;
    m.tasks.retain(|t| t.id != CONFIRM);
    let now_shows = m
        .tasks
        .iter()
        .find(|t| t.id == p.task)
        .map(|t| (t.title.clone(), t.lines.clone()));
    match (answer, now_shows) {
        ("Confirm", Some(facts)) if facts == p.shown => {
            run(m, p.task, &p.action, p.effect, now);
            true
        }
        // The app changed the facts after the question showed: the yes was for other
        // facts, so ask again with the new ones (only if the task still offers it).
        ("Confirm", Some(_)) => {
            let offered = m
                .tasks
                .iter()
                .any(|t| t.id == p.task && t.actions.contains(&p.action.as_str()));
            if offered {
                ask(m, p.task, &p.action, p.effect, p.on, now);
                m.cause = format!(
                    "the facts changed, asking again: {}",
                    p.action.to_lowercase()
                );
            } else {
                m.cause = format!("no longer offered: {}", p.action.to_lowercase());
            }
            true
        }
        _ => {
            m.cause = format!("cancelled: {}", p.action.to_lowercase());
            true
        }
    }
}

fn run(m: &mut Moment, task: &'static str, action: &str, effect: Effect, now: u64) {
    let t = m.tasks.iter_mut().find(|t| t.id == task).expect("checked");
    if m.live.contains(&t.app) {
        // A live app carries it out itself and then states the new facts; Fabric cannot
        // undo what a real app has done, so no undo is offered.
        let own = task.strip_prefix(t.app).and_then(|r| r.strip_prefix('/'));
        m.jobs.push(crate::live::Job {
            app: t.app,
            task: own.unwrap_or(task).to_string(),
            kind: crate::live::JobKind::Action(action.to_string()),
        });
        t.last_touch = Some(now);
        m.timeline.push(Entry {
            at: now,
            task,
            action: action.into(),
            effect,
            before: t.clone(),
            undone: false,
        });
        m.cause = format!("{}: {}", t.app, action.to_lowercase());
        return;
    }
    let before = t.clone();
    let out = carry_out(t.app, action, &t.title, &t.lines);
    t.title = out.title.clone();
    t.lines = out.lines;
    t.actions = if undoable(effect) { vec![UNDO] } else { vec![] };
    t.deadline = None;
    t.importance = t.importance.min(2);
    t.last_touch = Some(now);
    t.done_at = Some(now);
    m.timeline.push(Entry {
        at: now,
        task,
        action: action.into(),
        effect,
        before,
        undone: false,
    });
    m.cause = out.title;
}

fn undo(m: &mut Moment, task: &str, now: u64) -> bool {
    let Some(e) = m.timeline.iter_mut().rev().find(|e| {
        e.task == task
            && !e.undone
            && undoable(e.effect)
            && now <= e.at + UNDO_SECS
            && !m.live.contains(&e.before.app)
    }) else {
        return false;
    };
    e.undone = true;
    let mut before = e.before.clone();
    before.last_touch = Some(now);
    let action = e.action.to_lowercase();
    let refund = if e.effect == Effect::Money {
        ", refund on its way"
    } else {
        ""
    };
    match m.tasks.iter_mut().find(|t| t.id == task) {
        Some(t) => *t = before,
        None => m.tasks.push(before),
    }
    m.cause = format!("undone: {action}{refund}");
    true
}

/// Time passing: an unanswered question goes away; undo stops being offered; an offer
/// that closed says so and steps aside.
pub fn expire(m: &mut Moment, now: u64) {
    if m.pending.as_ref().is_some_and(|p| now > p.until) {
        m.pending = None;
        m.tasks.retain(|t| t.id != CONFIRM);
    }
    for e in &m.timeline {
        if !e.undone
            && now > e.at + UNDO_SECS
            && let Some(t) = m.tasks.iter_mut().find(|t| t.id == e.task)
        {
            t.actions.retain(|a| *a != UNDO);
        }
    }
    // An offer's deadline is when it closes: past it, nothing it offered can be taken, so
    // it says so and steps aside. Other deadlines (a ride's arrival, a meeting's start)
    // pass without ending anything.
    for t in &mut m.tasks {
        if t.form == "product" && t.done_at.is_none() && t.deadline.is_some_and(|d| now >= d) {
            t.deadline = None;
            t.actions.clear();
            t.lines.insert(0, "Ordering closed".into());
            t.importance = t.importance.min(1);
            t.done_at = Some(now);
        }
    }
    // Once it can no longer be undone, a finished activity is gone for good.
    m.tasks
        .retain(|t| !t.done_at.is_some_and(|d| now > d + UNDO_SECS));
}
