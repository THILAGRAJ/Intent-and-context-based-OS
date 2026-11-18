//! Developer simulator display: serves the frames this device draws to a browser page
//! and takes touches and keys back. The page holds no logic of its own.

use crate::http::{read_request, respond};
use fabric_render::canvas::Canvas;
use std::collections::VecDeque;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const PAGE: &str = include_str!("../static/sim.html");

/// Input from the person, in screen pixels or keys.
#[derive(Debug, PartialEq)]
pub enum Event {
    Touch(i32, i32),
    Key(String),
}

#[derive(Default)]
struct State {
    seq: u64,
    w: i32,
    h: i32,
    rgba: Vec<u8>,
    events: VecDeque<Event>,
}

#[derive(Clone, Default)]
pub struct Sim {
    state: Arc<(Mutex<State>, Condvar)>,
    /// Host names this simulator answers to: its bound address and localhost.
    hosts: Arc<OnceLock<Vec<String>>>,
}

impl Sim {
    /// Start serving on `addr`; returns the address actually bound.
    pub fn serve(&self, addr: &str) -> std::io::Result<String> {
        let listener = TcpListener::bind(addr)?;
        let local = listener.local_addr()?;
        let port = local.port();
        let hosts = vec![
            local.to_string(),
            format!("localhost:{port}"),
            format!("127.0.0.1:{port}"),
        ];
        let _ = self.hosts.set(hosts);
        let bound = local.to_string();
        let me = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let me = me.clone();
                thread::spawn(move || {
                    let _ = me.handle(stream);
                });
            }
        });
        Ok(bound)
    }

    pub fn present(&self, cv: &Canvas) {
        let (lock, cond) = &*self.state;
        let mut s = lock.lock().unwrap();
        s.rgba.clear();
        for &p in &cv.px {
            s.rgba
                .extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
        s.w = cv.w;
        s.h = cv.h;
        s.seq += 1;
        cond.notify_all();
    }

    pub fn poll(&self) -> Option<Event> {
        self.state.0.lock().unwrap().events.pop_front()
    }

    fn handle(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let req = read_request(&stream)?;
        if !req.trusted(self.hosts.get().map_or(&[], |h| h.as_slice())) {
            let msg = b"unknown host or cross-origin request";
            return respond(&stream, "403 Forbidden", "text/plain", "", msg);
        }
        let num = |k| req.param(k).and_then(|v| v.parse::<i32>().ok());
        let push = |e| {
            self.state.0.lock().unwrap().events.push_back(e);
            respond(&stream, "204 No Content", "text/plain", "", b"")
        };
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/") => respond(
                &stream,
                "200 OK",
                "text/html; charset=utf-8",
                "",
                PAGE.as_bytes(),
            ),
            ("GET", "/frame") => {
                let after = req
                    .param("after")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0u64);
                let (lock, cond) = &*self.state;
                let (s, _) = cond
                    .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(10), |s| {
                        s.seq <= after
                    })
                    .unwrap();
                if s.seq <= after {
                    return respond(&stream, "204 No Content", "text/plain", "", b"");
                }
                let extra = format!("X-Seq: {}\r\nX-W: {}\r\nX-H: {}\r\n", s.seq, s.w, s.h);
                let body = s.rgba.clone();
                drop(s);
                respond(&stream, "200 OK", "application/octet-stream", &extra, &body)
            }
            ("POST", "/touch") => match (num("x"), num("y")) {
                (Some(x), Some(y)) => push(Event::Touch(x, y)),
                _ => respond(&stream, "400 Bad Request", "text/plain", "", b"x and y"),
            },
            ("POST", "/key") => match req.param("k").map(decode_key) {
                Some(k) if !k.is_empty() => push(Event::Key(k)),
                _ => respond(&stream, "400 Bad Request", "text/plain", "", b"k"),
            },
            _ => respond(&stream, "404 Not Found", "text/plain", "", b"not found"),
        }
    }
}

/// Undo the browser's percent-encoding of one key name.
pub fn decode_key(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = |j: usize| s.get(j..j + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex(i + 1)) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}
