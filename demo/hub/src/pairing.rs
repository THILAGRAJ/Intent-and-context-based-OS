//! Pairing by code on the hub. `fabric-keys invite` writes a one-time code; a device that
//! types it connects here. The UDP side answers a device looking for a hub, only while an
//! invite is waiting. Each connection uses up the invite, right code or wrong.

use crate::hub::now;
use fabric_secure::pair::{FIND, FOUND, PAIR_PORT, admit};
use fabric_secure::{Keypair, keyring};
use std::net::{TcpListener, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// The pairing address beside the link address: the same host, the pairing port.
pub fn address(link: &str) -> String {
    let host = link.rsplit_once(':').map_or(link, |(h, _)| h);
    format!("{host}:{PAIR_PORT}")
}

pub fn serve(addr: &str, keys: PathBuf, me: Arc<Keypair>) -> std::io::Result<()> {
    let tcp = TcpListener::bind(addr)?;
    let udp = UdpSocket::bind(addr)?;
    let k = keys.clone();
    thread::spawn(move || {
        let mut b = [0u8; 32];
        while let Ok((n, from)) = udp.recv_from(&mut b) {
            if &b[..n] == FIND && keyring::invite_open(&k, now()) {
                let _ = udp.send_to(FOUND, from);
            }
        }
    });
    thread::spawn(move || {
        for mut s in tcp.incoming().flatten() {
            // One attempt per invite: no invite, no exchange.
            let Some((w, name)) = keyring::take_invite(&keys, now()) else {
                continue;
            };
            let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
            match admit(&mut s, w, &me.public) {
                Ok(key) => match keyring::add_paired(&keys, &key, &name) {
                    Ok(()) => println!("device paired: {name}"),
                    Err(e) => eprintln!("pairing {name}: {e}"),
                },
                Err(e) => eprintln!("pairing {name} refused: {e}"),
            }
        }
    });
    Ok(())
}
