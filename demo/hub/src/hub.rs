//! The ensemble: every device linked to the hub, the live Moment, and sending each
//! device its own composed screen over the Fabric link.

use crate::compose::{self, Device as Slot, compose};
use crate::moment::Moment;
use fabric_link::{Item, Msg, Screen, send};
use fabric_secure::SecureWriter;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const KINDS: [&str; 5] = ["phone", "watch", "tv", "tablet", "laptop"];

pub fn valid_kind(k: &str) -> bool {
    KINDS.contains(&k)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

struct Device {
    id: u64,
    kind: String,
    /// The device's paired public key, so the link closes if it is unpaired.
    key: [u8; 32],
    stream: SecureWriter,
    /// Pictures this device already has.
    images: std::collections::HashSet<String>,
}

pub struct Hub {
    inner: Mutex<Inner>,
}

struct Inner {
    /// Every validated app description; it decides what each action does.
    catalog: Vec<crate::apps::describe::Description>,
    next_id: u64,
    devices: Vec<Device>,
    moment: Moment,
}

impl Hub {
    pub fn new(moment: Moment) -> Self {
        Hub {
            inner: Mutex::new(Inner {
                catalog: crate::apps::catalog(),
                next_id: 0,
                devices: vec![],
                moment,
            }),
        }
    }

    /// Add a linked device (its stream already has a write timeout), welcome it and
    /// recompose every screen.
    pub fn join(&self, kind: &str, key: [u8; 32], mut stream: SecureWriter) -> u64 {
        let mut g = self.inner.lock().unwrap();
        g.next_id += 1;
        let id = g.next_id;
        if send(&mut stream, &Msg::Welcome { id }).is_ok() {
            let kind = kind.to_string();
            g.devices.push(Device {
                id,
                kind,
                key,
                stream,
                images: Default::default(),
            });
        }
        Self::refresh(&mut g);
        id
    }

    /// Close the link of every device whose key is no longer on the paired list.
    pub fn keep_paired(&self, paired: &[[u8; 32]]) {
        let mut g = self.inner.lock().unwrap();
        let before = g.devices.len();
        g.devices.retain(|d| {
            let ok = paired.contains(&d.key);
            if !ok {
                println!("device unpaired: {}", d.kind);
                let _ = d.stream.stream().shutdown(std::net::Shutdown::Both);
            }
            ok
        });
        if g.devices.len() != before {
            Self::refresh(&mut g);
        }
    }

    pub fn leave(&self, id: u64) {
        let mut g = self.inner.lock().unwrap();
        g.devices.retain(|d| d.id != id);
        Self::refresh(&mut g);
    }

    /// An input from one device (`id` is its link; 0 for a recorded input) changes the
    /// Moment; every screen is recomposed. Returns whether the input referred to a known task.
    pub fn input(&self, id: u64, from: &str, text: &str) -> bool {
        let mut g = self.inner.lock().unwrap();
        if text.starts_with("act:") {
            let kind = KINDS
                .iter()
                .find(|k| **k == from)
                .copied()
                .unwrap_or("phone");
            let g = &mut *g;
            let asker = crate::actions::Asker { kind, id };
            let done = crate::actions::act(&mut g.moment, &g.catalog, asker, text, now());
            Self::refresh(g);
            return done;
        }
        let known = g.moment.apply_input(from, text, now());
        if !known {
            g.moment.cause = format!("you said \"{text}\" on your {from}");
        }
        Self::refresh(&mut g);
        known
    }

    /// One recorded input. Touches and words go through the same path as a device's.
    pub fn replay(&self, e: &crate::replay::Event) {
        let mut g = self.inner.lock().unwrap();
        if let Some((from, text)) = crate::replay::apply(&mut g.moment, e, now()) {
            drop(g);
            self.input(0, &from, &text);
            return;
        }
        Self::refresh(&mut g);
    }

    /// What to ask the AI composer about the moment now: the prompt and the linked kinds.
    pub fn ai_prompt(&self) -> Option<(String, Vec<String>)> {
        let g = self.inner.lock().unwrap();
        let mut kinds: Vec<String> = g.devices.iter().map(|d| d.kind.clone()).collect();
        kinds.sort();
        kinds.dedup();
        if kinds.is_empty() || g.moment.tasks.is_empty() {
            return None;
        }
        Some((crate::ai::prompt(&g.moment, &kinds, now()), kinds))
    }

    /// The model's answer: used only if it passes the rules, then screens are recomposed.
    pub fn ai_answer(&self, answer: &str, kinds: &[String]) -> bool {
        let mut g = self.inner.lock().unwrap();
        let t = now();
        let Some(s) = crate::ai::validate(answer, &g.moment, kinds, t) else {
            return false;
        };
        let changed = g.moment.suggestion.as_ref().map(|o| &o.leaders) != Some(&s.leaders);
        if changed && !s.why.is_empty() {
            g.moment.cause = format!("suggested: {}", s.why);
        }
        g.moment.suggestion = Some(s);
        Self::refresh(&mut g);
        true
    }

    /// Live facts from an app connection; screens are recomposed if the task is here.
    pub fn apply(&self, u: &crate::apps::Update) {
        let mut g = self.inner.lock().unwrap();
        if g.moment.apply(u, now()) {
            Self::refresh(&mut g);
        }
    }

    /// Periodic recompose: deadlines move on their own, and held tasks come in at a
    /// natural break.
    pub fn tick(&self) {
        let mut g = self.inner.lock().unwrap();
        crate::gate::release(&mut g.moment, now());
        crate::actions::expire(&mut g.moment, now());
        Self::refresh(&mut g);
    }

    /// Compose for the current ensemble and send each device its screen.
    /// Devices that fail are dropped and the rest are composed again without them.
    fn refresh(g: &mut Inner) {
        loop {
            let t = now();
            let slots: Vec<Slot> = g
                .devices
                .iter()
                .map(|d| Slot {
                    id: d.id,
                    kind: d.kind.clone(),
                })
                .collect();
            let screens = compose(&g.moment, &slots, t);
            let before = g.devices.len();
            let moment = &g.moment;
            g.devices.retain_mut(|d| {
                let Some(s) = screens.iter().find(|s| s.device == d.id) else {
                    return true;
                };
                let screen = to_link(s, &d.kind, moment, t);
                send_images(d, &screen).is_ok() && send(&mut d.stream, &Msg::Screen(screen)).is_ok()
            });
            if g.devices.len() == before {
                return;
            }
        }
    }
}

/// Pictures one device is sent at most, which bounds the memory they take there.
const MAX_IMAGES: usize = 32;

/// Send a device the pictures on `screen` it does not have yet.
fn send_images(d: &mut Device, screen: &Screen) -> std::io::Result<()> {
    for i in std::iter::once(&screen.leader).chain(&screen.rest) {
        // A device holds a bounded number of pictures; past that, activities show without.
        if i.image.is_empty()
            || i.share == 0
            || d.images.contains(&i.image)
            || d.images.len() >= MAX_IMAGES
        {
            continue;
        }
        // A picture too large for one frame is left out; the screen still shows.
        if let Some(data) = crate::images::get(&i.image)
            .filter(|d| d.len() + i.image.len() + 64 < fabric_link::MAX_FRAME)
        {
            send(
                &mut d.stream,
                &Msg::Image {
                    name: i.image.clone(),
                    data: data.to_vec(),
                },
            )?;
            d.images.insert(i.image.clone());
        }
    }
    Ok(())
}

/// A composed screen as the link message a device draws from.
pub fn to_link(s: &compose::Screen, kind: &str, m: &Moment, now: u64) -> Screen {
    let task = |id: &str| {
        m.tasks
            .iter()
            .find(|t| t.id == id)
            .expect("composed task exists")
    };
    let all: Vec<&crate::moment::Task> = std::iter::once(s.leader)
        .chain(s.rest.iter().map(|p| p.task))
        .map(task)
        .collect();
    let share = crate::space::shares(&all, kind, now);
    let share_of = |id: &str| all.iter().position(|t| t.id == id).map_or(0, |i| share[i]);
    let parts = crate::scene::parts(&all, &share, now);
    let shown: Vec<&crate::moment::Task> = all
        .iter()
        .zip(&parts)
        .filter(|(_, p)| p.is_some())
        .map(|(t, _)| *t)
        .collect();
    let notes = crate::weave::notes(&shown, now);
    let item = |id: &str, depth: u8, leads_on: Option<&String>| {
        let t = task(id);
        let part = all
            .iter()
            .position(|x| x.id == id)
            .and_then(|i| parts[i].clone());
        Item {
            id: t.id.into(),
            title: t.title.clone(),
            lines: t.lines.clone(),
            actions: t.actions.iter().map(|a| a.to_string()).collect(),
            light: t.light,
            deadline_in: t
                .deadline
                .map(|d| d.saturating_sub(now).min(u32::MAX as u64 - 1) as u32),
            window: t.window.min(u32::MAX as u64) as u32,
            depth,
            leads_on: leads_on.cloned().unwrap_or_default(),
            form: t.form.into(),
            share: share_of(id),
            role: part.as_ref().map_or(fabric_link::Role::Line, |p| p.role) as u8,
            near: part.and_then(|p| p.near).unwrap_or_default().into(),
            note: notes.get(t.id).cloned().unwrap_or_default(),
            image: t.image.into(),
        }
    };
    Screen {
        leader: item(s.leader, 0, None),
        rest: s
            .rest
            .iter()
            .map(|p| item(p.task, p.depth.min(255) as u8, p.leads_on.as_ref()))
            .collect(),
        held: s.held.min(u16::MAX as usize) as u16,
        cause: m.cause.clone(),
    }
}
