//! Fabric demo device (stages D3 to D6): the device core shared by every device program.
//! The `fabric-device` program runs it on Linux (native panel or simulator); the Android
//! app (`demo/android`) runs the same core inside a thin Android shell.
//!
//! Joins the hub over the Fabric link, draws every screen it receives with the shared Rust
//! renderer, animates changes of leader (blur and refocus) and touches (a ripple from the
//! touch point), keeps countdowns running between screens from the hub, and sends touches
//! and typed words back to the hub.

pub mod display;
mod http;
pub mod sim;

pub use display::{Display, Fit, Native};
use fabric_link::{Item, Msg, Screen, recv, send};
use fabric_render::canvas::Canvas;
use fabric_render::scene::{layout_from, paint};
use fabric_render::shape::Shape;
use fabric_render::ui::Images;
use fabric_render::ui::Ui;
use fabric_render::{ASK, Hit, draw_at, logical_size, prompt_at};
use fabric_secure::{Keypair, SecureWriter, connect, keyring};
pub use sim::{Event, Sim};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const TRANSITION: Duration = Duration::from_millis(420);
const RIPPLE: Duration = Duration::from_millis(500);
/// Items further back moving or arriving: a short cross-fade, no blur.
const SETTLE: Duration = Duration::from_millis(240);
/// How long activities take to grow, shrink and move to their new places (phones).
const MORPH: Duration = Duration::from_millis(1200);

/// Activities moving between layouts: each from where it was to where it goes. One that
/// is leaving shrinks to nothing; one arriving grows from nothing.
struct Morph {
    moves: Vec<(Item, Shape, Shape)>,
    start: Instant,
}

pub type Link = Arc<Mutex<Option<SecureWriter>>>;

/// This device's key and the public key of the hub it is paired with.
pub struct Pairing {
    pub me: Keypair,
    pub hub: [u8; 32],
}

impl Pairing {
    /// The pairing `fabric-keys pair` made, from its folder.
    pub fn load(keys: &std::path::Path) -> std::io::Result<Pairing> {
        keyring::device_key(keys)
            .and_then(|me| {
                Ok(Pairing {
                    me,
                    hub: keyring::hub_public(keys)?,
                })
            })
            .map_err(|e| {
                std::io::Error::other(format!(
                    "not paired with a hub ({} : {e}); pair with `fabric-keys pair`",
                    keys.display()
                ))
            })
    }
}

/// Keep a link to the hub open, reconnecting when it drops; incoming messages go to `tx`.
pub fn connect_forever(hub: String, pairing: Pairing, kind: String, link: Link, tx: Sender<Msg>) {
    thread::spawn(move || {
        loop {
            let secure = TcpStream::connect(&hub).and_then(|s| {
                s.set_read_timeout(Some(Duration::from_secs(5)))?;
                s.set_write_timeout(Some(Duration::from_secs(2)))?;
                connect(s, &pairing.me, &pairing.hub)
            });
            match &secure {
                Err(e) => eprintln!("fabric: no secure link to the hub at {hub}: {e}"),
                Ok((r, _)) => {
                    let _ = r.stream().set_read_timeout(None);
                }
            }
            if let Ok((mut r, mut w)) = secure {
                let (lw, lh) = logical_size(&kind);
                let hello = Msg::Hello {
                    kind: kind.clone(),
                    width: lw as u16,
                    height: lh as u16,
                };
                if send(&mut w, &hello).is_ok() {
                    *link.lock().unwrap() = Some(w);
                    while let Ok(m) = recv(&mut r) {
                        if tx.send(m).is_err() {
                            return;
                        }
                    }
                    *link.lock().unwrap() = None;
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

struct Transition {
    from: Canvas,
    from_blur: Canvas,
    to_blur: Canvas,
    start: Instant,
    length: Duration,
}

pub struct App {
    kind: String,
    /// Device pixels per logical pixel in `frame` (touches and hits stay logical).
    scale: i32,
    screen: Option<Screen>,
    typed: String,
    hits: Vec<Hit>,
    /// The hits changed since the display was last told.
    new_targets: bool,
    frame: Canvas,
    transition: Option<Transition>,
    ripple: Option<(i32, i32, Instant)>,
    dirty: bool,
    /// When the current screen arrived, and how many whole seconds of countdown since
    /// then are already drawn.
    received: Instant,
    drawn_secs: u32,
    /// The on-screen keyboard should open (true) or close (false).
    keyboard: Option<bool>,
    /// The device's own setup prompt, shown while it has no screen from a hub.
    prompt: Vec<String>,
    /// Phones: where each shown activity is now, and the move under way, if any.
    places: Vec<(Item, Shape)>,
    morph: Option<Morph>,
    /// Pictures received from the hub, by name.
    images: Images,
    /// Whether to draw costly effects while things move; turned off if moving frames take
    /// too long here. A still screen always draws them.
    effects: bool,
    /// Slow frames in a row.
    slow: u32,
    /// The paired hub's public key, so a sign-in can be sealed to it.
    hub: Option<[u8; 32]>,
    /// A sign-in being typed for this question: it never joins `typed`, is shown only as
    /// dots, and is sealed to the hub and wiped as soon as Enter is pressed.
    sealing: Option<(String, Vec<u8>)>,
    /// A sealed sign-in ready to go to the hub.
    sealed: Option<Msg>,
    /// What this device itself offers the hub (a phone's calendar and alarms).
    tools: Option<Box<dyn Tools>>,
}

/// The tools a device offers the hub: each call gets an HTTP-like status and a JSON body.
/// The device only answers; the hub's rules decide when a tool is called.
pub trait Tools {
    fn call(&mut self, tool: &str, args: &[(String, String)]) -> (u16, String);
}

/// A frame slower than this, many times in a row, turns costly effects off.
const SLOW_FRAME: Duration = Duration::from_millis(45);
const SLOW_RUN: u32 = 12;

impl App {
    pub fn new(kind: String) -> Self {
        let size = logical_size(&kind);
        App::with_size(kind, size, 1)
    }

    /// An app drawing a `logical` screen at `scale` device pixels per logical pixel, for
    /// panels whose shape and density are known (phones).
    pub fn with_size(kind: String, logical: (i32, i32), scale: i32) -> Self {
        let scale = scale.clamp(1, fabric_render::font::MAX_SCALE);
        let mut frame = Canvas::new(logical.0 * scale, logical.1 * scale);
        frame.backdrop(0x5aa9ff);
        App {
            kind,
            scale,
            screen: None,
            typed: String::new(),
            hits: vec![],
            new_targets: false,
            frame,
            transition: None,
            ripple: None,
            dirty: true,
            received: Instant::now(),
            drawn_secs: 0,
            keyboard: None,
            prompt: vec![],
            places: vec![],
            morph: None,
            images: Images::new(),
            effects: true,
            slow: 0,
            hub: None,
            sealing: None,
            sealed: None,
            tools: None,
        }
    }

    /// Show screens and send inputs forever.
    pub fn run(mut self, screen: &mut dyn Display, link: &Link, rx: &Receiver<Msg>) {
        loop {
            while let Ok(m) = rx.try_recv() {
                if let Msg::Call { id, tool, args } = m {
                    let (status, body) = match self.tools.as_mut() {
                        Some(t) => t.call(&tool, &args),
                        None => (404, "{}".into()),
                    };
                    if let Some(s) = link.lock().unwrap().as_mut() {
                        let _ = send(s, &Msg::Answer { id, status, body });
                    }
                    continue;
                }
                self.on_msg(m);
            }
            while let Some(e) = screen.poll() {
                let out = self.on_event(e).map(|text| Msg::Input { text });
                for m in out.into_iter().chain(self.sealed.take()) {
                    if let Some(s) = link.lock().unwrap().as_mut() {
                        let _ = send(s, &m);
                    }
                }
            }
            if let Some(show) = self.keyboard.take() {
                screen.keyboard(show);
            }
            let started = Instant::now();
            let frame = self.next_frame(started);
            self.pace(started.elapsed());
            if let Some(out) = frame {
                screen.present(&out);
                if std::mem::take(&mut self.new_targets) {
                    screen.targets(&self.hits);
                }
            }
            thread::sleep(Duration::from_millis(33));
        }
    }

    /// How long the last frame took to draw. A device that keeps falling behind drops
    /// glow and blur while things move, so weaker hardware stays smooth; each screen
    /// still settles with its full light and depth.
    pub fn pace(&mut self, took: Duration) {
        if !self.effects || self.morph.is_none() && self.transition.is_none() {
            return;
        }
        self.slow = if took > SLOW_FRAME { self.slow + 1 } else { 0 };
        if self.slow >= SLOW_RUN {
            self.effects = false;
            self.redraw();
        }
    }

    /// Whether costly effects are still drawn while things move.
    pub fn effects(&self) -> bool {
        self.effects
    }

    /// A new screen or picture from the hub. A new leader starts a blur-and-refocus
    /// transition.
    pub fn on_msg(&mut self, m: Msg) {
        let s = match m {
            Msg::Screen(s) => s,
            Msg::Image { name, data } => {
                if let Some(img) = fabric_render::image::decode(&data) {
                    self.images.insert(name, img);
                    self.redraw();
                }
                return;
            }
            _ => return,
        };
        let new_leader = self
            .screen
            .as_ref()
            .is_some_and(|old| old.leader.id != s.leader.id);
        let ids = |s: &Screen| s.rest.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        let rest_moved = self
            .screen
            .as_ref()
            .is_some_and(|old| ids(old) != ids(&s) || old.held != s.held);
        if fabric_render::shares_screen(&self.kind) {
            // Every change is drawn by the activities themselves: the ones whose place
            // changed move there, a riser grows from its own place into the stage, and
            // the rest of the screen holds still. Nothing fades or blurs the whole screen.
            self.rearrange(&s, Instant::now());
            self.screen = Some(s);
            self.received = Instant::now();
            self.drawn_secs = 0;
            self.redraw();
            return;
        }
        let from = self.frame.clone();
        self.screen = Some(s);
        self.received = Instant::now();
        self.drawn_secs = 0;
        self.redraw();
        if new_leader {
            let (mut from_blur, mut to_blur) = (from.clone(), self.frame.clone());
            from_blur.blur(10 * self.scale);
            to_blur.blur(10 * self.scale);
            self.transition = Some(Transition {
                from,
                from_blur,
                to_blur,
                start: Instant::now(),
                length: TRANSITION,
            });
        } else if rest_moved {
            self.transition = Some(Transition {
                from_blur: from.clone(),
                to_blur: self.frame.clone(),
                from,
                start: Instant::now(),
                length: SETTLE,
            });
        }
    }

    /// Phones: work out where each activity goes for the new screen and start moving
    /// everything there from where it is now.
    fn rearrange(&mut self, s: &Screen, now: Instant) {
        let (w, h) = (self.frame.w / self.scale, self.frame.h / self.scale);
        let all: Vec<&Item> = std::iter::once(&s.leader).chain(&s.rest).collect();
        let before: Vec<(String, Shape)> = self
            .places
            .iter()
            .map(|(i, p)| (i.id.clone(), p.clone()))
            .collect();
        let to: Vec<(Item, Shape)> = layout_from(s, w, h, &before)
            .into_iter()
            .filter_map(|(id, r)| all.iter().find(|i| i.id == id).map(|i| ((*i).clone(), r)))
            .collect();
        let now_at = self.current_places(now);
        // A newcomer grows out of its own spot; one that leaves shrinks into its own.
        let mut moves: Vec<(Item, Shape, Shape)> = to
            .iter()
            .map(|(i, r)| {
                let from = now_at
                    .iter()
                    .find(|(o, _)| o.id == i.id)
                    .map_or_else(|| r.seed(), |(_, f)| f.clone());
                (i.clone(), from, r.clone())
            })
            .collect();
        for (o, f) in now_at {
            if !to.iter().any(|(i, _)| i.id == o.id) {
                let gone = f.seed();
                moves.push((o, f, gone));
            }
        }
        let changed = moves.iter().any(|(_, a, b)| a != b);
        self.places = to;
        self.morph = changed.then_some(Morph { moves, start: now });
    }

    /// Where each activity is at `now`, part way through a move or settled.
    fn current_places(&self, now: Instant) -> Vec<(Item, Shape)> {
        match &self.morph {
            Some(m) if now - m.start < MORPH => {
                let t = (now - m.start).as_secs_f32() / MORPH.as_secs_f32();
                // Eased out: a move already under way when the next moment arrives carries
                // on from where it is at the speed it has, so steady growth looks steady.
                // Ease in and out: a change starts gently, moves, and settles softly.
                let ease = if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                };
                m.moves
                    .iter()
                    .map(|(i, a, b)| (i.clone(), a.lerp(b, ease)))
                    .filter(|(_, r)| !r.is_empty())
                    .collect()
            }
            _ => self.places.clone(),
        }
    }

    /// The hub this device is paired with, so sign-ins can be sealed to it.
    pub fn set_hub(&mut self, key: [u8; 32]) {
        self.hub = Some(key);
    }

    /// Offer this device's own tools to the hub.
    pub fn set_tools(&mut self, tools: Box<dyn Tools>) {
        self.tools = Some(tools);
    }

    /// A sealed sign-in to send to the hub, once the person pressed Enter.
    pub fn take_sealed(&mut self) -> Option<Msg> {
        self.sealed.take()
    }

    /// Whether `id` on the current screen is an app's sign-in question.
    fn asks(&self, id: &str) -> bool {
        let s = self.screen.as_ref();
        s.into_iter()
            .flat_map(|s| std::iter::once(&s.leader).chain(&s.rest))
            .any(|i| i.id == id && i.form == "ask")
    }

    /// Stop typing a sign-in, wiping what was typed.
    fn stop_sealing(&mut self) {
        if let Some((_, mut secret)) = self.sealing.take() {
            wipe(&mut secret);
        }
    }

    /// What the typing bar shows: the words, or one dot per character of a sign-in.
    fn bar(&self) -> String {
        match &self.sealing {
            Some((_, secret)) => "•".repeat(String::from_utf8_lossy(secret).chars().count()),
            None => self.typed.clone(),
        }
    }

    /// A key while a sign-in is being typed: kept apart, never in `typed`.
    fn seal_key(&mut self, k: &str) {
        match k {
            "Enter" => {
                self.keyboard = Some(false);
                if let (Some((task, mut secret)), Some(hub)) = (self.sealing.take(), self.hub) {
                    let app = task.split('/').next().unwrap_or("");
                    if let Ok(data) = fabric_secure::seal::seal(&hub, app, &secret) {
                        self.sealed = Some(Msg::Sealed { task, data });
                    }
                    wipe(&mut secret);
                }
            }
            "Backspace" => {
                if let Some((_, secret)) = &mut self.sealing {
                    let mut t = String::from_utf8(std::mem::take(secret)).unwrap_or_default();
                    t.pop();
                    *secret = t.into_bytes();
                }
            }
            _ if k.chars().count() == 1 => {
                if let Some((_, secret)) = &mut self.sealing
                    && secret.len() < 512
                {
                    secret.extend_from_slice(k.as_bytes());
                }
            }
            _ => {}
        }
        self.redraw();
    }

    /// Touches and keys. Returns the input to send to the hub, if any.
    pub fn on_event(&mut self, e: Event) -> Option<String> {
        if let Event::Key(k) = &e
            && self.sealing.is_some()
        {
            self.seal_key(k);
            return None;
        }
        match e {
            Event::Touch(x, y) => {
                self.ripple = Some((x, y, Instant::now()));
                let input = self
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.contains(x, y))
                    .map(|h| h.input.clone());
                self.stop_sealing();
                // Touching an app's sign-in question opens a sealed field for its answer.
                if let Some(id) = input.as_deref().and_then(|i| i.strip_prefix("touch:"))
                    && self.hub.is_some()
                    && self.asks(id)
                {
                    self.sealing = Some((id.to_string(), Vec::new()));
                    self.keyboard = Some(true);
                    self.redraw();
                }
                // Tapping Ask opens the keyboard; it is not an input for the hub.
                if input.as_deref() == Some(ASK) {
                    self.keyboard = Some(true);
                    return None;
                }
                input
            }
            Event::Key(k) => {
                let out = match k.as_str() {
                    "Enter" => {
                        self.keyboard = Some(false);
                        Some(std::mem::take(&mut self.typed)).filter(|t| !t.trim().is_empty())
                    }
                    "Backspace" => {
                        self.typed.pop();
                        None
                    }
                    _ if k.chars().count() == 1 && self.typed.len() < 200 => {
                        self.typed.push_str(&k);
                        None
                    }
                    _ => None,
                };
                self.redraw();
                out
            }
        }
    }

    /// Show the device's own setup prompt (only while there is no screen from a hub).
    pub fn set_prompt(&mut self, lines: &[&str]) {
        self.prompt = lines.iter().map(|l| l.to_string()).collect();
        self.redraw();
    }

    /// One pass without a hub: show the prompt, take touches and keys. Returns the words
    /// the person entered, if they pressed Enter.
    pub fn step_local(&mut self, screen: &mut dyn Display) -> Option<String> {
        let mut entered = None;
        while let Some(e) = screen.poll() {
            if let Some(text) = self.on_event(e) {
                entered = Some(text);
            }
        }
        if let Some(show) = self.keyboard.take() {
            screen.keyboard(show);
        }
        if let Some(out) = self.next_frame(Instant::now()) {
            screen.present(&out);
            if std::mem::take(&mut self.new_targets) {
                screen.targets(&self.hits);
            }
        }
        entered
    }

    fn redraw(&mut self) {
        if self.screen.is_none() && !self.prompt.is_empty() {
            let bar = self.bar();
            self.hits = prompt_at(&mut self.frame, self.scale, &self.prompt, &bar);
            self.new_targets = true;
            self.dirty = true;
        }
        if let Some(s) = &self.screen {
            let s = aged(s, self.drawn_secs);
            if fabric_render::shares_screen(&self.kind) {
                self.draw_places(&s, Instant::now());
            } else {
                let bar = self.bar();
                self.hits = draw_at(&mut self.frame, &self.kind, self.scale, &s, &bar);
            }
            self.new_targets = true;
            self.dirty = true;
        }
    }

    /// Phones: draw every activity where it is at `now`, counting down from `s`.
    fn draw_places(&mut self, s: &Screen, now: Instant) {
        let secs = self.drawn_secs;
        let placed: Vec<(Item, Shape)> = self
            .current_places(now)
            .into_iter()
            .map(|(i, r)| {
                let mut i = i;
                i.deadline_in = i.deadline_in.map(|d| d.saturating_sub(secs));
                (i, r)
            })
            .collect();
        let refs: Vec<(&Item, Shape)> = placed.iter().map(|(i, r)| (i, r.clone())).collect();
        let hidden = (1 + s.rest.len()).saturating_sub(self.places.len()) + s.held as usize;
        let stage = fabric_render::scene::stage(s).clone();
        let bar = self.bar();
        let mut ui = Ui::new(&mut self.frame, self.scale);
        ui.images = Some(&self.images);
        // A still screen always has its full light and depth; only frames in motion on a
        // device that falls behind go without them.
        let moving = self
            .morph
            .as_ref()
            .is_some_and(|m| now.saturating_duration_since(m.start) < MORPH);
        ui.effects = self.effects || !moving;
        self.hits = paint(&mut ui, &refs, Some(&stage), &s.cause, hidden, &bar);
    }

    /// Countdowns tick on the device every second; the hub only corrects them.
    fn tick_countdowns(&mut self, now: Instant) {
        let has_deadline = self.screen.as_ref().is_some_and(|s| {
            s.leader.deadline_in.is_some() || s.rest.iter().any(|i| i.deadline_in.is_some())
        });
        let secs = now.saturating_duration_since(self.received).as_secs() as u32;
        if has_deadline && secs != self.drawn_secs {
            self.drawn_secs = secs;
            self.redraw();
        }
    }

    /// The frame to show now, or None if nothing changed since the last one.
    pub fn next_frame(&mut self, now: Instant) -> Option<Canvas> {
        self.tick_countdowns(now);
        if let Some(m) = &self.morph {
            let done = now - m.start >= MORPH;
            if let Some(s) = self.screen.as_ref().map(|s| aged(s, self.drawn_secs)) {
                self.draw_places(&s, now);
                self.dirty = true;
            }
            if done {
                self.morph = None;
                self.new_targets = true;
            }
        }
        let mut out = match &self.transition {
            Some(t) if now - t.start < t.length => {
                let p = (now - t.start).as_secs_f32() / t.length.as_secs_f32();
                let mut f = if p < 0.5 {
                    t.from.clone()
                } else {
                    t.to_blur.clone()
                };
                if p < 0.5 {
                    f.fade_to(&t.from_blur, (p * 2.0 * 255.0) as u32);
                    f.fade_to(&t.to_blur, (p * 255.0) as u32);
                } else {
                    f.fade_to(&self.frame, ((p - 0.5) * 2.0 * 255.0) as u32);
                }
                f
            }
            Some(_) => {
                self.transition = None;
                self.frame.clone()
            }
            None if self.dirty || self.ripple.is_some() => self.frame.clone(),
            None => return None,
        };
        self.dirty = false;
        if let Some((x, y, t)) = self.ripple {
            let p = (now - t).as_secs_f32() / RIPPLE.as_secs_f32();
            if p >= 1.0 {
                self.ripple = None; // `out` is already the clean frame
            } else {
                let light = self.screen.as_ref().map_or(0x7b6cff, |s| s.leader.light);
                let k = self.scale as f32;
                let r = (12.0 + p * 160.0) * k;
                out.arc(
                    x as f32 * k,
                    y as f32 * k,
                    r,
                    (4.0 + 10.0 * (1.0 - p)) * k,
                    0.0,
                    std::f32::consts::TAU,
                    light,
                    ((1.0 - p) * 200.0) as u32,
                );
            }
        }
        Some(out)
    }
}

/// Pair with a hub by its one-time code (`fabric-keys invite`). `input` is the code, or
/// the hub's address and the code; without an address the hub is found on the local
/// network. Saves this device's new keys in `keys` and returns the hub's link address.
pub fn pair_by_code(input: &str, keys: &std::path::Path) -> std::io::Result<String> {
    use fabric_secure::pair;
    let (host, code) = if pair::normalize(input).is_some() {
        (find_hub()?, input.trim().to_string())
    } else {
        let (h, c) = split_host_code(input.trim())
            .ok_or_else(|| std::io::Error::other("type the code the hub shows"))?;
        // The pairing port is fixed, so a port typed after the host is dropped.
        let h = h.rsplit_once(':').map_or(h, |(h, _)| h);
        (h.to_string(), c.trim().to_string())
    };
    let mut s = TcpStream::connect((host.as_str(), pair::PAIR_PORT))?;
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    let me = Keypair::generate()?;
    // Each code allows one attempt, and anyone on the network could use it up first.
    let hub = pair::join(&mut s, &code, &me.public).map_err(|e| {
        std::io::Error::other(format!(
            "{e}. Make a new code on the hub: each code works once, for 5 minutes"
        ))
    })?;
    keyring::save_device(keys, &me, &hub)?;
    Ok(format!("{host}:{}", fabric_link::DEFAULT_PORT))
}

/// "HOST CODE", or HOST and CODE run together (a lost space): the code is the last 10
/// letters, or 11 with its dash.
fn split_host_code(input: &str) -> Option<(&str, &str)> {
    use fabric_secure::pair;
    if let Some((h, c)) = input.split_once(char::is_whitespace) {
        return Some((h, c));
    }
    [pair::CODE_LEN + 1, pair::CODE_LEN]
        .into_iter()
        .find_map(|n| {
            let at = input.len().checked_sub(n)?;
            let (h, c) = (input.get(..at)?, input.get(at..)?);
            (!h.is_empty() && pair::normalize(c).is_some()).then_some((h, c))
        })
}

/// Ask the local network for a hub that is waiting to pair; returns its address.
fn find_hub() -> std::io::Result<String> {
    use fabric_secure::pair;
    let u = std::net::UdpSocket::bind("0.0.0.0:0")?;
    u.set_broadcast(true)?;
    u.set_read_timeout(Some(Duration::from_secs(2)))?;
    u.send_to(pair::FIND, ("255.255.255.255", pair::PAIR_PORT))?;
    let mut b = [0u8; 32];
    loop {
        let (n, from) = u.recv_from(&mut b).map_err(|_| {
            std::io::Error::other("no hub is waiting to pair; type its address and the code")
        })?;
        if &b[..n] == pair::FOUND {
            return Ok(from.ip().to_string());
        }
    }
}

/// The screen as it stands `secs` after it arrived.
pub fn aged(s: &Screen, secs: u32) -> Screen {
    let mut s = s.clone();
    for i in std::iter::once(&mut s.leader).chain(s.rest.iter_mut()) {
        i.deadline_in = i.deadline_in.map(|d| d.saturating_sub(secs));
    }
    s
}

#[cfg(test)]
mod tests;

/// Overwrite a secret before its memory is let go.
fn wipe(b: &mut Vec<u8>) {
    for x in b.iter_mut() {
        // SAFETY: `x` is a valid, aligned byte of `b`; the volatile write is not elided.
        unsafe { std::ptr::write_volatile(x, 0) };
    }
    b.clear();
}
