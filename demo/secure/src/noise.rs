//! Noise IK, exactly as the Noise specification (revision 34) defines it, for
//! `Noise_IK_25519_ChaChaPoly_SHA256`:
//!
//! ```text
//!   <- s
//!   ...
//!   -> e, es, s, ss
//!   <- e, ee, se
//! ```

use crate::{Cipher, SecureReader, SecureWriter, bad, read_record, write_record};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::io;
use std::net::TcpStream;
use x25519_dalek::{PublicKey, StaticSecret};

const PROTOCOL: &[u8; 32] = b"Noise_IK_25519_ChaChaPoly_SHA256";
/// Binds the handshake to Fabric's link, so keys can never be confused with another use.
pub const PROLOGUE: &[u8] = b"fabric-link/1";

/// A long-term (or one-time) X25519 key pair.
pub struct Keypair {
    secret: StaticSecret,
    pub public: [u8; 32],
}

impl Keypair {
    pub fn generate() -> io::Result<Keypair> {
        let mut b = [0u8; 32];
        getrandom::getrandom(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Keypair::from_secret(b))
    }

    pub fn from_secret(b: [u8; 32]) -> Keypair {
        let secret = StaticSecret::from(b);
        let public = PublicKey::from(&secret).to_bytes();
        Keypair { secret, public }
    }

    pub fn secret_bytes(&self) -> [u8; 32] {
        self.secret.to_bytes()
    }

    /// Diffie-Hellman; refuses a peer key that would give a known result.
    fn dh(&self, peer: &[u8; 32]) -> io::Result<[u8; 32]> {
        let shared = self.secret.diffie_hellman(&PublicKey::from(*peer));
        if !shared.was_contributory() {
            return Err(bad("weak peer key"));
        }
        Ok(shared.to_bytes())
    }
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any key length");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

/// Noise's HKDF with two outputs.
fn hkdf(ck: &[u8; 32], ikm: &[u8]) -> ([u8; 32], [u8; 32]) {
    let temp = hmac(ck, &[ikm]);
    let a = hmac(&temp, &[&[1]]);
    let b = hmac(&temp, &[&a, &[2]]);
    (a, b)
}

/// The handshake's symmetric state: chaining key, hash and the current key.
struct Symmetric {
    ck: [u8; 32],
    h: [u8; 32],
    k: Option<Cipher>,
}

impl Symmetric {
    fn new() -> Symmetric {
        let mut s = Symmetric {
            ck: *PROTOCOL,
            h: *PROTOCOL,
            k: None,
        };
        s.mix_hash(PROLOGUE);
        s
    }

    fn mix_hash(&mut self, data: &[u8]) {
        self.h = Sha256::new()
            .chain_update(self.h)
            .chain_update(data)
            .finalize()
            .into();
    }

    fn mix_key(&mut self, ikm: &[u8; 32]) {
        let (ck, k) = hkdf(&self.ck, ikm);
        self.ck = ck;
        self.k = Some(Cipher::new(&k));
    }

    fn encrypt_and_hash(&mut self, plain: &[u8]) -> io::Result<Vec<u8>> {
        let h = self.h;
        let out = match &mut self.k {
            Some(k) => k.seal(&h, plain)?,
            None => plain.to_vec(),
        };
        self.mix_hash(&out);
        Ok(out)
    }

    fn decrypt_and_hash(&mut self, data: &[u8]) -> io::Result<Vec<u8>> {
        let h = self.h;
        let out = match &mut self.k {
            Some(k) => k.open(&h, data)?,
            None => data.to_vec(),
        };
        self.mix_hash(data);
        Ok(out)
    }

    /// The two transport keys: initiator-to-responder, then responder-to-initiator.
    fn split(&self) -> (Cipher, Cipher) {
        let (a, b) = hkdf(&self.ck, &[]);
        (Cipher::new(&a), Cipher::new(&b))
    }
}

fn take<'a>(msg: &mut &'a [u8], n: usize) -> io::Result<&'a [u8]> {
    if msg.len() < n {
        return Err(bad("handshake message too short"));
    }
    let (a, b) = msg.split_at(n);
    *msg = b;
    Ok(a)
}

fn key(b: &[u8]) -> [u8; 32] {
    b.try_into().expect("32 bytes")
}

/// Initiator side, steps of message 1 then message 2. Split out so tests can drive it
/// with a fixed ephemeral key.
pub(crate) struct Initiator {
    sym: Symmetric,
    s: Keypair,
    e: Keypair,
    rs: [u8; 32],
}

impl Initiator {
    pub(crate) fn new(s: Keypair, e: Keypair, rs: [u8; 32]) -> Initiator {
        let mut sym = Symmetric::new();
        sym.mix_hash(&rs);
        Initiator { sym, s, e, rs }
    }

    pub(crate) fn write_first(&mut self, payload: &[u8]) -> io::Result<Vec<u8>> {
        let mut out = self.e.public.to_vec();
        self.sym.mix_hash(&self.e.public);
        self.sym.mix_key(&self.e.dh(&self.rs)?);
        let s = self.sym.encrypt_and_hash(&self.s.public)?;
        out.extend_from_slice(&s);
        self.sym.mix_key(&self.s.dh(&self.rs)?);
        out.extend_from_slice(&self.sym.encrypt_and_hash(payload)?);
        Ok(out)
    }

    /// Returns the payload and the (send, receive) ciphers.
    pub(crate) fn read_second(mut self, mut msg: &[u8]) -> io::Result<(Vec<u8>, Cipher, Cipher)> {
        let re = key(take(&mut msg, 32)?);
        self.sym.mix_hash(&re);
        self.sym.mix_key(&self.e.dh(&re)?);
        self.sym.mix_key(&self.s.dh(&re)?);
        let payload = self.sym.decrypt_and_hash(msg)?;
        let (send, recv) = self.sym.split();
        Ok((payload, send, recv))
    }
}

pub(crate) struct Responder {
    sym: Symmetric,
    re: [u8; 32],
    rs: [u8; 32],
}

impl Responder {
    /// Read message 1. Returns the responder state, the initiator's static key and its
    /// payload. The caller decides whether that key is allowed before answering.
    pub(crate) fn read_first(
        s: Keypair,
        mut msg: &[u8],
    ) -> io::Result<(Responder, [u8; 32], Vec<u8>)> {
        let mut sym = Symmetric::new();
        sym.mix_hash(&s.public);
        let re = key(take(&mut msg, 32)?);
        sym.mix_hash(&re);
        sym.mix_key(&s.dh(&re)?);
        let rs = key(&sym.decrypt_and_hash(take(&mut msg, 48)?)?);
        sym.mix_key(&s.dh(&rs)?);
        let payload = sym.decrypt_and_hash(msg)?;
        Ok((Responder { sym, re, rs }, rs, payload))
    }

    /// Write message 2 with a fresh ephemeral key `e`. Returns it and the (send, receive)
    /// ciphers.
    pub(crate) fn write_second(
        mut self,
        e: Keypair,
        payload: &[u8],
    ) -> io::Result<(Vec<u8>, Cipher, Cipher)> {
        let mut out = e.public.to_vec();
        self.sym.mix_hash(&e.public);
        self.sym.mix_key(&e.dh(&self.re)?);
        self.sym.mix_key(&e.dh(&self.rs)?);
        out.extend_from_slice(&self.sym.encrypt_and_hash(payload)?);
        let (to_responder, to_initiator) = self.sym.split();
        Ok((out, to_initiator, to_responder))
    }
}

fn halves(
    stream: &TcpStream,
    send: Cipher,
    recv: Cipher,
) -> io::Result<(SecureReader, SecureWriter)> {
    Ok((
        SecureReader::new(stream.try_clone()?, recv),
        SecureWriter::new(stream.try_clone()?, send),
    ))
}

/// A device opens a secure link to its hub, whose public key it was paired with.
pub fn connect(
    stream: TcpStream,
    me: &Keypair,
    hub: &[u8; 32],
) -> io::Result<(SecureReader, SecureWriter)> {
    let mut stream = stream;
    let mut hs = Initiator::new(
        Keypair::from_secret(me.secret_bytes()),
        Keypair::generate()?,
        *hub,
    );
    write_record(&mut stream, &hs.write_first(&[])?)?;
    let reply = read_record(&mut stream)?;
    let (_, send, recv) = hs.read_second(&reply)?;
    halves(&stream, send, recv)
}

/// The hub accepts a secure link from a paired device. `paired` decides from the
/// device's public key; an unknown device gets no answer. Returns the device's key too.
pub fn accept(
    stream: TcpStream,
    me: &Keypair,
    paired: impl Fn(&[u8; 32]) -> bool,
) -> io::Result<(SecureReader, SecureWriter, [u8; 32])> {
    let mut stream = stream;
    let first = read_record(&mut stream)?;
    let (hs, device, _) = Responder::read_first(Keypair::from_secret(me.secret_bytes()), &first)?;
    if !paired(&device) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "device is not paired",
        ));
    }
    let (reply, send, recv) = hs.write_second(Keypair::generate()?, &[])?;
    write_record(&mut stream, &reply)?;
    let (r, w) = halves(&stream, send, recv)?;
    Ok((r, w, device))
}
