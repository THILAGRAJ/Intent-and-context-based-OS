//! Recorded inputs, replayed (stage D9). A scene file holds only what reaches the hub in
//! real life: apps announcing or updating tasks, activity signals and the person's inputs,
//! each at a time. Nothing in it is a screen. The engine (`moment`, `gate`, `compose`)
//! decides every screen from these, exactly as it does live, so replaying a scene tests
//! the engine, not a script.
//!
//! Format: one event per line, `<seconds>\t<kind>\t<key>=<value>...`, lists split by `|`.
//! Kinds: `notify` (an app announces a task), `update` (an app changes one), `done` (an
//! app ends one, like a call hung up), `activity` (the person is busy for `busy` seconds,
//! optionally `on` a task), `input` (a touch or words).

use crate::moment::{Moment, Task};
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

/// Task ids, app names and labels are shared, long-lived strings; each distinct one is
/// stored once.
pub fn intern(s: &str) -> &'static str {
    static SEEN: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut g = SEEN.lock().unwrap();
    let set = g.get_or_insert_with(HashSet::new);
    if let Some(&k) = set.get(s) {
        return k;
    }
    let k: &'static str = Box::leak(s.to_string().into_boxed_str());
    set.insert(k);
    k
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Notify,
    Update,
    Done,
    Activity,
    Input,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub at: u64,
    pub kind: Kind,
    pub fields: BTreeMap<String, String>,
}

pub fn parse(text: &str) -> Result<Vec<Event>, String> {
    let mut out = vec![];
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_end();
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("line {}: {what}", n + 1);
        let mut parts = line.split('\t');
        let at = parts
            .next()
            .and_then(|t| t.trim().parse().ok())
            .ok_or_else(|| bad("time"))?;
        let kind = match parts.next() {
            Some("notify") => Kind::Notify,
            Some("update") => Kind::Update,
            Some("done") => Kind::Done,
            Some("activity") => Kind::Activity,
            Some("input") => Kind::Input,
            _ => return Err(bad("kind")),
        };
        let mut fields = BTreeMap::new();
        for p in parts {
            let (k, v) = p.split_once('=').ok_or_else(|| bad("key=value"))?;
            fields.insert(k.trim().to_string(), v.to_string());
        }
        let need = match kind {
            Kind::Notify => &["id", "title"][..],
            Kind::Update | Kind::Done => &["id"][..],
            Kind::Activity => &["busy"][..],
            Kind::Input => &["from", "text"][..],
        };
        if let Some(k) = need.iter().find(|k| !fields.contains_key(**k)) {
            return Err(bad(&format!("missing {k}")));
        }
        out.push(Event { at, kind, fields });
    }
    out.sort_by_key(|e| e.at);
    Ok(out)
}

fn list(v: &str) -> Vec<&'static str> {
    v.split('|').filter(|s| !s.is_empty()).map(intern).collect()
}

/// Apply an app's facts to a task (all of them for a new task, the given ones for an
/// update).
fn patch(t: &mut Task, f: &BTreeMap<String, String>, now: u64) {
    for (k, v) in f {
        match k.as_str() {
            "title" => t.title = v.clone(),
            "app" => t.app = intern(v),
            "form" => t.form = intern(v),
            "lines" => t.lines = v.split('|').map(String::from).collect(),
            "actions" => t.actions = list(v),
            "fits" => t.fits = list(v),
            "keywords" => t.keywords = list(v),
            "about" => t.about = list(v),
            "mentions" => t.mentions = list(v),
            "image" => t.image = intern(v),
            "pieces" => t.pieces = list(v),
            "importance" => t.importance = v.parse::<u32>().unwrap_or(t.importance).min(9),
            "light" => t.light = u32::from_str_radix(v, 16).unwrap_or(t.light) & 0xff_ffff,
            "now" => t.now_level = v == "yes",
            "due" => {
                if let Ok(secs) = v.parse::<u64>() {
                    t.deadline = Some(now + secs);
                    t.window = t.window.max(secs);
                }
            }
            _ => {}
        }
    }
}

/// Feed one event to the engine at time `now`. Returns the input text for `input` events,
/// which the caller routes like any device input.
pub fn apply(m: &mut Moment, e: &Event, now: u64) -> Option<(String, String)> {
    let f = &e.fields;
    match e.kind {
        Kind::Notify => {
            let id = intern(&f["id"]);
            m.tasks.retain(|t| t.id != id);
            let mut t = Task::new(id, &f["title"], 0x7b6cff, 3);
            patch(&mut t, f, now);
            let interrupts = f.get("interrupts").is_some_and(|v| v == "yes");
            m.notify(t, interrupts, now);
        }
        Kind::Update => {
            if let Some(t) = m.tasks.iter_mut().find(|t| t.id == f["id"]) {
                patch(t, f, now);
                if let Some(title) = f.get("title") {
                    m.cause = title.to_lowercase();
                }
            }
        }
        Kind::Done => {
            if let Some(t) = m.tasks.iter().find(|t| t.id == f["id"]) {
                m.cause = format!("{} ended", t.title.to_lowercase());
                m.tasks.retain(|t| t.id != f["id"]);
            }
        }
        Kind::Activity => {
            let busy: u64 = f["busy"].parse().unwrap_or(0);
            m.busy_until = Some(now + busy);
            // Busy with a task counts as attending to it.
            if let Some(t) = f
                .get("on")
                .and_then(|id| m.tasks.iter_mut().find(|t| t.id == id))
            {
                t.last_touch = Some(now);
            }
            if let Some(what) = f.get("what") {
                m.cause = format!("you're {what}");
            }
        }
        Kind::Input => return Some((f["from"].clone(), f["text"].clone())),
    }
    None
}

/// A recorded scene by name.
pub fn scene(name: &str) -> Option<Vec<Event>> {
    let text = match name {
        "cab-ride" => include_str!("../scenes/cab-ride.events"),
        "evening" => include_str!("../scenes/evening.events"),
        "morning" => include_str!("../scenes/morning.events"),
        _ => return None,
    };
    Some(parse(text).expect("recorded scenes parse"))
}

#[cfg(test)]
/// The engine's Moment after the events at time 0 of a scene, starting at `now`.
pub fn opening(name: &str, now: u64) -> Moment {
    let mut m = Moment::default();
    for e in scene(name).unwrap().iter().filter(|e| e.at == 0) {
        apply(&mut m, e, now);
    }
    m
}
