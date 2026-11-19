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
use fabric_link::{Msg, Screen, recv, send};
use fabric_render::canvas::Canvas;
use fabric_render::{ASK, Hit, draw, logical_size};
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
    screen: Option<Screen>,
    typed: String,
    hits: Vec<Hit>,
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
}

impl App {
    pub fn new(kind: String) -> Self {
        let (w, h) = logical_size(&kind);
        let mut frame = Canvas::new(w, h);
        frame.backdrop(0x5aa9ff);
        App {
            kind,
            screen: None,
            typed: String::new(),
            hits: vec![],
            frame,
            transition: None,
            ripple: None,
            dirty: true,
            received: Instant::now(),
            drawn_secs: 0,
            keyboard: None,
        }
    }

    /// Show screens and send inputs forever.
    pub fn run(mut self, screen: &mut dyn Display, link: &Link, rx: &Receiver<Msg>) {
        loop {
            while let Ok(m) = rx.try_recv() {
                self.on_msg(m);
            }
            while let Some(e) = screen.poll() {
                if let Some(text) = self.on_event(e)
                    && let Some(s) = link.lock().unwrap().as_mut()
                {
                    let _ = send(s, &Msg::Input { text });
                }
            }
            if let Some(show) = self.keyboard.take() {
                screen.keyboard(show);
            }
            if let Some(out) = self.next_frame(Instant::now()) {
                screen.present(&out);
            }
            thread::sleep(Duration::from_millis(33));
        }
    }

    /// A new screen from the hub. A new leader starts a blur-and-refocus transition.
    pub fn on_msg(&mut self, m: Msg) {
        let Msg::Screen(s) = m else { return };
        let new_leader = self
            .screen
            .as_ref()
            .is_some_and(|old| old.leader.id != s.leader.id);
        let ids = |s: &Screen| s.rest.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        let rest_moved = self
            .screen
            .as_ref()
            .is_some_and(|old| ids(old) != ids(&s) || old.held != s.held);
        let from = self.frame.clone();
        self.screen = Some(s);
        self.received = Instant::now();
        self.drawn_secs = 0;
        self.redraw();
        if new_leader {
            let (mut from_blur, mut to_blur) = (from.clone(), self.frame.clone());
            from_blur.blur(10);
            to_blur.blur(10);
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

    /// Touches and keys. Returns the input to send to the hub, if any.
    pub fn on_event(&mut self, e: Event) -> Option<String> {
        match e {
            Event::Touch(x, y) => {
                self.ripple = Some((x, y, Instant::now()));
                let input = self
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.contains(x, y))
                    .map(|h| h.input.clone());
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

    fn redraw(&mut self) {
        if let Some(s) = &self.screen {
            let s = aged(s, self.drawn_secs);
            self.hits = draw(&mut self.frame, &self.kind, &s, &self.typed);
            self.dirty = true;
        }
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
                let r = 12.0 + p * 160.0;
                out.arc(
                    x as f32,
                    y as f32,
                    r,
                    4.0 + 10.0 * (1.0 - p),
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
