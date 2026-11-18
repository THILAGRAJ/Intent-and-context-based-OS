//! Starts the real hub and links two devices to it over the Fabric link.

use fabric_link::{Msg, Screen, recv, send};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Hub(Child);
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn start() -> (Hub, String) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(env!("CARGO_BIN_EXE_fabric-demo-hub"))
        .env("FABRIC_LINK_ADDR", &addr)
        .env("FABRIC_OFFLINE", "1")
        .spawn()
        .unwrap();
    let t = Instant::now();
    while TcpStream::connect(&addr).is_err() {
        assert!(t.elapsed() < Duration::from_secs(5), "hub did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    (Hub(child), addr)
}

fn join(addr: &str, kind: &str) -> TcpStream {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let hello = Msg::Hello {
        kind: kind.into(),
        width: 390,
        height: 780,
    };
    send(&mut s, &hello).unwrap();
    assert!(matches!(recv(&mut s).unwrap(), Msg::Welcome { .. }));
    s
}

/// Read screens until one matches.
fn screen_where(s: &mut TcpStream, ok: impl Fn(&Screen) -> bool) -> Screen {
    loop {
        if let Msg::Screen(sc) = recv(s).unwrap()
            && ok(&sc)
        {
            return sc;
        }
    }
}

#[test]
fn asking_on_the_phone_recomposes_every_device() {
    let (_hub, addr) = start();
    let mut phone = join(&addr, "phone");
    screen_where(&mut phone, |s| s.leader.id == "shoe" && s.held == 1);
    let mut tv = join(&addr, "tv");
    screen_where(&mut tv, |_| true);

    send(
        &mut phone,
        &Msg::Input {
            text: "read my update".into(),
        },
    )
    .unwrap();
    let s = screen_where(&mut phone, |s| s.leader.id == "standup");
    assert!(s.cause.contains("asked for standup"), "{}", s.cause);
    let tv_screen = screen_where(&mut tv, |s| s.cause.contains("asked for standup"));
    assert_eq!(
        tv_screen.leader.id, "ride",
        "the standup cannot lead on a TV"
    );
}

#[test]
fn unknown_kinds_and_garbage_are_dropped() {
    let (_hub, addr) = start();
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    send(
        &mut s,
        &Msg::Hello {
            kind: "toaster".into(),
            width: 1,
            height: 1,
        },
    )
    .unwrap();
    assert!(recv(&mut s).is_err(), "link closed without a welcome");

    let mut g = TcpStream::connect(&addr).unwrap();
    std::io::Write::write_all(&mut g, &[0, 0, 0, 3, 99, 1, 2]).unwrap();
    // The hub keeps serving others after garbage.
    join(&addr, "watch");
}
