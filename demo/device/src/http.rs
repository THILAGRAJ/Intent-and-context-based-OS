//! Minimal HTTP/1.1 for the developer simulator (std only).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;

const MAX_HEAD: usize = 8 * 1024;

#[derive(Debug, Default, PartialEq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub origin: Option<String>,
    pub host: Option<String>,
}

impl Request {
    pub fn param(&self, key: &str) -> Option<&str> {
        self.query
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    }

    /// Only requests addressed to one of `hosts` count, which stops DNS rebinding (another
    /// site pointing its own name at this address). A request from another web page carries
    /// that page's Origin, so a present Origin must be our own page.
    pub fn trusted(&self, hosts: &[String]) -> bool {
        let Some(h) = self.host.as_ref().filter(|h| hosts.contains(h)) else {
            return false;
        };
        self.origin
            .as_ref()
            .is_none_or(|o| *o == format!("http://{h}"))
    }
}

/// Read the request head. Bodies are not used by the simulator and are ignored.
pub fn read_request(stream: &TcpStream) -> io::Result<Request> {
    let mut r = BufReader::new(stream.take(MAX_HEAD as u64));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bad request line",
        ));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut req = Request {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        ..Request::default()
    };
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let v = Some(v.trim().to_string());
            match k.trim().to_ascii_lowercase().as_str() {
                "origin" => req.origin = v,
                "host" => req.host = v,
                _ => {}
            }
        }
    }
    Ok(req)
}

pub fn respond(
    mut s: &TcpStream,
    status: &str,
    ctype: &str,
    extra: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    )?;
    s.write_all(body)
}
