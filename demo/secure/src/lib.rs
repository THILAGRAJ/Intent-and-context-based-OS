//! The Fabric secure link (demo): every device is paired with the hub, and every link is
//! authenticated and encrypted before any Fabric message crosses it.
//!
//! - **Pairing:** the hub and each device have a long-term X25519 key. A device knows the
//!   hub's public key; the hub keeps a list of the public keys of its paired devices
//!   (`keyring`). Nothing else can join.
//! - **Handshake:** Noise IK (`Noise_IK_25519_ChaChaPoly_SHA256`, noiseprotocol.org rev 34),
//!   with the device as initiator. One round trip; both sides are authenticated, the
//!   device's identity is hidden from eavesdroppers, and each link gets fresh keys
//!   (forward secrecy).
//! - **Records:** after the handshake, bytes travel in records of a 2-byte big-endian
//!   length and a ChaCha20-Poly1305 ciphertext, each with its own counter nonce. A
//!   record that fails to authenticate ends the link.
//!
//! - **Pairing by code** (`pair`): a device can also be paired by typing a one-time code
//!   from the hub, checked with SPAKE2 so the code cannot be guessed offline.
//!
//! Only audited primitives are used (x25519-dalek, chacha20poly1305, sha2, hmac); the
//! protocol logic is ours and is checked against an independent Noise implementation.

pub mod keyring;
mod noise;
pub mod pair;
pub mod seal;

pub use noise::{Keypair, accept, connect};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use std::io::{self, Read, Write};
use std::net::TcpStream;

/// Fresh random bytes from the system (a key for a local store).
pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(b)
}

/// The largest record Noise allows, and the plaintext that fits in it.
pub const MAX_RECORD: usize = 65535;
const TAG: usize = 16;
const MAX_PLAIN: usize = MAX_RECORD - TAG;

/// One direction of an established link: a key and the next nonce.
pub(crate) struct Cipher {
    aead: ChaCha20Poly1305,
    n: u64,
}

impl Cipher {
    pub(crate) fn new(key: &[u8; 32]) -> Cipher {
        Cipher {
            aead: ChaCha20Poly1305::new(Key::from_slice(key)),
            n: 0,
        }
    }

    fn nonce(n: u64) -> Nonce {
        let mut b = [0u8; 12];
        b[4..].copy_from_slice(&n.to_le_bytes());
        b.into()
    }

    pub(crate) fn seal(&mut self, ad: &[u8], plain: &[u8]) -> io::Result<Vec<u8>> {
        let n = self.next()?;
        self.aead
            .encrypt(
                &Self::nonce(n),
                Payload {
                    msg: plain,
                    aad: ad,
                },
            )
            .map_err(|_| bad("encryption failed"))
    }

    pub(crate) fn open(&mut self, ad: &[u8], sealed: &[u8]) -> io::Result<Vec<u8>> {
        let n = self.next()?;
        self.aead
            .decrypt(
                &Self::nonce(n),
                Payload {
                    msg: sealed,
                    aad: ad,
                },
            )
            .map_err(|_| bad("a record failed to authenticate"))
    }

    fn next(&mut self) -> io::Result<u64> {
        // Noise reserves the last nonce; a link this long must be restarted.
        if self.n == u64::MAX {
            return Err(bad("nonces used up; reconnect"));
        }
        self.n += 1;
        Ok(self.n - 1)
    }
}

pub(crate) fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

pub(crate) fn write_record(w: &mut impl Write, body: &[u8]) -> io::Result<()> {
    let len = u16::try_from(body.len()).map_err(|_| bad("record too long"))?;
    let mut out = Vec::with_capacity(2 + body.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(body);
    w.write_all(&out)
}

pub(crate) fn read_record(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    r.read_exact(&mut len)?;
    let mut body = vec![0u8; u16::from_be_bytes(len) as usize];
    r.read_exact(&mut body)?;
    Ok(body)
}

/// The receiving half of a secure link. Reads decrypted bytes.
pub struct SecureReader {
    stream: TcpStream,
    cipher: Cipher,
    buf: Vec<u8>,
    at: usize,
}

/// The sending half of a secure link. Each write goes out as whole records.
pub struct SecureWriter {
    stream: TcpStream,
    cipher: Cipher,
}

impl SecureReader {
    pub(crate) fn new(stream: TcpStream, cipher: Cipher) -> Self {
        SecureReader {
            stream,
            cipher,
            buf: vec![],
            at: 0,
        }
    }

    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }
}

impl SecureWriter {
    pub(crate) fn new(stream: TcpStream, cipher: Cipher) -> Self {
        SecureWriter { stream, cipher }
    }

    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }
}

impl Read for SecureReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at == self.buf.len() {
            let sealed = read_record(&mut self.stream)?;
            self.buf = self.cipher.open(&[], &sealed)?;
            self.at = 0;
        }
        let n = out.len().min(self.buf.len() - self.at);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

impl Write for SecureWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let chunk = &data[..data.len().min(MAX_PLAIN)];
        let sealed = self.cipher.seal(&[], chunk)?;
        write_record(&mut self.stream, &sealed)?;
        Ok(chunk.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
mod tests;
