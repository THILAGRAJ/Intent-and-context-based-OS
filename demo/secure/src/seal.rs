//! Sealed secrets: a sign-in a person types is sealed on their device to the hub's key, so
//! only the hub's vault can open it. Nothing on the way (the device's screen and memory
//! after sending, the hub's Moment, its logs, any model) ever holds it in the clear.
//!
//! A seal is `ephemeral public key (32) || ChaCha20-Poly1305 ciphertext`, with the key and
//! nonce taken from HKDF-SHA256 over the X25519 result, both public keys and a label, so a
//! seal can never be mistaken for a link record or any other use of the hub's key. The
//! vault's files are locked at rest with a key derived from the hub's secret the same way.

use crate::Keypair;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::io;
use x25519_dalek::{PublicKey, StaticSecret};

const SEAL: &[u8] = b"fabric-seal/1";
const REST: &[u8] = b"fabric-vault-at-rest/1";

fn hkdf(ikm: &[u8], info: &[&[u8]]) -> ([u8; 32], [u8; 12]) {
    let mac = |k: &[u8], parts: &[&[u8]]| -> [u8; 32] {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(k).expect("any key length");
        for p in parts {
            m.update(p);
        }
        m.finalize().into_bytes().into()
    };
    let prk = mac(&[0u8; 32], &[ikm]);
    let mut t1 = info.to_vec();
    t1.push(&[1]);
    let key = mac(&prk, &t1);
    let mut t2: Vec<&[u8]> = vec![&key];
    t2.extend_from_slice(info);
    t2.push(&[2]);
    let n = mac(&prk, &t2);
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&n[..12]);
    (key, nonce)
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// Seal `secret` so only the holder of `to`'s private key can open it. `about` (which
/// app's sign-in it is) is bound in, so a seal cannot be replayed to another app.
pub fn seal(to: &[u8; 32], about: &str, secret: &[u8]) -> io::Result<Vec<u8>> {
    let e = Keypair::generate()?;
    let shared = StaticSecret::from(e.secret_bytes()).diffie_hellman(&PublicKey::from(*to));
    if !shared.was_contributory() {
        return Err(bad("weak hub key"));
    }
    let (key, nonce) = hkdf(shared.as_bytes(), &[SEAL, &e.public, to]);
    let c = ChaCha20Poly1305::new(Key::from_slice(&key))
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: secret,
                aad: about.as_bytes(),
            },
        )
        .map_err(|_| bad("seal failed"))?;
    Ok([e.public.as_slice(), &c].concat())
}

/// Open a seal made for `me`; fails for anything altered, or sealed for another app.
pub fn open(me: &Keypair, about: &str, sealed: &[u8]) -> io::Result<Vec<u8>> {
    if sealed.len() < 32 + 16 {
        return Err(bad("short seal"));
    }
    let mut epk = [0u8; 32];
    epk.copy_from_slice(&sealed[..32]);
    let shared = StaticSecret::from(me.secret_bytes()).diffie_hellman(&PublicKey::from(epk));
    if !shared.was_contributory() {
        return Err(bad("weak seal key"));
    }
    let (key, nonce) = hkdf(shared.as_bytes(), &[SEAL, &epk, &me.public]);
    ChaCha20Poly1305::new(Key::from_slice(&key))
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &sealed[32..],
                aad: about.as_bytes(),
            },
        )
        .map_err(|_| bad("seal does not open"))
}

/// The key that locks the vault at rest, derived from the hub's own secret.
pub struct RestKey([u8; 32]);

impl RestKey {
    pub fn of(hub: &Keypair) -> RestKey {
        RestKey(hkdf(&hub.secret_bytes(), &[REST]).0)
    }

    /// Lock `text` as `nonce (12) || ciphertext`, with a fresh random nonce each time.
    pub fn lock(&self, name: &str, text: &[u8]) -> io::Result<Vec<u8>> {
        let mut nonce = [0u8; 12];
        getrandom::getrandom(&mut nonce).map_err(|e| io::Error::other(e.to_string()))?;
        let c = ChaCha20Poly1305::new(Key::from_slice(&self.0))
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: text,
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| bad("lock failed"))?;
        Ok([nonce.as_slice(), &c].concat())
    }

    pub fn unlock(&self, name: &str, data: &[u8]) -> io::Result<Vec<u8>> {
        if data.len() < 12 + 16 {
            return Err(bad("short vault file"));
        }
        ChaCha20Poly1305::new(Key::from_slice(&self.0))
            .decrypt(
                Nonce::from_slice(&data[..12]),
                Payload {
                    msg: &data[12..],
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| bad("vault file does not open"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hub_opens_a_seal_and_only_for_its_app() {
        let hub = Keypair::generate().unwrap();
        let other = Keypair::generate().unwrap();
        let s = seal(&hub.public, "Splitwise", b"my-key").unwrap();
        assert_eq!(open(&hub, "Splitwise", &s).unwrap(), b"my-key");
        assert!(open(&other, "Splitwise", &s).is_err());
        assert!(open(&hub, "YouTube", &s).is_err());
        let mut t = s.clone();
        *t.last_mut().unwrap() ^= 1;
        assert!(open(&hub, "Splitwise", &t).is_err());
        // Two seals of the same secret look unrelated.
        assert_ne!(s, seal(&hub.public, "Splitwise", b"my-key").unwrap());
    }

    #[test]
    fn the_vault_locks_at_rest_with_the_hubs_key() {
        let hub = Keypair::generate().unwrap();
        let k = RestKey::of(&hub);
        let l = k.lock("splitwise", b"key=abc").unwrap();
        assert!(!l.windows(3).any(|w| w == b"abc"));
        assert_eq!(k.unlock("splitwise", &l).unwrap(), b"key=abc");
        assert!(k.unlock("youtube", &l).is_err());
        assert!(
            RestKey::of(&Keypair::generate().unwrap())
                .unlock("splitwise", &l)
                .is_err()
        );
    }
}
