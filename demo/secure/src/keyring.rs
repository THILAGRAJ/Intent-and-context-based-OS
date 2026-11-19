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
    valid_name(name)?;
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
    add_paired(hub_dir, &k.public, name)?;
    Ok(k.public)
}

/// Save a device's own key pair and its hub's public key (device side, after pairing by
/// code), in a folder only its owner can open.
pub fn save_device(dir: &Path, me: &Keypair, hub: &[u8; 32]) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    write_private(&dir.join("device.secret"), &to_hex(&me.secret_bytes()))?;
    fs::write(dir.join("hub.public"), to_hex(hub))
}

/// Add a device's public key to the hub's `paired` list.
pub fn add_paired(hub_dir: &Path, key: &[u8; 32], name: &str) -> io::Result<()> {
    let mut list = fs::read_to_string(hub_dir.join("paired")).unwrap_or_default();
    list += &format!("{} {name}\n", to_hex(key));
    // Write the new list beside it and rename it into place, so a running hub never reads a
    // half-written list (and drops devices that are still paired).
    let tmp = hub_dir.join("paired.new");
    fs::write(&tmp, list)?;
    fs::rename(tmp, hub_dir.join("paired"))
}

fn valid_name(name: &str) -> io::Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(crate::bad("device names are letters, digits and '-'"));
    }
    Ok(())
}

/// Invite a device to pair by code: returns the one-time code to type on it. Only the
/// newest invite counts; it works once and for `pair::CODE_SECS`.
pub fn invite(hub_dir: &Path, name: &str, now: u64) -> io::Result<String> {
    valid_name(name)?;
    hub_key(hub_dir)?;
    if paired(hub_dir)?.iter().any(|(_, n)| n == name) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "device already paired",
        ));
    }
    let code = crate::pair::new_code()?;
    let w = crate::pair::password(&crate::pair::normalize(&code).expect("valid"));
    let expires = now + crate::pair::CODE_SECS;
    write_private(
        &hub_dir.join("invite"),
        &format!("{} {name} {expires}\n", to_hex(w.as_bytes())),
    )?;
    Ok(code)
}

/// Whether an unexpired invite is waiting.
pub fn invite_open(hub_dir: &Path, now: u64) -> bool {
    read_invite(hub_dir).is_some_and(|(_, _, until)| now <= until)
}

fn read_invite(hub_dir: &Path) -> Option<([u8; 32], String, u64)> {
    let text = fs::read_to_string(hub_dir.join("invite")).ok()?;
    let mut f = text.split_whitespace();
    Some((
        from_hex(f.next()?)?,
        f.next()?.to_string(),
        f.next()?.parse().ok()?,
    ))
}

/// Take the invite for one pairing attempt: it is deleted whatever the outcome.
pub fn take_invite(hub_dir: &Path, now: u64) -> Option<(curve25519_dalek::Scalar, String)> {
    let invite = read_invite(hub_dir);
    fs::remove_file(hub_dir.join("invite")).ok()?;
    let (w, name, until) = invite?;
    let w = Option::from(curve25519_dalek::Scalar::from_canonical_bytes(w))?;
    (now <= until).then_some((w, name))
}
