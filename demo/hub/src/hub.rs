//! The ensemble: every simulated device connected to the hub, and fan-out of events to them.

use crate::http::sse_frame;
use crate::json::esc;
use std::io::Write;
use std::net::TcpStream;
use std::sync::Mutex;

pub const KINDS: [&str; 5] = ["phone", "watch", "tv", "tablet", "laptop"];

pub fn valid_kind(k: &str) -> bool {
    KINDS.contains(&k)
}

struct Device {
    id: u64,
    kind: String,
    stream: TcpStream,
}

#[derive(Default)]
pub struct Hub {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    next_id: u64,
    seq: u64,
    devices: Vec<Device>,
}

impl Hub {
    /// Add a device whose SSE stream is already open, then tell everyone the new ensemble.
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
        let last = g.devices.len() - 1;
        let frame = sse_frame("hello", &hello);
        if g.devices[last].stream.write_all(frame.as_bytes()).is_err() {
            g.devices.pop();
        }
        Self::send_ensemble(&mut g);
        id
    }

    /// Record an input from one device and send it to all, as the cause of the next change.
    pub fn input(&self, from: &str, text: &str) -> u64 {
        let mut g = self.inner.lock().unwrap();
        g.seq += 1;
        let data = format!(
            "{{\"seq\":{},\"from\":{},\"text\":{}}}",
            g.seq,
            esc(from),
            esc(text)
        );
        Self::broadcast(&mut g, "input", &data);
        g.seq
    }

    /// Keep-alive comment; also finds devices whose window was closed.
    pub fn ping(&self) {
        let mut g = self.inner.lock().unwrap();
        let before = g.devices.len();
        g.devices
            .retain_mut(|d| d.stream.write_all(b": ping\n\n").is_ok());
        if g.devices.len() != before {
            Self::send_ensemble(&mut g);
        }
    }

    pub fn ensemble_json(&self) -> String {
        Self::ensemble(&self.inner.lock().unwrap())
    }

    fn ensemble(g: &Inner) -> String {
        let items: Vec<String> = g
            .devices
            .iter()
            .map(|d| format!("{{\"id\":{},\"kind\":{}}}", d.id, esc(&d.kind)))
            .collect();
        format!("[{}]", items.join(","))
    }

    fn send_ensemble(g: &mut Inner) {
        let data = Self::ensemble(g);
        Self::broadcast(g, "ensemble", &data);
    }

    /// Write to every device; drop the ones that fail and, if any did, resend the ensemble.
    fn broadcast(g: &mut Inner, event: &str, data: &str) {
        let frame = sse_frame(event, data);
        let before = g.devices.len();
        g.devices
            .retain_mut(|d| d.stream.write_all(frame.as_bytes()).is_ok());
        if g.devices.len() != before && event != "ensemble" {
            Self::send_ensemble(g);
        }
    }
}
