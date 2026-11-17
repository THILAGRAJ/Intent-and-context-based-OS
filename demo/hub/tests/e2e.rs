//! Starts the real hub, joins two simulated devices and checks an input reaches both.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Hub(Child);
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn start() -> (Hub, String) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(env!("CARGO_BIN_EXE_fabric-demo-hub"))
        .env("FABRIC_DEMO_ADDR", &addr)
        .spawn()
        .unwrap();
    let t = Instant::now();
    while TcpStream::connect(&addr).is_err() {
        assert!(t.elapsed() < Duration::from_secs(5), "hub did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    (Hub(child), addr)
}

fn request(addr: &str, head: &str, body: &str) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s, "{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn subscribe(addr: &str, kind: &str) -> BufReader<TcpStream> {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "GET /events?device={kind} HTTP/1.1\r\n\r\n").unwrap();
    BufReader::new(s)
}

/// Read SSE lines until one contains `needle`.
fn wait_for(r: &mut BufReader<TcpStream>, needle: &str) -> String {
    let mut line = String::new();
    loop {
        line.clear();
        assert!(
            r.read_line(&mut line).unwrap() > 0,
            "stream closed before {needle}"
        );
        if line.contains(needle) {
            return line;
        }
    }
}

#[test]
fn asking_on_phone_recomposes_every_device() {
    let (_hub, addr) = start();
    let mut phone = subscribe(&addr, "phone");
    wait_for(&mut phone, "Feather Run 3");
    let mut tv = subscribe(&addr, "tv");
    wait_for(&mut tv, "event: hello");
    wait_for(&mut tv, "event: screen");

    let resp = request(&addr, "POST /input?device=phone HTTP/1.1", "read my update");
    assert!(resp.contains("\"known\":true"), "{resp}");
    let line = wait_for(&mut phone, "asked for standup");
    assert!(line.contains("\"leader\":{\"id\":\"standup\""), "{line}");
    wait_for(&mut tv, "on your phone");
}

#[test]
fn rejects_unknown_device_and_paths() {
    let (_hub, addr) = start();
    assert!(request(&addr, "POST /input?device=toaster HTTP/1.1", "x").starts_with("HTTP/1.1 400"));
    assert!(request(&addr, "GET /nope HTTP/1.1", "").starts_with("HTTP/1.1 404"));
    let page = request(&addr, "GET /?device=tv HTTP/1.1", "");
    assert!(page.contains("EventSource"));
}
