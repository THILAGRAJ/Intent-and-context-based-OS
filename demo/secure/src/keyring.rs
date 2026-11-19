//! Pairing, as files. The hub's keyring folder holds `hub.secret` and `paired` (one line
//! per device: its public key in hex and a name). A device's folder holds its own
//! `device.secret` and the hub's `hub.public`. `fabric-keys` makes them, and the image
//! builder copies the right ones into each image.

use crate::Keypair;
use std::fs;
use std::io;
use std::path::Path;

pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn from_hex(s: &str) -> Option<[u8; 32]> {
    let s = s.trim();
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn read_key(path: &Path) -> io::Result<[u8; 32]> {
    let text = fs::read_to_string(path)?;
    from_hex(&text).ok_or_else(|| crate::bad(&format!("{} is not a key", path.display())))
}

/// Write a file only its owner can read.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}

pub fn hub_key(dir: &Path) -> io::Result<Keypair> {
    Ok(Keypair::from_secret(read_key(&dir.join("hub.secret"))?))
}

pub fn device_key(dir: &Path) -> io::Result<Keypair> {
    Ok(Keypair::from_secret(read_key(&dir.join("device.secret"))?))
}

pub fn hub_public(dir: &Path) -> io::Result<[u8; 32]> {
    read_key(&dir.join("hub.public"))
}

/// The paired devices: (public key, name).
pub fn paired(dir: &Path) -> io::Result<Vec<([u8; 32], String)>> {
    let text = match fs::read_to_string(dir.join("paired")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        r => r?,
    };
    Ok(text
        .lines()
        .filter_map(|l| {
            let (k, name) = l.trim().split_once(' ')?;
            Some((from_hex(k)?, name.trim().to_string()))
        })
        .collect())
}

/// Make a new hub keyring in `dir` (which must not hold one yet).
pub fn new_hub(dir: &Path) -> io::Result<[u8; 32]> {
    fs::create_dir_all(dir)?;
    if dir.join("hub.secret").exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "hub key exists",
        ));
    }
    let k = Keypair::generate()?;
    write_private(&dir.join("hub.secret"), &to_hex(&k.secret_bytes()))?;
    fs::write(dir.join("hub.public"), to_hex(&k.public))?;
    Ok(k.public)
}

/// Pair a new device: make its key in `hub_dir/devices/<name>/` (with the hub's public
/// key beside it) and add it to the hub's `paired` list.
pub fn pair_device(hub_dir: &Path, name: &str) -> io::Result<[u8; 32]> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(crate::bad("device names are letters, digits and '-'"));
    }
    let hub = hub_key(hub_dir)?;
    let dir = hub_dir.join("devices").join(name);
    if dir.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "device already paired",
        ));
    }
    fs::create_dir_all(&dir)?;
    let k = Keypair::generate()?;
    write_private(&dir.join("device.secret"), &to_hex(&k.secret_bytes()))?;
    fs::write(dir.join("hub.public"), to_hex(&hub.public))?;
    let mut list = fs::read_to_string(hub_dir.join("paired")).unwrap_or_default();
    list += &format!("{} {name}\n", to_hex(&k.public));
    // Write the new list beside it and rename it into place, so a running hub never reads a
    // half-written list (and drops devices that are still paired).
    let tmp = hub_dir.join("paired.new");
    fs::write(&tmp, list)?;
    fs::rename(tmp, hub_dir.join("paired"))?;
    Ok(k.public)
}
