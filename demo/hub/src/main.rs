//! Fabric demo hub (mini-stage D1).
//!
//! Serves one page that becomes a simulated device (`/?device=phone`, `tv`, `watch`, ...).
//! Each device window opens a Server-Sent Events stream to the hub and posts its inputs back.
//! The hub keeps the ensemble of connected devices and sends every input to all of them.
//! std only: no external crates.

mod compose;
mod http;
mod hub;
mod json;
mod moment;
mod screen;

use http::{read_request, respond, start_sse};
use hub::{Hub, now, valid_kind};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const PAGE: &str = include_str!("../static/device.html");

fn main() -> std::io::Result<()> {
    let addr = std::env::var("FABRIC_DEMO_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".into());
    let listener = TcpListener::bind(&addr)?;
    println!("Fabric demo hub on http://{addr}/  (open /?device=phone and /?device=tv)");
    let hub = Arc::new(Hub::new(moment::cab_ride(now())));
    let pinger = hub.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(5));
            pinger.tick();
        }
    });
    for stream in listener.incoming().flatten() {
        let hub = hub.clone();
        thread::spawn(move || {
            if let Err(e) = handle(&hub, stream) {
                eprintln!("request failed: {e}");
            }
        });
    }
    Ok(())
}

fn handle(hub: &Hub, stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let req = match read_request(&stream) {
        Ok(r) => r,
        // The client may already be gone (e.g. a port probe), so a failed reply is not an error.
        Err(_) => {
            let _ = respond(&stream, "400 Bad Request", "text/plain", "bad request");
            return Ok(());
        }
    };
    let device = req.param("device").unwrap_or("phone");
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => respond(&stream, "200 OK", "text/html; charset=utf-8", PAGE),
        ("GET", "/devices") => respond(&stream, "200 OK", "application/json", &hub.ensemble_json()),
        ("GET", "/events") if valid_kind(device) => {
            start_sse(&stream)?;
            let sink = stream.try_clone()?;
            // A frozen tab must not block the hub while it holds its lock.
            sink.set_write_timeout(Some(Duration::from_secs(2)))?;
            hub.join(device, sink);
            Ok(())
        }
        ("POST", "/input") if valid_kind(device) => {
            let text: String = req.body.trim().chars().take(200).collect();
            let known = hub.input(device, &text);
            respond(
                &stream,
                "200 OK",
                "application/json",
                &format!("{{\"known\":{known}}}"),
            )
        }
        ("GET" | "POST", "/events" | "/input") => {
            respond(&stream, "400 Bad Request", "text/plain", "unknown device")
        }
        _ => respond(&stream, "404 Not Found", "text/plain", "not found"),
    }
}

#[cfg(test)]
mod tests;
