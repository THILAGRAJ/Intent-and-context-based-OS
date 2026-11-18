//! Fabric demo hub (stages D1 to D6).
//!
//! Devices join over the Fabric link (see the `fabric-link` crate): each sends `Hello` with
//! its kind, gets its own composed screen whenever the moment changes, and sends inputs back.
//! The link is plaintext and for a development network only, until the Fabric handshake
//! lands; the hub listens on 127.0.0.1 unless FABRIC_LINK_ADDR says otherwise.

mod apps;
mod compose;
mod gate;
mod hub;
mod moment;

use fabric_link::{Msg, recv};
use hub::{Hub, now, valid_kind};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let default = format!("127.0.0.1:{}", fabric_link::DEFAULT_PORT);
    let addr = std::env::var("FABRIC_LINK_ADDR").unwrap_or(default);
    let listener = TcpListener::bind(&addr)?;
    println!("Fabric demo hub: link on {addr}");
    let scene = std::env::var("FABRIC_SCENE").unwrap_or_default();
    let start = if scene == "evening" {
        moment::evening(now())
    } else {
        moment::cab_ride(now())
    };
    let hub = Arc::new(Hub::new(start));
    if std::env::var("FABRIC_OFFLINE").is_err() {
        connect_apps(hub.clone());
    }
    let ticker = hub.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(5));
            ticker.tick();
        }
    });
    for stream in listener.incoming().flatten() {
        let hub = hub.clone();
        thread::spawn(move || {
            if let Err(e) = serve(&hub, stream) {
                eprintln!("device link closed: {e}");
            }
        });
    }
    Ok(())
}

/// Keep the Moment's tasks fed from their apps, each at its own pace. A failed request
/// keeps the last good data.
fn connect_apps(hub: Arc<Hub>) {
    let place = |k: &str, d: &str| {
        let v = std::env::var(k).unwrap_or_else(|_| d.into());
        apps::Place::parse(&v).unwrap_or_else(|| apps::Place::parse(d).expect("default"))
    };
    // Defaults: the scene's ride from Indiranagar to Koramangala, Bengaluru.
    let (from, to) = (
        place("FABRIC_FROM", "12.97,77.64"),
        place("FABRIC_TO", "12.93,77.62"),
    );
    let mut conns = vec![];
    for c in apps::standard(from, to) {
        match apps::describe::validate(c.description()) {
            Ok(d) => {
                let by = if d.ai_written {
                    "AI-written"
                } else {
                    "from its maker"
                };
                let model = if apps::describe::model_may_see(&d) {
                    "may"
                } else {
                    "may not"
                };
                println!(
                    "app {} ({}; description {by}; a model {model} see it)",
                    d.app, d.source
                );
                conns.push((c, d.refresh, 0u64));
            }
            Err(e) => eprintln!("app description refused: {e:?}"),
        }
    }
    thread::spawn(move || {
        loop {
            let t = now();
            for (c, every, last) in conns.iter_mut() {
                if t < *last + *every {
                    continue;
                }
                *last = t;
                match c.update(&apps::Curl) {
                    Ok(u) => hub.apply(&u),
                    Err(e) => eprintln!("{}: {e}", c.description().app),
                }
            }
            thread::sleep(Duration::from_secs(10));
        }
    });
}

/// One device's link: `Hello` first, then inputs until it disconnects.
fn serve(hub: &Hub, mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let kind = match recv(&mut stream)? {
        Msg::Hello { kind, .. } if valid_kind(&kind) => kind,
        _ => return Ok(()),
    };
    stream.set_read_timeout(None)?;
    let sink = stream.try_clone()?;
    // A frozen device must not block the hub while it holds its lock.
    sink.set_write_timeout(Some(Duration::from_secs(2)))?;
    let id = hub.join(&kind, sink);
    // The image boot test waits for this line.
    println!("device joined: {kind}");
    let result = loop {
        match recv(&mut stream) {
            Ok(Msg::Input { text }) => {
                let text: String = text.trim().chars().take(200).collect();
                hub.input(&kind, &text);
            }
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    hub.leave(id);
    result
}

#[cfg(test)]
mod tests;
