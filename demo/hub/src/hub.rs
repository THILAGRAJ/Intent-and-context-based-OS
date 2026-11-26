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
    /// What this device shows, kept so its screen changes only in clear steps.
    calm: crate::calm::Calm,
}

pub struct Hub {
    inner: Mutex<Inner>,
    /// Tool calls sent to devices, waiting for their answers (kept apart from `inner`, so
    /// the hub is never locked while a device answers).
    calls: Mutex<Calls>,
    answered: std::sync::Condvar,
}

#[derive(Default)]
struct Calls {
    next: u32,
    waiting: std::collections::HashMap<u32, Option<crate::live::Reply>>,
    /// Each tool's last status, so a change (a permission given, a phone gone) is logged
    /// once. Never the answer itself: it is the person's.
    last: std::collections::HashMap<String, u16>,
}

/// How long a device may take to answer a tool call.
const CALL_SECS: u64 = 10;

struct Inner {
    /// Every validated app description; it decides what each action does.
    catalog: Vec<crate::apps::describe::Description>,
    next_id: u64,
    devices: Vec<Device>,
    moment: Moment,
    /// Where jobs for live apps go (the runner), once apps are live.
    jobs: Option<std::sync::mpsc::Sender<crate::live::Job>>,
}

impl Hub {
    pub fn new(moment: Moment) -> Self {
        Hub {
            inner: Mutex::new(Inner {
                catalog: crate::apps::catalog(),
                next_id: 0,
                devices: vec![],
                moment,
                jobs: None,
            }),
            calls: Mutex::new(Calls::default()),
            answered: std::sync::Condvar::new(),
        }
    }

    /// A device's answer to a tool call; an answer nobody waits for is dropped.
    pub fn answer(&self, id: u32, status: u16, body: String) {
        let mut c = self.calls.lock().unwrap();
        if let Some(slot) = c.waiting.get_mut(&id) {
            *slot = Some(crate::live::Reply {
                status,
                body,
                ..Default::default()
            });
            self.answered.notify_all();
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
                calm: Default::default(),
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
        let t = now();
        // While a sign-in question waits for its answer, plain words are not taken at all:
        // a sign-in must arrive sealed, and a key typed in the open is never echoed.
        if !text.starts_with("touch:")
            && (g.moment.answering(t).is_some() || crate::live::looks_secret(text))
        {
            g.moment.cause = "sign-ins are typed in their own sealed field".into();
            Self::refresh(&mut g);
            return false;
        }
        let known = g.moment.apply_input(from, text, t);
        // Words to a live app's activity go to the app too; it may only draft from them.
        if known && !text.starts_with("touch:") {
            let task = g.moment.resolve(text).map(|i| g.moment.tasks[i].clone());
            if let Some(task) = task.filter(|k| g.moment.live.contains(&k.app)) {
                let own = task
                    .id
                    .strip_prefix(task.app)
                    .and_then(|r| r.strip_prefix('/'));
                g.moment.jobs.push(crate::live::Job {
                    app: task.app,
                    task: own.unwrap_or(task.id).to_string(),
                    kind: crate::live::JobKind::Words(text.to_string()),
                });
            }
        }
        if !known {
            g.moment.cause = format!("you said \"{text}\" on your {from}");
        }
        Self::refresh(&mut g);
        known
    }

    /// The person's sealed answer to a live app's sign-in question. It is taken only if
    /// that question is on screen and the person touched it in the last two minutes, and
    /// it goes to the app still sealed.
    pub fn sealed(&self, task: &str, data: Vec<u8>) -> bool {
        let mut g = self.inner.lock().unwrap();
        let Some((app, ask)) = g.moment.answering(now()).filter(|(_, ask)| *ask == task) else {
            return false;
        };
        g.moment.jobs.push(crate::live::Job {
            app,
            task: crate::live::SIGN_IN.into(),
            kind: crate::live::JobKind::SignIn(data),
        });
        if let Some(q) = g.moment.tasks.iter_mut().find(|q| q.id == ask) {
            q.last_touch = None;
        }
        g.moment.cause = format!("checking your sign-in with {app}");
        Self::refresh(&mut g);
        true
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

    /// Whether any device is linked.
    pub fn watched(&self) -> bool {
        !self.inner.lock().unwrap().devices.is_empty()
    }

    /// Make apps live: their descriptions join the catalog (only if valid) and jobs for
    /// them go to `jobs`.
    pub fn go_live(
        &self,
        descriptions: Vec<crate::apps::describe::Description>,
        jobs: std::sync::mpsc::Sender<crate::live::Job>,
    ) {
        let mut g = self.inner.lock().unwrap();
        for d in descriptions {
            match crate::apps::describe::validate(d) {
                Ok(d) => {
                    g.moment.live.push(crate::replay::intern(d.app));
                    g.catalog.retain(|c| c.app != d.app);
                    g.catalog.push(d);
                }
                Err(e) => eprintln!("live app description refused: {e:?}"),
            }
        }
        g.jobs = Some(jobs);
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
        // Jobs leave first, so a live app starts on them while screens are sent.
        if let Some(tx) = &g.jobs {
            for j in g.moment.jobs.drain(..) {
                let _ = tx.send(j);
            }
        }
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
                let screen = to_link_calm(s, &d.kind, moment, t, &mut d.calm);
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

/// A composed screen as the link message a device draws from, without memory of what
/// the device showed before.
#[cfg(test)]
pub fn to_link(s: &compose::Screen, kind: &str, m: &Moment, now: u64) -> Screen {
    to_link_calm(s, kind, m, now, &mut crate::calm::Calm::default())
}

/// A composed screen as the link message a device draws from. The scheduler's wanted
/// arrangement goes through the device's `calm`, so the screen changes in clear steps.
pub fn to_link_calm(
    s: &compose::Screen,
    kind: &str,
    m: &Moment,
    now: u64,
    calm: &mut crate::calm::Calm,
) -> Screen {
    use crate::calm::Slot;
    let task = |id: &str| m.tasks.iter().find(|t| t.id == id);
    let all: Vec<&crate::moment::Task> = std::iter::once(s.leader)
        .chain(s.rest.iter().map(|p| p.task))
        .filter_map(task)
        .collect();
    let share = crate::space::shares(&all, kind, now);
    let parts = crate::scene::parts(&all, &share);
    let want: Vec<Slot> = all
        .iter()
        .zip(&parts)
        .zip(&share)
        .filter_map(|((t, p), &share)| {
            p.as_ref().map(|p| Slot {
                id: t.id,
                role: p.role,
                share,
            })
        })
        .collect();
    let slots = calm.settle(want, m, now);
    let shown: Vec<&crate::moment::Task> = slots.iter().filter_map(|s| task(s.id)).collect();
    let Some(&leader) = shown.first() else {
        return Screen::default();
    };
    let notes = crate::weave::notes(&shown, now);
    let depth_of = |id: &str| s.rest.iter().find(|p| p.task == id);
    let item = |slot: &Slot, depth: u8| {
        let t = task(slot.id).expect("shown task exists");
        let part = crate::scene::Part {
            role: slot.role,
            near: (slot.role != fabric_link::Role::Lead
                && t.done_at.is_none()
                && crate::scene::featured_in(t, leader))
            .then_some(leader.id),
        };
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
            leads_on: depth_of(t.id)
                .and_then(|p| p.leads_on.clone())
                .unwrap_or_default(),
            form: t.form.into(),
            share: slot.share,
            role: slot.role as u8,
            near: part.near.unwrap_or_default().into(),
            note: notes.get(t.id).cloned().unwrap_or_default(),
            image: t.image.into(),
            pieces: crate::scene::pieces(t, &part, now)
                .into_iter()
                .map(String::from)
                .collect(),
            heat: crate::scene::heat(t, m, leader, now),
            app: t.app.into(),
            route: t.route.clone(),
        }
    };
    Screen {
        leader: item(&slots[0], 0),
        rest: slots[1..]
            .iter()
            .enumerate()
            .map(|(n, slot)| item(slot, (n + 1).min(255) as u8))
            .collect(),
        held: s.held.min(u16::MAX as usize) as u16,
        cause: m.cause.clone(),
    }
}

impl crate::live::Sink for Hub {
    fn changes(&self, app: &'static str, changes: Vec<crate::live::Change>) {
        let mut g = self.inner.lock().unwrap();
        g.moment.show(app, &changes, now());
        Self::refresh(&mut g);
    }
}

impl crate::live::Devices for Hub {
    /// Call a tool on the first linked device of `kind`, and wait for its answer.
    fn call(
        &self,
        kind: &str,
        tool: &str,
        args: Vec<(String, String)>,
    ) -> Result<crate::live::Reply, String> {
        let id = {
            let mut c = self.calls.lock().unwrap();
            c.next = c.next.wrapping_add(1);
            let id = c.next;
            c.waiting.insert(id, None);
            id
        };
        let sent = {
            let mut g = self.inner.lock().unwrap();
            let msg = Msg::Call {
                id,
                tool: tool.into(),
                args,
            };
            g.devices
                .iter_mut()
                .find(|d| d.kind == kind)
                .map(|d| send(&mut d.stream, &msg).is_ok())
        };
        let c = self.calls.lock().unwrap();
        let wait = std::time::Duration::from_secs(if sent == Some(true) { CALL_SECS } else { 0 });
        let (mut c, _) = self
            .answered
            .wait_timeout_while(c, wait, |c| c.waiting.get(&id).is_some_and(Option::is_none))
            .unwrap();
        let r = c.waiting.remove(&id).flatten();
        if sent != Some(true) {
            return Err(format!("no {kind} linked"));
        }
        let status = r.as_ref().map_or(0, |r| r.status);
        if c.last.insert(format!("{kind}/{tool}"), status) != Some(status) {
            // The emulator test waits for these lines.
            println!("{kind} tool {tool}: {status}");
        }
        r.ok_or_else(|| format!("the {kind} did not answer"))
    }
}
