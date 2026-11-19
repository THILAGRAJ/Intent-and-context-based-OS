//! Starts the real hub and links devices to it over the secure Fabric link.

use fabric_link::{Msg, Screen, recv, send};
use fabric_secure::{SecureReader, SecureWriter, connect, keyring};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Hub(Child);
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// A fresh hub keyring with a phone, a TV and a watch paired.
fn new_keyring() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "fabric-e2e-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    keyring::new_hub(&dir).unwrap();
    for d in ["phone", "tv", "watch"] {
        keyring::pair_device(&dir, d).unwrap();
    }
    dir
}

struct Device {
    r: SecureReader,
    w: SecureWriter,
}

/// The hub playing the recorded cab ride.
fn start() -> (Hub, String, PathBuf) {
    let keys = new_keyring();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(env!("CARGO_BIN_EXE_fabric-demo-hub"))
        .env("FABRIC_LINK_ADDR", &addr)
        .env("FABRIC_OFFLINE", "1")
        .env("FABRIC_SCENE", "cab-ride")
        .env("FABRIC_PAIR_ADDR", "127.0.0.1:0")
        .env("FABRIC_KEYS", &keys)
        .spawn()
        .unwrap();
    let t = Instant::now();
    while TcpStream::connect(&addr).is_err() {
        assert!(t.elapsed() < Duration::from_secs(5), "hub did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    (Hub(child), addr, keys)
}

/// Link as the paired device `name`, saying it is a `kind`.
fn link(addr: &str, keys: &std::path::Path, name: &str) -> std::io::Result<Device> {
    let dir = keys.join("devices").join(name);
    let s = TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let me = keyring::device_key(&dir)?;
    let (r, w) = connect(s, &me, &keyring::hub_public(&dir)?)?;
    Ok(Device { r, w })
}

fn join(addr: &str, keys: &std::path::Path, kind: &str) -> Device {
    let mut d = link(addr, keys, kind).unwrap();
    let hello = Msg::Hello {
        kind: kind.into(),
        width: 390,
        height: 780,
    };
    send(&mut d.w, &hello).unwrap();
    assert!(matches!(recv(&mut d.r).unwrap(), Msg::Welcome { .. }));
    d
}

/// Read screens until one matches.
fn screen_where(d: &mut Device, ok: impl Fn(&Screen) -> bool) -> Screen {
    loop {
        if let Msg::Screen(sc) = recv(&mut d.r).unwrap()
            && ok(&sc)
        {
            return sc;
        }
    }
}

#[test]
fn asking_on_the_phone_recomposes_every_device() {
    let (_hub, addr, keys) = start();
    let mut phone = join(&addr, &keys, "phone");
    screen_where(&mut phone, |s| s.leader.id == "shoe" && s.held == 1);
    let mut tv = join(&addr, &keys, "tv");
    screen_where(&mut tv, |_| true);

    send(
        &mut phone.w,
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
fn buying_on_the_phone_asks_there_first() {
    let (_hub, addr, keys) = start();
    let mut phone = join(&addr, &keys, "phone");
    screen_where(&mut phone, |s| s.leader.id == "shoe");
    let act = |d: &mut Device, text: &str| {
        send(&mut d.w, &Msg::Input { text: text.into() }).unwrap();
    };
    act(&mut phone, "act:shoe:Buy");
    let q = screen_where(&mut phone, |s| s.leader.id == "confirm");
    assert_eq!(q.leader.actions, ["Confirm", "Cancel"]);
    act(&mut phone, "act:confirm:Confirm");
    let done = screen_where(&mut phone, |s| {
        std::iter::once(&s.leader)
            .chain(&s.rest)
            .any(|i| i.title == "Ordered: Feather Run 3")
    });
    assert!(done.cause.contains("Ordered"), "{}", done.cause);
}

#[test]
fn unknown_kinds_garbage_and_strangers_are_dropped() {
    let (_hub, addr, keys) = start();
    let mut d = link(&addr, &keys, "phone").unwrap();
    send(
        &mut d.w,
        &Msg::Hello {
            kind: "toaster".into(),
            width: 1,
            height: 1,
        },
    )
    .unwrap();
    assert!(recv(&mut d.r).is_err(), "link closed without a welcome");

    let mut g = TcpStream::connect(&addr).unwrap();
    std::io::Write::write_all(&mut g, &[0, 0, 0, 3, 99, 1, 2]).unwrap();

    // A device paired with a different hub gets no link.
    let other = new_keyring();
    assert!(link(&addr, &other, "phone").is_err(), "stranger refused");

    // The hub keeps serving its own devices after all that.
    join(&addr, &keys, "watch");
}

#[test]
fn unpairing_closes_a_live_link() {
    let (_hub, addr, keys) = start();
    let mut phone = join(&addr, &keys, "phone");
    screen_where(&mut phone, |_| true);
    let paired = std::fs::read_to_string(keys.join("paired")).unwrap();
    let kept: String = paired
        .lines()
        .filter(|l| !l.ends_with(" phone"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(kept, paired, "the phone was on the list");
    std::fs::write(keys.join("paired"), kept).unwrap();
    phone
        .r
        .stream()
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let t = Instant::now();
    while recv(&mut phone.r).is_ok() {
        assert!(t.elapsed() < Duration::from_secs(12), "link still open");
    }
    // The other devices are untouched.
    join(&addr, &keys, "tv");
}
