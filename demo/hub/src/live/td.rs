//! Telegram through TDLib, Telegram's own client library, on the hub: one more way for the
//! common engine to reach an app, beside the web and MCP. The app's file lists TDLib's
//! functions as tools (`"method": "TD"`, `"path": "/getChats"`), and its calls go to
//! `td://telegram/<function>` with a JSON object built from the checked arguments.
//!
//! What the file can never choose: where Telegram's data lives on the hub, and the key it
//! is encrypted with. `setTdlibParameters` takes only the person's app id and hash from
//! the call; the hub fills in its own directory and key (kept in the vault).
//!
//! TDLib is loaded when the hub starts (`libtdjson.so`); without it, Telegram says so and
//! nothing else changes.

use super::mcp::string;
use super::{Net, Reply, Request};
use crate::apps::json::Json;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A TDLib call's JSON object: `@type` is the function; dotted names nest (`text.text`),
/// so a file can describe TDLib's typed objects without code. Values are JSON already.
pub fn body(function: &str, values: &[(String, String)]) -> Result<String, String> {
    enum Node {
        Leaf(String),
        Obj(Vec<(String, Node)>),
    }
    fn put(n: &mut Vec<(String, Node)>, path: &[&str], v: String) {
        let (k, rest) = (path[0], &path[1..]);
        n.retain(|(x, c)| x != k || (!rest.is_empty() && matches!(c, Node::Obj(_))));
        if rest.is_empty() {
            n.push((k.into(), Node::Leaf(v)));
            return;
        }
        let i = match n.iter().position(|(x, _)| x == k) {
            Some(i) => i,
            None => {
                n.push((k.into(), Node::Obj(vec![])));
                n.len() - 1
            }
        };
        if let Node::Obj(c) = &mut n[i].1 {
            put(c, rest, v);
        }
    }
    fn write(n: &[(String, Node)]) -> String {
        let parts: Vec<String> = n
            .iter()
            .map(|(k, c)| {
                let v = match c {
                    Node::Leaf(v) => v.clone(),
                    Node::Obj(o) => write(o),
                };
                format!("{}:{v}", string(k))
            })
            .collect();
        format!("{{{}}}", parts.join(","))
    }
    let mut root = vec![("@type".to_string(), Node::Leaf(string(function)))];
    for (k, v) in values {
        let path: Vec<&str> = k.split('.').collect();
        if path.len() > 4 || path.iter().any(|p| p.is_empty()) || path[0] == "@type" {
            return Err(format!("{function}: bad name {k}"));
        }
        put(&mut root, &path, v.clone());
    }
    Ok(write(&root))
}

/// A fixed value from the file as JSON: whole numbers and true/false as they are, any
/// other text as a string.
pub fn value(v: &str) -> String {
    match v {
        "true" | "false" => v.into(),
        _ if v.parse::<i64>().is_ok() => v.into(),
        _ => string(v),
    }
}

/// TDLib's answer as a reply the engine reads like a web service's: an `error` object
/// becomes its code (TDLib uses 400, 401, 404, 406, 429 as the web does).
pub fn reply(answer: &Json, raw: &str) -> Reply {
    if answer.get("@type").and_then(Json::str) == Some("error") {
        let code = answer.get("code").and_then(Json::num).unwrap_or(400.0);
        return Reply {
            status: (code as u16).clamp(400, 599),
            body: answer
                .get("message")
                .and_then(Json::str)
                .unwrap_or("")
                .into(),
            ..Default::default()
        };
    }
    Reply {
        status: 200,
        body: raw.into(),
        ..Default::default()
    }
}

type Send = unsafe extern "C" fn(i32, *const c_char);
type Receive = unsafe extern "C" fn(f64) -> *const c_char;
type Execute = unsafe extern "C" fn(*const c_char) -> *const c_char;
type Create = unsafe extern "C" fn() -> i32;

// Only a hub built against the system's C library can load TDLib; a fully static build
// (the device images) has no loader, so Telegram says it isn't available there.
#[cfg(target_env = "gnu")]
#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(file: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

#[cfg(not(target_env = "gnu"))]
unsafe fn dlopen(_: *const c_char, _: i32) -> *mut c_void {
    std::ptr::null_mut()
}

#[cfg(not(target_env = "gnu"))]
unsafe fn dlsym(_: *mut c_void, _: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}

struct Lib {
    send: Send,
    receive: Receive,
    client: i32,
}

/// The hub's one TDLib client. Calls take turns: each is sent with its own `@extra`, and
/// answers are read until its own comes back (updates are dropped: the engine looks again).
pub struct TdJson {
    lib: Option<Lib>,
    next: Mutex<u64>,
    dir: String,
    /// The key Telegram's local data is encrypted with, base64.
    key: String,
}

impl TdJson {
    /// Load TDLib; `dir` is where its data lives, `key` 32 bytes it is encrypted with.
    pub fn new(dir: &std::path::Path, key: &[u8; 32]) -> TdJson {
        // SAFETY: dlopen/dlsym with valid C strings; each symbol is TDLib's documented
        // td_json_client function of exactly this signature.
        let lib = unsafe {
            let h = dlopen(c"libtdjson.so".as_ptr(), 2);
            let sym = |n: &CStr| {
                (!h.is_null())
                    .then(|| dlsym(h, n.as_ptr()))
                    .filter(|p| !p.is_null())
            };
            match (
                sym(c"td_create_client_id"),
                sym(c"td_send"),
                sym(c"td_receive"),
                sym(c"td_execute"),
            ) {
                (Some(c), Some(s), Some(r), Some(e)) => {
                    let execute: Execute = std::mem::transmute::<*mut c_void, Execute>(e);
                    // Only errors in TDLib's own log, which never holds what was typed.
                    execute(
                        c"{\"@type\":\"setLogVerbosityLevel\",\"new_verbosity_level\":1}".as_ptr(),
                    );
                    let create: Create = std::mem::transmute::<*mut c_void, Create>(c);
                    Some(Lib {
                        send: std::mem::transmute::<*mut c_void, Send>(s),
                        receive: std::mem::transmute::<*mut c_void, Receive>(r),
                        client: create(),
                    })
                }
                _ => None,
            }
        };
        TdJson {
            lib,
            next: Mutex::new(1),
            dir: dir.to_string_lossy().into(),
            key: base64(key),
        }
    }

    /// The parameters TDLib starts with: the person's app id and hash from the call, and
    /// everything else the hub's own.
    fn parameters(&self, call: &Json) -> Result<String, String> {
        let id = call.get("api_id").and_then(Json::num).ok_or("no app id")?;
        let hash = call
            .get("api_hash")
            .and_then(Json::str)
            .ok_or("no app hash")?;
        Ok(format!(
            "{{\"@type\":\"setTdlibParameters\",\"use_test_dc\":false,\
             \"database_directory\":{dir},\"files_directory\":{dir},\
             \"database_encryption_key\":{key},\"use_file_database\":false,\
             \"use_chat_info_database\":true,\"use_message_database\":true,\
             \"use_secret_chats\":false,\"api_id\":{id},\"api_hash\":{hash},\
             \"system_language_code\":\"en\",\"device_model\":\"Fabric hub\",\
             \"system_version\":\"Linux\",\"application_version\":\"0.1\"}}",
            dir = string(&self.dir),
            key = string(&self.key),
            id = id as i64,
            hash = string(hash),
        ))
    }
}

impl Net for TdJson {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        let lib = self
            .lib
            .as_ref()
            .ok_or("Telegram's library (libtdjson) isn't installed on the hub")?;
        let call = Json::parse(r.body.as_deref().unwrap_or("")).ok_or("not a TDLib call")?;
        let function = call.get("@type").and_then(Json::str).ok_or("no function")?;
        let text = match function {
            "setTdlibParameters" => self.parameters(&call)?,
            _ => r.body.clone().unwrap_or_default(),
        };
        let mut next = self.next.lock().unwrap();
        *next += 1;
        let extra = next.to_string();
        let text = format!("{{\"@extra\":{},{}", string(&extra), &text[1..]);
        let c = CString::new(text).map_err(|_| "a NUL in the call")?;
        // SAFETY: a valid client id and C string; TDLib copies the request.
        unsafe { (lib.send)(lib.client, c.as_ptr()) };
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            // SAFETY: TDLib's answer stays valid until the next receive, and is copied out.
            let got = unsafe {
                let p = (lib.receive)(1.0);
                (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
            };
            let Some(raw) = got else { continue };
            let Some(answer) = Json::parse(&raw) else {
                continue;
            };
            if answer.get("@extra").and_then(Json::str) == Some(extra.as_str()) {
                return Ok(reply(&answer, &raw));
            }
        }
        Err("Telegram didn't answer in time".into())
    }
}

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(match i <= c.len() {
                true => A[(n >> (18 - 6 * i) & 63) as usize] as char,
                false => '=',
            });
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_built_from_dotted_names_and_typed_values() {
        let b = body(
            "sendMessage",
            &[
                ("chat_id".into(), "42".into()),
                (
                    "input_message_content.@type".into(),
                    value("inputMessageText"),
                ),
                (
                    "input_message_content.text.@type".into(),
                    value("formattedText"),
                ),
                (
                    "input_message_content.text.text".into(),
                    string("hi \"there\""),
                ),
            ],
        )
        .unwrap();
        assert_eq!(
            b,
            r#"{"@type":"sendMessage","chat_id":42,"input_message_content":{"@type":"inputMessageText","text":{"@type":"formattedText","text":"hi \"there\""}}}"#
        );
        assert!(
            body("getMe", &[("@type".into(), string("logOut"))]).is_err(),
            "the function is the tool's"
        );
        assert!(body("getMe", &[("a..b".into(), "1".into())]).is_err());
    }

    #[test]
    fn errors_read_like_a_web_service() {
        let e = Json::parse(
            r#"{"@type":"error","code":429,"message":"Too Many Requests: retry after 5"}"#,
        )
        .unwrap();
        assert_eq!(reply(&e, "").status, 429);
        let ok = Json::parse(r#"{"@type":"ok"}"#).unwrap();
        assert_eq!(reply(&ok, "{}").status, 200);
        assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
        assert_eq!(base64(b"abc"), "YWJj");
    }
}
