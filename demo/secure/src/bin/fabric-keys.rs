//! Pairing tool. `fabric-keys hub DIR` makes the hub's keyring; `fabric-keys pair DIR NAME`
//! pairs a new device with it (keys to copy over); `fabric-keys invite DIR NAME` prints a
//! one-time code to type on the device instead. See images/README.md.

use fabric_secure::keyring::{invite, new_hub, pair_device, to_hex};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["hub", dir] => new_hub(Path::new(dir)).map(|k| format!("hub key {}", to_hex(&k))),
        ["pair", dir, name] => {
            pair_device(Path::new(dir), name).map(|k| format!("paired {name}: {}", to_hex(&k)))
        }
        ["invite", dir, name] => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            invite(Path::new(dir), name, now)
                .map(|code| format!("On the {name}, type this code within 5 minutes: {code}"))
        }
        _ => {
            eprintln!(
                "usage: fabric-keys hub DIR | fabric-keys pair DIR NAME | fabric-keys invite DIR NAME"
            );
            std::process::exit(2);
        }
    };
    match result {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("fabric-keys: {e}");
            std::process::exit(1);
        }
    }
}
