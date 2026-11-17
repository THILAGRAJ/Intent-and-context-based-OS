//! The ensemble: every simulated device connected to the hub, the live Moment,
//! and sending each device its own composed screen.

use crate::compose::{Device as Slot, compose};
use crate::http::sse_frame;
use crate::json::esc;
use crate::moment::Moment;
use crate::screen::screen_json;
use std::io::Write;
use std::net::TcpStream;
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
    stream: TcpStream,
}

pub struct Hub {
    inner: Mutex<Inner>,
}

struct Inner {
    next_id: u64,
    devices: Vec<Device>,
    moment: Moment,
}

impl Hub {
    pub fn new(moment: Moment) -> Self {
        Hub {
            inner: Mutex::new(Inner {
                next_id: 0,
                devices: vec![],
                moment,
            }),
        }
    }

    /// Add a device whose SSE stream is already open, then recompose every screen.
    pub fn join(&self, kind: &str, stream: TcpStream) -> u64 {
        let mut g = self.inner.lock().unwrap();
        g.next_id += 1;
        let id = g.next_id;
        g.devices.push(Device {
            id,
            kind: kind.to_string(),
            stream,
        });
        let hello = format!("{{\"id\":{id},\"kind\":{}}}", esc(kind));
        let frame = sse_frame("hello", &hello);
        let last = g.devices.len() - 1;
        if g.devices[last].stream.write_all(frame.as_bytes()).is_err() {
            g.devices.pop();
        }
        Self::refresh(&mut g);
        id
    }

    /// An input from one device changes the Moment; every screen is recomposed.
    /// Returns whether the input referred to a known task.
    pub fn input(&self, from: &str, text: &str) -> bool {
        let mut g = self.inner.lock().unwrap();
        let known = g.moment.apply_input(from, text, now());
        if !known {
            g.moment.cause = format!("you said \"{text}\" on your {from}");
        }
        Self::refresh(&mut g);
        known
    }

    /// Keep-alive comment and periodic recompose (deadlines move on their own).
    pub fn tick(&self) {
        let mut g = self.inner.lock().unwrap();
        g.devices
            .retain_mut(|d| d.stream.write_all(b": ping\n\n").is_ok());
        Self::refresh(&mut g);
    }

    pub fn ensemble_json(&self) -> String {
        let g = self.inner.lock().unwrap();
        let items: Vec<String> = g
            .devices
            .iter()
            .map(|d| format!("{{\"id\":{},\"kind\":{}}}", d.id, esc(&d.kind)))
            .collect();
        format!("[{}]", items.join(","))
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
                let frame = sse_frame("screen", &screen_json(s, moment, t));
                d.stream.write_all(frame.as_bytes()).is_ok()
            });
            if g.devices.len() == before {
                return;
            }
        }
    }
}
