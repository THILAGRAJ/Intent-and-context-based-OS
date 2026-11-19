//! The optional AI composer (stage D10). A hosted model (Ollama, never run on the hub)
//! suggests which task should lead on each device; fixed Rust rules decide whether the
//! suggestion is used. The model never writes a screen, never acts, and never sees a
//! task's facts (prices, messages, addresses): only ids, titles, importance and timing.
//! Titles are outside text and may try to steer the model, which is why its answer is only
//! a choice among tasks the fixed rules already allow, never new content.
//!
//! Rules a suggestion must pass (`validate`), and keeps passing while it is used:
//! - the device kind is linked, and the task is live, fits that kind and is not a question
//!   waiting for a yes;
//! - a Now-level task always wins, and so does anything the person touched or asked for in
//!   the last two minutes;
//! - it expires after `KEEP_SECS`, so a silent model leaves the rule-based composer in charge.
//!
//! Settings: FABRIC_OLLAMA (base URL, https), FABRIC_OLLAMA_MODEL (default llama3.2),
//! FABRIC_OLLAMA_KEY (optional bearer key; sent through curl's stdin, never its arguments),
//! FABRIC_OLLAMA_EVERY (seconds between suggestions, default 30).

use crate::actions::CONFIRM;
use crate::apps::json::Json;
use crate::moment::{Moment, Task};

pub const KEEP_SECS: u64 = 90;
/// A touch or a question this recent outranks any suggestion.
pub const PERSON_FIRST_SECS: u64 = 120;

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// Device kind and the task to lead there.
    pub leaders: Vec<(String, &'static str)>,
    pub why: String,
    pub at: u64,
}

pub struct Ollama {
    pub url: String,
    pub model: String,
    pub key: Option<String>,
    pub every: u64,
}

/// Whether `url` is plain HTTP to this machine: the host must be exactly localhost or
/// 127.0.0.1 (so `http://localhost.example.com` is not).
pub fn is_local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    matches!(host, "localhost" | "127.0.0.1")
}

impl Ollama {
    /// The configured model, if any. Only HTTPS, or plain HTTP to this machine.
    pub fn from_env() -> Option<Ollama> {
        let url = std::env::var("FABRIC_OLLAMA").ok()?;
        let url = url.trim_end_matches('/').to_string();
        let local = is_local(&url);
        if !url.starts_with("https://") && !local {
            eprintln!("FABRIC_OLLAMA must be an https:// address");
            return None;
        }
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Some(Ollama {
            url,
            model: var("FABRIC_OLLAMA_MODEL").unwrap_or_else(|| "llama3.2".into()),
            key: var("FABRIC_OLLAMA_KEY"),
            every: var("FABRIC_OLLAMA_EVERY")
                .and_then(|v| v.parse().ok())
                .unwrap_or(30)
                .max(10),
        })
    }

    /// curl's configuration for one chat request, given on stdin so the key stays out of
    /// the process list.
    pub fn curl_config(&self, body: &str) -> String {
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let mut c = format!(
            "url = {}\nheader = \"Content-Type: application/json\"\n",
            q(&format!("{}/api/chat", self.url))
        );
        if let Some(k) = &self.key {
            c += &format!("header = {}\n", q(&format!("Authorization: Bearer {k}")));
        }
        c += &format!("data-binary = {}\n", q(body));
        c
    }

    /// Ask the model. Returns its answer's text.
    pub fn ask(&self, prompt: &str) -> Result<String, String> {
        use std::io::Write;
        let body = request(&self.model, prompt);
        let mut child = std::process::Command::new("curl")
            .args([
                "-sf",
                "--proto",
                "=https,http",
                "--max-time",
                "60",
                "-K",
                "-",
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("curl: {e}"))?;
        let config = self.curl_config(&body);
        child
            .stdin
            .take()
            .expect("piped")
            .write_all(config.as_bytes())
            .map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("model request failed: {}", out.status));
        }
        let text = String::from_utf8(out.stdout).map_err(|_| "not UTF-8".to_string())?;
        Json::parse(&text)
            .and_then(|j| j.get("message")?.get("content")?.str().map(String::from))
            .ok_or_else(|| "no message in the model's answer".into())
    }
}

/// A JSON string literal.
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            c if (c as u32) < 0x20 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

fn request(model: &str, prompt: &str) -> String {
    let system = "You arrange the screens of Fabric, a personal OS. For each device, pick the \
        id of the one task that should lead there right now, from the tasks listed. Prefer \
        what the person needs next. Answer only JSON: {\"leaders\": {\"<device>\": \"<task \
        id>\"}, \"why\": \"<under 12 words>\"}";
    format!(
        "{{\"model\":{},\"stream\":false,\"format\":\"json\",\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
        js(model),
        js(system),
        js(prompt)
    )
}

/// What the model is told: devices and live tasks, without any task's facts.
pub fn prompt(m: &Moment, kinds: &[String], now: u64) -> String {
    let mut p = format!("Devices: {}\nTasks:\n", kinds.join(", "));
    for t in m.tasks.iter().filter(|t| t.live() && t.id != CONFIRM) {
        p += &format!("- id {}: {} (importance {}", t.id, t.title, t.importance);
        if let Some(d) = t.deadline.filter(|&d| d > now) {
            p += &format!(", due in {} min", (d - now).div_ceil(60));
        }
        if !t.fits.is_empty() {
            p += &format!(", only on {}", t.fits.join("/"));
        }
        p += ")\n";
    }
    p + &format!("Just now: {}\n", m.cause)
}

/// Read the model's answer and keep only what the rules allow.
pub fn validate(answer: &str, m: &Moment, kinds: &[String], now: u64) -> Option<Suggestion> {
    let j = Json::parse(answer.trim())?;
    let Json::Obj(map) = j.get("leaders")? else {
        return None;
    };
    let mut leaders = vec![];
    for (kind, id) in map {
        let (Some(kind), Some(id)) = (kinds.iter().find(|k| *k == kind), id.str()) else {
            continue;
        };
        if let Some(t) = m.tasks.iter().find(|t| t.id == id)
            && allowed(t, kind)
            && !leaders.iter().any(|(k, _)| k == kind)
        {
            leaders.push((kind.clone(), t.id));
        }
    }
    let why: String = j
        .get("why")
        .and_then(Json::str)
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    (!leaders.is_empty()).then_some(Suggestion {
        leaders,
        why,
        at: now,
    })
}

fn allowed(t: &Task, kind: &str) -> bool {
    t.live() && t.fits(kind) && t.id != CONFIRM
}

/// The suggested leader for a device kind, if the suggestion still stands and the rules
/// still allow it. The person and Now-level tasks come first.
pub fn leader_for<'a>(m: &'a Moment, kind: &str, now: u64) -> Option<&'a Task> {
    let s = m.suggestion.as_ref().filter(|s| now <= s.at + KEEP_SECS)?;
    let person_first = m.tasks.iter().any(|t| {
        t.live() && (t.now_level || t.last_touch.is_some_and(|at| now < at + PERSON_FIRST_SECS))
    });
    if person_first {
        return None;
    }
    let (_, id) = s.leaders.iter().find(|(k, _)| k == kind)?;
    m.tasks.iter().find(|t| t.id == *id && allowed(t, kind))
}
