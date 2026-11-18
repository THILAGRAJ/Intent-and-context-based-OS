//! Fabric demo hub (stages D1 to D6).
//!
//! Devices join over the Fabric link (see the `fabric-link` crate): each sends `Hello` with
//! its kind, gets its own composed screen whenever the moment changes, and sends inputs back.
//! The link is plaintext and for a development network only, until the Fabric handshake
//! lands; the hub listens on 127.0.0.1 unless FABRIC_LINK_ADDR says otherwise.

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
    let hub = Arc::new(Hub::new(moment::cab_ride(now())));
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
