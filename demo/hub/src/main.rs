//! Fabric demo hub (stages D1 to D10).
//!
//! Devices join over the secure Fabric link (`fabric-secure`): only devices paired with this
//! hub (by copied keys or by a one-time code, see `pairing`) get through the handshake, and everything after it is encrypted. Each then sends
//! `Hello` with its kind, gets its own composed screen whenever the moment changes, and
//! sends inputs back. The hub's keyring is in FABRIC_KEYS (default /etc/fabric/keys; make
//! one with `fabric-keys`). It listens on 127.0.0.1 unless FABRIC_LINK_ADDR says otherwise.

mod actions;
mod ai;
mod apps;
mod calm;
mod compose;
mod gate;
mod hub;
mod images;
mod live;
mod moment;
mod pairing;
mod replay;
mod scene;
mod snapshot;
mod space;
mod weave;

use fabric_link::{Msg, recv};
use fabric_secure::{Keypair, accept, keyring};
use hub::{Hub, now, valid_kind};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "snapshot") {
        return snapshot::run(&args[1..]);
    }
    let default = format!("127.0.0.1:{}", fabric_link::DEFAULT_PORT);
    let addr = std::env::var("FABRIC_LINK_ADDR").unwrap_or(default);
    let keys =
        PathBuf::from(std::env::var("FABRIC_KEYS").unwrap_or_else(|_| "/etc/fabric/keys".into()));
    let me = Arc::new(keyring::hub_key(&keys).map_err(|e| {
        std::io::Error::other(format!(
            "no hub key in {} ({e}); make one with `fabric-keys hub DIR`",
            keys.display()
        ))
    })?);
    let listener = TcpListener::bind(&addr)?;
    println!("Fabric demo hub: link on {addr}");
    // Pairing by code (`fabric-keys invite`), beside the link unless FABRIC_PAIR_ADDR says.
    let pair_at = std::env::var("FABRIC_PAIR_ADDR").unwrap_or_else(|_| pairing::address(&addr));
    pairing::serve(&pair_at, keys.clone(), me.clone())?;
    println!("pairing by code on {pair_at}");
    let hub = Arc::new(Hub::new(moment::Moment::default()));
    // Recorded inputs to replay for a demo (FABRIC_SCENE: cab-ride, evening or morning). A real hub
    // replays nothing unless asked.
    let scene = std::env::var("FABRIC_SCENE").unwrap_or_else(|_| "none".into());
    if scene != "none" {
        let events = replay::scene(&scene).ok_or_else(|| {
            std::io::Error::other(format!(
                "no recorded scene {scene}; try cab-ride, evening or morning"
            ))
        })?;
        let player = hub.clone();
        thread::spawn(move || {
            // The scene starts when someone is there to see it: its times (a deal ending in
            // 70 s) count from the first device joining, however long pairing took.
            while !player.watched() {
                thread::sleep(Duration::from_millis(200));
            }
            let start = std::time::Instant::now();
            for e in events {
                let at = start + Duration::from_secs(e.at);
                thread::sleep(at.saturating_duration_since(std::time::Instant::now()));
                player.replay(&e);
            }
        });
    }
    // Offline, only the phone's own tools (its calendar and alarms) are live.
    let online = std::env::var("FABRIC_OFFLINE").is_err();
    if online {
        connect_apps(hub.clone());
    }
    go_live(hub.clone(), keys.join("apps"), &me, online);
    if let Some(model) = ai::Ollama::from_env() {
        println!("AI composer: {} at {}", model.model, model.url);
        let asker = hub.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(model.every));
                // The hub is not locked while the model thinks.
                let Some((prompt, kinds)) = asker.ai_prompt() else {
                    continue;
                };
                match model.ask(&prompt) {
                    Ok(answer) => {
                        if !asker.ai_answer(&answer, &kinds) {
                            eprintln!("AI suggestion refused by the rules");
                        }
                    }
                    Err(e) => eprintln!("AI composer: {e}"),
                }
            }
        });
    }
    let (ticker, paired_keys) = (hub.clone(), keys.clone());
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(5));
            ticker.tick();
            // A device removed from the paired list loses its live link too.
            if let Ok(p) = keyring::paired(&paired_keys) {
                ticker.keep_paired(&p.into_iter().map(|(k, _)| k).collect::<Vec<_>>());
            }
        }
    });
    for stream in listener.incoming().flatten() {
        let (hub, me, keys) = (hub.clone(), me.clone(), keys.clone());
        thread::spawn(move || {
            if let Err(e) = serve(&hub, stream, &me, &keys) {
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

/// Run the live apps: each looks at its app at its own pace, and what the person asks of
/// one is carried out as soon as it arrives. The hub is never locked while an app works.
fn go_live(hub: Arc<Hub>, vault: PathBuf, me: &Keypair, online: bool) {
    let sources = live::sources().into_iter().filter(|s| online || !s.web());
    let mut runner = live::Runner::new(sources.collect());
    for d in runner.descriptions() {
        println!("live app {} ({})", d.app, d.source);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    hub.go_live(runner.descriptions(), tx);
    let td_dir = vault.join("telegram");
    let vault = live::Vault::new(vault, me);
    let model = ai::Ollama::from_env();
    let mut given = given_sign_ins();
    thread::spawn(move || {
        // Telegram's local data on the hub, encrypted with a key of the hub's own.
        // Telegram's data is the hub user's alone, before TDLib writes anything there; if
        // the folder can't be made so, Telegram stays off.
        let td = online.then(|| {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            let made = std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&td_dir);
            let locked = std::fs::set_permissions(&td_dir, std::fs::Permissions::from_mode(0o700));
            match made.and(locked) {
                Ok(()) => Some(live::td::TdJson::new(&td_dir, &td_key(&vault))),
                Err(e) => {
                    eprintln!("Telegram stays off: its folder can't be made private: {e}");
                    None
                }
            }
        });
        let td = td.flatten();
        let mut here: (Option<(f64, f64)>, u64) = (None, 0);
        loop {
            let web: &dyn live::Net = if online { &live::Curl } else { &live::Offline };
            let net = live::Router {
                web,
                devices: &*hub,
                td: td
                    .as_ref()
                    .map_or(&live::Offline as &dyn live::Net, |t| t as &dyn live::Net),
            };
            // Where the person is, from the phone, at most every half minute.
            if now() >= here.1 + 30 {
                here = (live::here(&*hub).or(here.0), now());
            }
            let cx = live::Cx {
                net: &net,
                vault: &vault,
                model: model.as_ref().map(|m| m as &dyn live::Model),
                here: here.0,
                now: now(),
            };
            for (app, answer) in given.drain(..) {
                runner.sign_in_given(&cx, &app, &answer, &*hub);
            }
            runner.look(&cx, &*hub);
            if let Ok(job) = rx.recv_timeout(Duration::from_secs(10)) {
                let cx = live::Cx { now: now(), ..cx };
                runner.work(&cx, &job, &*hub);
            }
        }
    });
}

/// Sign-ins the hub's owner gave the hub itself (FABRIC_SIGN_INS: a private folder with one
/// file per app, named after it, holding that app's answer), for a hub with no safe way to
/// type them on a device. Each file is read once and deleted; the answer then lives only in
/// the vault, like one typed on a device.
fn given_sign_ins() -> Vec<(String, String)> {
    let Some(dir) = std::env::var_os("FABRIC_SIGN_INS") else {
        return vec![];
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("FABRIC_SIGN_INS is not a folder the hub can read");
        return vec![];
    };
    let mut given = vec![];
    for e in entries.flatten() {
        let path = e.path();
        let answer = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        let answer = answer.trim();
        if let (Some(app), false) = (path.file_name().and_then(|n| n.to_str()), answer.is_empty()) {
            given.push((app.to_string(), answer.to_string()));
        }
    }
    given
}

/// The key Telegram's data on the hub is encrypted with: made once, kept in the vault
/// apart from Telegram's sign-in, so signing out never loses it.
fn td_key(vault: &live::Vault) -> [u8; 32] {
    if let Some(k) = vault
        .get("tdlib", "key")
        .and_then(|h| keyring::from_hex(&h))
    {
        return k;
    }
    let k = fabric_secure::random::<32>().expect("system randomness");
    if let Err(e) = vault.set("tdlib", "key", &keyring::to_hex(&k)) {
        eprintln!("could not keep Telegram's data key: {e}");
    }
    k
}

/// One device's link: `Hello` first, then inputs until it disconnects.
fn serve(hub: &Hub, stream: TcpStream, me: &Keypair, keys: &Path) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    // A frozen device must not block the hub while it holds its lock.
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    // The paired list is read for every link, so a newly paired device needs no restart.
    let paired = keyring::paired(keys)?;
    let (mut link, sink, key) = accept(stream, me, |k| paired.iter().any(|(p, _)| p == k))?;
    let kind = match recv(&mut link)? {
        Msg::Hello { kind, .. } if valid_kind(&kind) => kind,
        _ => return Ok(()),
    };
    link.stream().set_read_timeout(None)?;
    let id = hub.join(&kind, key, sink);
    // The image boot test waits for this line.
    println!("device joined: {kind}");
    let result = loop {
        match recv(&mut link) {
            Ok(Msg::Answer { id, status, body }) => hub.answer(id, status, body),
            Ok(Msg::Sealed { task, data }) if data.len() <= 4096 => {
                hub.sealed(&task, data);
            }
            Ok(Msg::Input { text }) => {
                let text: String = text.trim().chars().take(200).collect();
                hub.input(id, &kind, &text);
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
