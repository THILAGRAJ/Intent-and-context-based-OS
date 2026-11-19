use crate::noise::{Initiator, PROLOGUE, Responder};
use crate::*;
use std::net::TcpListener;
use std::thread;

const NAME: &str = "Noise_IK_25519_ChaChaPoly_SHA256";

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret([seed; 32])
}

fn snow_builder() -> snow::Builder<'static> {
    snow::Builder::new(NAME.parse().unwrap()).prologue(PROLOGUE)
}

#[test]
fn our_device_talks_to_an_independent_noise_hub() {
    let (dev, hub) = (kp(1), kp(2));
    let mut theirs = snow_builder()
        .local_private_key(&hub.secret_bytes())
        .build_responder()
        .unwrap();
    let mut ours = Initiator::new(kp(1), Keypair::generate().unwrap(), hub.public);
    let m1 = ours.write_first(b"hello").unwrap();
    let mut buf = [0u8; 1024];
    let n = theirs.read_message(&m1, &mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello");
    assert_eq!(
        theirs.get_remote_static().unwrap(),
        dev.public,
        "they learn who we are"
    );
    let n = theirs.write_message(b"welcome", &mut buf).unwrap();
    let (payload, mut send, mut recv) = ours.read_second(&buf[..n]).unwrap();
    assert_eq!(payload, b"welcome");
    let mut theirs = theirs.into_transport_mode().unwrap();
    for i in 0..3 {
        let sealed = send.seal(&[], format!("to hub {i}").as_bytes()).unwrap();
        let n = theirs.read_message(&sealed, &mut buf).unwrap();
        assert_eq!(&buf[..n], format!("to hub {i}").as_bytes());
        let n = theirs.write_message(b"to device", &mut buf).unwrap();
        assert_eq!(recv.open(&[], &buf[..n]).unwrap(), b"to device");
    }
}

#[test]
fn an_independent_noise_device_talks_to_our_hub() {
    let (dev, hub) = (kp(3), kp(4));
    let mut theirs = snow_builder()
        .local_private_key(&dev.secret_bytes())
        .remote_public_key(&hub.public)
        .build_initiator()
        .unwrap();
    let mut buf = [0u8; 1024];
    let n = theirs.write_message(b"", &mut buf).unwrap();
    let (hs, who, _) = Responder::read_first(kp(4), &buf[..n]).unwrap();
    assert_eq!(who, dev.public);
    let (m2, mut send, mut recv) = hs.write_second(Keypair::generate().unwrap(), b"").unwrap();
    theirs.read_message(&m2, &mut buf).unwrap();
    let mut theirs = theirs.into_transport_mode().unwrap();
    let n = theirs.write_message(b"input", &mut buf).unwrap();
    assert_eq!(recv.open(&[], &buf[..n]).unwrap(), b"input");
    let sealed = send.seal(&[], b"screen").unwrap();
    let n = theirs.read_message(&sealed, &mut buf).unwrap();
    assert_eq!(&buf[..n], b"screen");
}

#[test]
fn a_device_that_expects_another_hub_gets_nowhere() {
    let mut ours = Initiator::new(kp(5), kp(6), kp(7).public);
    let m1 = ours.write_first(b"").unwrap();
    assert!(
        Responder::read_first(kp(8), &m1).is_err(),
        "wrong hub cannot read it"
    );
}

#[test]
fn tampering_is_detected() {
    let mut ours = Initiator::new(kp(9), kp(10), kp(11).public);
    let mut m1 = ours.write_first(b"").unwrap();
    m1[40] ^= 1;
    assert!(Responder::read_first(kp(11), &m1).is_err());
    let mut c = Cipher::new(&[1; 32]);
    let mut d = Cipher::new(&[1; 32]);
    let mut sealed = c.seal(&[], b"pay 100").unwrap();
    sealed[0] ^= 1;
    assert!(d.open(&[], &sealed).is_err());
}

#[test]
fn replayed_records_fail() {
    let (mut c, mut d) = (Cipher::new(&[2; 32]), Cipher::new(&[2; 32]));
    let a = c.seal(&[], b"one").unwrap();
    assert!(d.open(&[], &a).is_ok());
    assert!(d.open(&[], &a).is_err(), "same record twice");
}

#[test]
fn weak_keys_are_refused() {
    let me = kp(12);
    let mut zero = Initiator::new(kp(13), kp(14), [0; 32]);
    assert!(zero.write_first(b"").is_err());
    assert!(Responder::read_first(me, &[0u8; 96]).is_err());
}

/// Over real sockets: pairing decides, and big messages cross in many records.
#[test]
fn paired_devices_link_and_strangers_do_not() {
    let hub = kp(20);
    let (good, stranger) = (kp(21), kp(22));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let paired = good.public;
    let server = thread::spawn(move || {
        let mut results = vec![];
        for s in listener.incoming().take(2) {
            results.push(
                accept(s.unwrap(), &hub, |k| *k == paired).map(|(mut r, mut w, who)| {
                    let mut got = vec![0u8; 200_000];
                    r.read_exact(&mut got).unwrap();
                    w.write_all(&got).unwrap();
                    who
                }),
            );
        }
        results
    });
    let hub_pub = kp(20).public;
    let (mut r, mut w) = connect(TcpStream::connect(addr).unwrap(), &good, &hub_pub).unwrap();
    let big: Vec<u8> = (0..200_000).map(|i| (i % 251) as u8).collect();
    w.write_all(&big).unwrap();
    let mut back = vec![0u8; big.len()];
    r.read_exact(&mut back).unwrap();
    assert_eq!(back, big);
    let s = TcpStream::connect(addr).unwrap();
    assert!(
        connect(s, &stranger, &hub_pub).is_err(),
        "a stranger gets no answer"
    );
    let results = server.join().unwrap();
    assert_eq!(*results[0].as_ref().unwrap(), good.public);
    assert_eq!(
        results[1].as_ref().unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn keyring_pairs_devices() {
    use crate::keyring::*;
    let dir = std::env::temp_dir().join(format!("fabric-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let hub = new_hub(&dir).unwrap();
    assert!(new_hub(&dir).is_err(), "never overwrite a hub key");
    let phone = pair_device(&dir, "phone").unwrap();
    assert!(pair_device(&dir, "phone").is_err());
    assert!(pair_device(&dir, "../x").is_err());
    let dev_dir = dir.join("devices/phone");
    assert_eq!(device_key(&dev_dir).unwrap().public, phone);
    assert_eq!(hub_public(&dev_dir).unwrap(), hub);
    assert_eq!(hub_key(&dir).unwrap().public, hub);
    assert_eq!(paired(&dir).unwrap(), vec![(phone, "phone".to_string())]);
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(dev_dir.join("device.secret"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o077, 0, "secret keys are private");
    assert_eq!(from_hex(&to_hex(&[7; 32])), Some([7; 32]));
    assert_eq!(from_hex("zz"), None);
}

mod pairing {
    use crate::keyring::{self, invite, invite_open, take_invite};
    use crate::pair::{CODE_SECS, admit, join, new_code, normalize, password};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    /// Run a device with `typed` against a hub expecting `code`.
    fn exchange(code: &str, typed: &str) -> (std::io::Result<[u8; 32]>, std::io::Result<[u8; 32]>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let w = password(&normalize(code).unwrap());
        let hub = thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            admit(&mut s, w, &[2; 32])
        });
        let mut s = TcpStream::connect(addr).unwrap();
        let device = join(&mut s, typed, &[1; 32]);
        drop(s);
        (device, hub.join().unwrap())
    }

    #[test]
    fn codes_are_short_typeable_and_forgiving() {
        let c = new_code().unwrap();
        assert_eq!(c.len(), 11, "{c}");
        assert_eq!(
            normalize(&c.to_lowercase().replace('-', " ")),
            normalize(&c)
        );
        assert!(
            normalize("O0I1L-ABCDE").is_none(),
            "no look-alike characters"
        );
        assert!(normalize("ABC").is_none());
    }

    #[test]
    fn the_right_code_swaps_public_keys() {
        let code = new_code().unwrap();
        let (device, hub) = exchange(&code, &code.to_lowercase());
        assert_eq!(device.unwrap(), [2; 32], "the device learns the hub's key");
        assert_eq!(hub.unwrap(), [1; 32], "the hub learns the device's key");
    }

    #[test]
    fn a_wrong_code_gets_nothing_on_either_side() {
        let (device, hub) = exchange("23456-789AB", "23456-789AC");
        assert!(device.is_err() && hub.is_err());
    }

    #[test]
    fn an_invite_works_once_and_expires() {
        let dir = std::env::temp_dir().join(format!("fabric-invite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        keyring::new_hub(&dir).unwrap();
        let code = invite(&dir, "nokia", 100).unwrap();
        assert!(invite_open(&dir, 100));
        let (w, name) = take_invite(&dir, 100).unwrap();
        assert_eq!(w, password(&normalize(&code).unwrap()));
        assert_eq!(name, "nokia");
        assert!(take_invite(&dir, 100).is_none(), "one attempt only");
        invite(&dir, "nokia", 100).unwrap();
        assert!(!invite_open(&dir, 101 + CODE_SECS));
        assert!(take_invite(&dir, 101 + CODE_SECS).is_none(), "expired");
        keyring::add_paired(&dir, &[9; 32], "nokia").unwrap();
        assert!(invite(&dir, "nokia", 100).is_err(), "already paired");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
