//! Pairing a new device by a short code (no files to copy). The hub makes a one-time
//! code (`fabric-keys invite`); the person types it on the device; both sides run SPAKE2
//! (RFC 9382) over ristretto255 with the code as the password, then swap public keys
//! under the key it agrees.
//!
//! Why SPAKE2: someone who records or even interferes with the exchange learns nothing
//! that lets them test guesses of the code offline. Each guess needs a live attempt, and
//! the hub deletes the code after one attempt, right or wrong, and after five minutes.
//! The device makes its own key pair; its secret never leaves it.
//!
//! ```text
//!   device -> hub : T = x·G + w·M
//!   hub -> device : S = y·G + w·N, confirm_hub
//!   device -> hub : confirm_device, seal(device public key)
//!   hub -> device : seal(hub public key)
//! ```

use crate::{Cipher, bad, read_record, write_record};
use curve25519_dalek::constants::RISTRETTO_BASEPOINT_POINT as G;
use curve25519_dalek::ristretto::{CompressedRistretto, RistrettoPoint};
use curve25519_dalek::scalar::Scalar;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256, Sha512};
use std::io::{self, Read, Write};

const CONTEXT: &[u8] = b"fabric-pair/1";
/// Letters and digits that cannot be confused with each other when read aloud or typed.
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
pub const CODE_LEN: usize = 10;
/// The hub's pairing port (TCP for the exchange, UDP to be found).
pub const PAIR_PORT: u16 = 7878;
/// A device looking for a hub waiting to pair, and the hub's answer.
pub const FIND: &[u8] = b"fabric-pair?";
pub const FOUND: &[u8] = b"fabric-pair!";
/// How long a code works.
pub const CODE_SECS: u64 = 5 * 60;

/// A new one-time code, like `K7QM2-XD4RA` (about 50 bits).
pub fn new_code() -> io::Result<String> {
    let mut b = [0u8; CODE_LEN];
    getrandom::getrandom(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    let mut s = String::new();
    for (i, x) in b.iter().enumerate() {
        if i == CODE_LEN / 2 {
            s.push('-');
        }
        // 256 is not a multiple of 31; the bias is under 1% and costs less than a bit.
        s.push(ALPHABET[*x as usize % ALPHABET.len()] as char);
    }
    Ok(s)
}

/// The code as typed, without dashes, spaces or case; None if it cannot be a code.
pub fn normalize(code: &str) -> Option<String> {
    let s: String = code
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (s.len() == CODE_LEN && s.bytes().all(|b| ALPHABET.contains(&b))).then_some(s)
}

fn point(label: &[u8]) -> RistrettoPoint {
    RistrettoPoint::hash_from_bytes::<Sha512>(&[CONTEXT, label].concat())
}

/// The password scalar for a normalized code.
pub fn password(code: &str) -> Scalar {
    Scalar::hash_from_bytes::<Sha512>(&[CONTEXT, b" password ", code.as_bytes()].concat())
}

fn random_scalar() -> io::Result<Scalar> {
    let mut b = [0u8; 64];
    getrandom::getrandom(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(Scalar::from_bytes_mod_order_wide(&b))
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Device,
    Hub,
}

/// One side of SPAKE2, after sending its share.
struct Spake {
    role: Role,
    x: Scalar,
    w: Scalar,
    mine: [u8; 32],
}

/// What both sides agree on: a key for each direction and a confirmation from each.
struct Agreed {
    to_hub: [u8; 32],
    to_device: [u8; 32],
    hub_confirms: [u8; 32],
    device_confirms: [u8; 32],
}

fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any key length");
    m.update(msg);
    m.finalize().into_bytes().into()
}

impl Spake {
    fn start(role: Role, w: Scalar) -> io::Result<Spake> {
        let x = random_scalar()?;
        let blind = if role == Role::Device {
            point(b" M")
        } else {
            point(b" N")
        };
        let mine = (x * G + w * blind).compress().to_bytes();
        Ok(Spake { role, x, w, mine })
    }

    fn finish(&self, theirs: &[u8]) -> io::Result<Agreed> {
        let theirs: [u8; 32] = theirs.try_into().map_err(|_| bad("bad pairing share"))?;
        let p = CompressedRistretto(theirs)
            .decompress()
            .ok_or_else(|| bad("bad pairing share"))?;
        let blind = if self.role == Role::Device {
            point(b" N")
        } else {
            point(b" M")
        };
        let k = self.x * (p - self.w * blind);
        if k == RistrettoPoint::default() {
            return Err(bad("bad pairing share"));
        }
        let (t, s) = match self.role {
            Role::Device => (self.mine, theirs),
            Role::Hub => (theirs, self.mine),
        };
        let tt: [u8; 32] = Sha256::new()
            .chain_update(CONTEXT)
            .chain_update(t)
            .chain_update(s)
            .chain_update(k.compress().as_bytes())
            .chain_update(self.w.as_bytes())
            .finalize()
            .into();
        Ok(Agreed {
            to_hub: hmac(&tt, b"key to hub"),
            to_device: hmac(&tt, b"key to device"),
            hub_confirms: hmac(&tt, b"hub confirms"),
            device_confirms: hmac(&tt, b"device confirms"),
        })
    }
}

/// Constant-time comparison of two confirmations.
fn same(a: &[u8], b: &[u8; 32]) -> bool {
    a.len() == 32 && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// The device side: run the exchange with `code` over `stream`, sending this device's
/// public key. Returns the hub's public key.
pub fn join(
    stream: &mut (impl Read + Write),
    code: &str,
    device_public: &[u8; 32],
) -> io::Result<[u8; 32]> {
    let code = normalize(code).ok_or_else(|| bad("that is not a pairing code"))?;
    let me = Spake::start(Role::Device, password(&code))?;
    write_record(stream, &me.mine)?;
    let reply = read_record(stream)?;
    if reply.len() != 64 {
        return Err(bad("the hub refused the code"));
    }
    let keys = me.finish(&reply[..32])?;
    if !same(&reply[32..], &keys.hub_confirms) {
        return Err(bad("wrong code, or another device used it first"));
    }
    let mut out = Cipher::new(&keys.to_hub);
    let sealed = out.seal(CONTEXT, device_public)?;
    write_record(stream, &[&keys.device_confirms[..], &sealed].concat())?;
    let mut back = Cipher::new(&keys.to_device);
    let hub: [u8; 32] = back
        .open(CONTEXT, &read_record(stream)?)?
        .try_into()
        .map_err(|_| bad("bad hub key"))?;
    Ok(hub)
}

/// The hub side: run the exchange for the code whose password is `w`, sending the hub's
/// public key. Returns the new device's public key once both sides proved the code.
pub fn admit(
    stream: &mut (impl Read + Write),
    w: Scalar,
    hub_public: &[u8; 32],
) -> io::Result<[u8; 32]> {
    let first = read_record(stream)?;
    let me = Spake::start(Role::Hub, w)?;
    let keys = me.finish(&first)?;
    write_record(stream, &[&me.mine[..], &keys.hub_confirms].concat())?;
    let answer = read_record(stream)?;
    if answer.len() < 32 || !same(&answer[..32], &keys.device_confirms) {
        return Err(bad("wrong code"));
    }
    let mut from = Cipher::new(&keys.to_hub);
    let device: [u8; 32] = from
        .open(CONTEXT, &answer[32..])?
        .try_into()
        .map_err(|_| bad("bad device key"))?;
    let mut back = Cipher::new(&keys.to_device);
    write_record(stream, &back.seal(CONTEXT, hub_public)?)?;
    Ok(device)
}
