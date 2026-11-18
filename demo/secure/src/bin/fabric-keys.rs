//! Pairing tool. `fabric-keys hub DIR` makes the hub's keyring; `fabric-keys pair DIR NAME`
//! pairs a new device with it. See images/README.md.

use fabric_secure::keyring::{new_hub, pair_device, to_hex};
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
        _ => {
            eprintln!("usage: fabric-keys hub DIR | fabric-keys pair DIR NAME");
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
