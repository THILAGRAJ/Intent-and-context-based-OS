//! Live apps: the one shared base every real app plugs into. Apps with a web API are data
//! files read by one engine (`described`); the few that cannot be (Telegram's own protocol,
//! the phone's calendar and alarms, Swiggy's MCP server) plug in here the same way.
//!
//! An app is a `Source`. The runner (`run`) asks each source, at its own pace and never
//! while the hub is locked, what is true now; the answer is a list of `Change`s to the
//! person's activities, which the Moment takes like any other app's facts (`Moment::show`).
//! An action the person runs on a live activity goes through the usual ask-first rules in
//! `actions` and only then comes back to its app as a `Job`. Words the person types to a
//! live activity are a `Job` too, and an app may only turn them into a draft the person
//! still has to press: words alone never send, pay or record anything.
//!
//! Sign-in is each app's own, done once: a source that is signed out says what to ask,
//! the question shows as an activity, and the person types the answer on their device,
//! which seals it to the hub's key at once (`Msg::Sealed`) and keeps nothing. Only the
//! vault opens it, right before the app checks it; it is kept locked at rest and never
//! reaches a screen, the Moment, a log, a model or anyone building Fabric. Credentials are
//! attached to a request only as it is sent, after every decision about it is made.

pub mod described;
pub mod mcp;
pub mod td;

use crate::apps::describe::Description;
use crate::replay::intern;
use std::io::Write;
use std::path::PathBuf;

/// One HTTPS request. Bodies are built by the sources from encoded parts, never raw words.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl Request {
    pub fn get(url: &str) -> Request {
        Request {
            method: "GET",
            url: url.into(),
            headers: vec![],
            body: None,
        }
    }

    /// A form post (`application/x-www-form-urlencoded`), every name and value encoded.
    pub fn form(url: &str, fields: &[(String, String)]) -> Request {
        let body = fields
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        Request {
            method: "POST",
            url: url.into(),
            headers: vec![(
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            )],
            body: Some(body),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Request {
        self.headers.push((name.into(), value.into()));
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
    /// The MCP session the server opened (its `Mcp-Session-Id` header), if any.
    pub session: Option<String>,
}

/// The way out to the internet. Real requests in the hub; recorded answers in tests.
pub trait Net: Sync {
    fn send(&self, r: &Request) -> Result<Reply, String>;
}

/// Tools a linked device offers (the phone's calendar and alarms), called over the link.
pub trait Devices: Sync {
    fn call(&self, kind: &str, tool: &str, args: Vec<(String, String)>) -> Result<Reply, String>;
}

/// The way out for every app: `https://` goes to the internet, `phone://phone/<tool>` to
/// the linked phone's own tools, with the same arguments a web request would carry, and
/// `td://` to TDLib on the hub.
pub struct Router<'a> {
    pub web: &'a dyn Net,
    pub devices: &'a dyn Devices,
    /// TDLib on the hub (`td://telegram/<function>`).
    pub td: &'a dyn Net,
}

impl Net for Router<'_> {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        if r.url.starts_with("td://") {
            return self.td.send(r);
        }
        let Some(rest) = r.url.strip_prefix("phone://") else {
            return self.web.send(r);
        };
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (kind, tool) = path.split_once('/').ok_or("no tool")?;
        let form = if r.method == "POST" {
            r.body.as_deref().unwrap_or("")
        } else {
            query
        };
        let args = form
            .split('&')
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.split_once('='))
            .map(|(k, v)| (decode(k), decode(v)))
            .collect();
        self.devices.call(kind, tool, args)
    }
}

/// Where the person is, from the linked phone's own location tool, if it knows.
pub fn here(devices: &dyn Devices) -> Option<(f64, f64)> {
    let r = devices.call("phone", "location.here", vec![]).ok()?;
    let j = crate::apps::json::Json::parse(&r.body)?;
    let (lat, lon) = (j.get("lat")?.num()?, j.get("lon")?.num()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// The reverse of `encode`.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (
            b[i],
            b.get(i + 1).copied().and_then(hex),
            b.get(i + 2).copied().and_then(hex),
        ) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b'+', _, _) => {
                out.push(b' ');
                i += 1;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encoding for URLs and form bodies.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

/// HTTPS through `curl` (audited TLS) until Fabric's own transport exists. The whole
/// request goes to curl on its standard input as a config file, so keys and tokens never
/// show in the computer's process list.
pub struct Curl;

fn quoted(s: &str) -> String {
    let mut q = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => q += "\\\"",
            '\\' => q += "\\\\",
            '\n' => q += "\\n",
            '\r' => q += "\\r",
            '\t' => q += "\\t",
            c => q.push(c),
        }
    }
    q + "\""
}

/// The config curl reads for one request. A body is sent as given, never read from a file.
pub fn curl_config(r: &Request) -> Result<String, String> {
    if !r.url.starts_with("https://") {
        return Err("only https is allowed".into());
    }
    let mut c = String::from(
        "silent\nshow-error\nlocation\nproto = \"=https\"\nproto-redir = \"=https\"\n\
         max-time = 15\nmax-filesize = 4000000\nwrite-out = \"\\n%header{mcp-session-id}\\n%{http_code}\"\n",
    );
    c += &format!("request = {}\nurl = {}\n", quoted(r.method), quoted(&r.url));
    for (k, v) in &r.headers {
        if k.contains(['\n', ':']) || v.contains('\n') {
            return Err("bad header".into());
        }
        c += &format!("header = {}\n", quoted(&format!("{k}: {v}")));
    }
    if let Some(b) = &r.body {
        // `data-raw` never treats a leading @ as a file to read.
        c += &format!("data-raw = {}\n", quoted(b));
    }
    Ok(c)
}

impl Net for Curl {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        let config = curl_config(r)?;
        let mut child = std::process::Command::new("curl")
            .args(["--config", "-"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("curl: {e}"))?;
        child
            .stdin
            .take()
            .ok_or("curl: no input")?
            .write_all(config.as_bytes())
            .map_err(|e| format!("curl: {e}"))?;
        let out = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        let text = String::from_utf8(out.stdout).map_err(|_| "not UTF-8")?;
        // The body, then the MCP session header (empty if none; curl older than 7.84
        // prints the variable itself), then the status (see `curl_config`'s write-out).
        let (rest, code) = text.rsplit_once('\n').unwrap_or(("", &text));
        let (body, session) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let session = session.trim();
        match code.trim().parse::<u16>() {
            Ok(status) if status > 0 => Ok(Reply {
                status,
                body: body.to_string(),
                session: (!session.is_empty()
                    && !session.starts_with('%')
                    && session.len() <= 128
                    && session.chars().all(|c| c.is_ascii_graphic()))
                .then(|| session.to_string()),
            }),
            _ => Err(format!("{}: no answer", host(&r.url))),
        }
    }
}

/// The host part of a URL, the only part of a request that may be logged.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?']).next().unwrap_or(rest)
}

/// Where apps' sign-ins are kept: one file per app under the hub's keys, locked at rest
/// with a key derived from the hub's secret (`fabric_secure::seal::RestKey`) and readable
/// only by the hub's own user. Only the vault opens a sealed sign-in.
pub struct Vault {
    dir: PathBuf,
    hub: fabric_secure::Keypair,
    rest: fabric_secure::seal::RestKey,
}

impl Vault {
    pub fn new(dir: PathBuf, hub: &fabric_secure::Keypair) -> Vault {
        let hub = fabric_secure::Keypair::from_secret(hub.secret_bytes());
        let rest = fabric_secure::seal::RestKey::of(&hub);
        Vault { dir, hub, rest }
    }

    fn name(app: &str) -> String {
        app.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    }

    fn file(&self, app: &str) -> PathBuf {
        self.dir.join(Self::name(app))
    }

    pub fn all(&self, app: &str) -> Vec<(String, String)> {
        let Ok(data) = std::fs::read(self.file(app)) else {
            return vec![];
        };
        let Ok(text) = self.rest.unlock(&Self::name(app), &data) else {
            eprintln!("vault: {app}'s sign-in does not open; sign in again");
            return vec![];
        };
        String::from_utf8(text)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    pub fn get(&self, app: &str, key: &str) -> Option<String> {
        self.all(app)
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// Every secret value the app keeps (not what its sign-in chose to keep in the open),
    /// so nothing leaving for a model can carry one.
    pub fn secrets(&self, app: &str, open: &[String]) -> Vec<String> {
        self.all(app)
            .into_iter()
            .filter(|(k, v)| !open.contains(k) && v.len() >= 4)
            .map(|(_, v)| v)
            .collect()
    }

    pub fn set(&self, app: &str, key: &str, value: &str) -> std::io::Result<()> {
        if key.contains(['=', '\n']) || value.contains('\n') {
            return Err(std::io::Error::other("unsafe vault entry"));
        }
        let mut all = self.all(app);
        all.retain(|(k, _)| k != key);
        all.push((key.into(), value.into()));
        let text: String = all.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let locked = self.rest.lock(&Self::name(app), text.as_bytes())?;
        private_write(&self.dir, &self.file(app), &locked)
    }

    /// Open the person's sealed sign-in answer for `app`.
    pub fn open(&self, app: &str, sealed: &[u8]) -> Option<String> {
        let b = fabric_secure::seal::open(&self.hub, app, sealed).ok()?;
        String::from_utf8(b).ok()
    }

    /// Sign the app out: everything it kept is gone.
    pub fn forget(&self, app: &str) {
        let _ = std::fs::remove_file(self.file(app));
    }
}

#[cfg(unix)]
fn private_write(dir: &PathBuf, file: &PathBuf, data: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let tmp = file.with_extension("new");
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?
        .write_all(data)?;
    std::fs::rename(tmp, file)
}

#[cfg(not(unix))]
fn private_write(dir: &PathBuf, file: &PathBuf, data: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(file, data)
}

/// The hosted model (ADR 0006), for turning words into calls.
pub trait Model: Sync {
    fn ask(&self, prompt: &str) -> Result<String, String>;
}

impl Model for crate::ai::Ollama {
    fn ask(&self, prompt: &str) -> Result<String, String> {
        crate::ai::Ollama::ask(self, prompt)
    }
}

/// Whether typed words look like a key or code rather than something said: one long run
/// of letters and digits, or five to eight digits (a one-time code). Such words are never
/// echoed or passed on.
pub fn looks_secret(words: &str) -> bool {
    let w = words.trim();
    let one = !w.contains(char::is_whitespace);
    let digits = w.chars().filter(char::is_ascii_digit).count();
    let letters = w.chars().filter(|c| c.is_alphabetic()).count();
    one && ((w.len() >= 16 && digits > 0 && letters > 0)
        || (w.len() >= 24)
        || ((5..=8).contains(&w.len()) && digits == w.len()))
}

/// A route as points from 0 to 1000 in a square, north up, kept to its shape (at most
/// 128 points, always with both ends), for the device's map piece.
pub fn fit_route(pts: &[(f64, f64)]) -> Vec<u16> {
    let ok: Vec<(f64, f64)> = pts
        .iter()
        .copied()
        .filter(|(lon, lat)| lon.is_finite() && lat.is_finite() && lat.abs() <= 90.0)
        .collect();
    if ok.len() < 2 {
        return vec![];
    }
    let lat0 = ok.iter().map(|p| p.1).sum::<f64>() / ok.len() as f64;
    let k = lat0.to_radians().cos().max(0.01);
    let xy: Vec<(f64, f64)> = ok.iter().map(|(lon, lat)| (lon * k, -lat)).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in &xy {
        (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
    }
    let span = (x1 - x0).max(y1 - y0).max(1e-9);
    let (cx, cy) = (
        (1000.0 - (x1 - x0) / span * 1000.0) / 2.0,
        (1000.0 - (y1 - y0) / span * 1000.0) / 2.0,
    );
    let step = xy.len().div_ceil(128).max(1);
    let mut out = vec![];
    for (i, (x, y)) in xy.iter().enumerate() {
        if i % step == 0 || i == xy.len() - 1 {
            out.push((cx + (x - x0) / span * 1000.0).round().clamp(0.0, 1000.0) as u16);
            out.push((cy + (y - y0) / span * 1000.0).round().clamp(0.0, 1000.0) as u16);
        }
    }
    out
}

/// Member names that carry credentials in app answers.
pub fn secret_name(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "token", "secret", "password", "passwd", "otp", "auth", "cookie", "session", "api_key",
        "apikey",
    ]
    .iter()
    .any(|w| n.contains(w))
}

/// What a source may use while it works.
pub struct Cx<'a> {
    pub net: &'a dyn Net,
    pub vault: &'a Vault,
    /// None until the person gives Fabric a hosted model.
    pub model: Option<&'a dyn Model>,
    /// Where the person is (latitude, longitude), from the phone, if it said.
    pub here: Option<(f64, f64)>,
    pub now: u64,
}

/// The facts of one activity, as its app states them. `id` is the app's own; the Moment
/// keeps each app's activities apart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub id: String,
    pub title: String,
    pub lines: Vec<String>,
    pub actions: Vec<String>,
    /// Each action's effect, from the call behind it; an action without one counts as
    /// every effect at once, so it always asks first.
    pub effects: Vec<crate::apps::describe::Effect>,
    /// The shape of the thing (see `Task::form`).
    pub form: &'static str,
    pub importance: u32,
    pub light: u32,
    pub due_in: Option<u64>,
    pub keywords: Vec<String>,
    /// A real route as (longitude, latitude) points, for the map piece.
    pub route: Vec<(f64, f64)>,
    /// The person is waiting on this one (a draft they asked for, a question): it comes in
    /// at once instead of waiting for a break.
    pub asked_for: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Show(Facts),
    Gone(String),
}

/// What a source needs from the person to sign in once.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub question: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// Signed out: ask the person this, then send the answer to the app.
    SignIn(Ask),
    /// The app asked us to slow down: try again after this many seconds.
    Wait(u64),
    Broken(String),
}

/// Something the person asked a live app to do: an action they pressed (already past the
/// ask-first rules), words they typed to one of its activities, or their sign-in answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub app: &'static str,
    /// The app's own activity id.
    pub task: String,
    pub kind: JobKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobKind {
    Action(String),
    Words(String),
    /// The person's answer, still sealed: only the vault opens it, right before the app
    /// checks it.
    SignIn(Vec<u8>),
}

pub trait Source: Send {
    fn description(&self) -> Description;
    /// The app's light, so its activities stay visibly its own.
    fn light(&self) -> u32 {
        0x8fa8ff
    }
    /// Whether it reaches the internet (false: only the phone's own tools).
    fn web(&self) -> bool {
        true
    }
    /// What is true now.
    fn look(&mut self, cx: &Cx) -> Result<Vec<Change>, Fail>;
    /// Carry out an action or take the person's words. Never called with a sign-in.
    fn act(&mut self, cx: &Cx, task: &str, job: &JobKind) -> Result<Vec<Change>, Fail>;
    /// The person's answer to the sign-in question; Ok once the app accepts it.
    fn sign_in(&mut self, cx: &Cx, answer: &str) -> Result<(), Fail>;
}

/// How soon a look that broke is tried again.
pub const RETRY_SECS: u64 = 30;

/// The activity id of an app's sign-in question.
pub const SIGN_IN: &str = "sign-in";

/// Turn a failure into what the person sees: a sign-in question, or nothing new (a slow
/// down or a broken answer keeps the last good facts on screen).
fn shown(app: &str, light: u32, fail: &Fail) -> Vec<Change> {
    match fail {
        Fail::SignIn(a) => vec![Change::Show(Facts {
            id: SIGN_IN.into(),
            title: a.question.clone(),
            lines: a.lines.clone(),
            actions: vec![],
            effects: vec![],
            route: vec![],
            form: "ask",
            importance: 4,
            light,
            due_in: None,
            keywords: vec![app.to_lowercase()],
            asked_for: false,
        })],
        _ => vec![],
    }
}

/// One source with its pace.
struct Slot {
    source: Box<dyn Source>,
    app: &'static str,
    light: u32,
    every: u64,
    next: u64,
}

/// Everything the runner does against the hub, so tests can drive it without threads.
pub trait Sink {
    fn changes(&self, app: &'static str, changes: Vec<Change>);
}

pub struct Runner {
    slots: Vec<Slot>,
}

impl Runner {
    pub fn new(sources: Vec<Box<dyn Source>>) -> Runner {
        let slots = sources
            .into_iter()
            .map(|s| {
                let d = s.description();
                Slot {
                    app: intern(d.app),
                    light: s.light(),
                    every: d.refresh.max(30),
                    next: 0,
                    source: s,
                }
            })
            .collect();
        Runner { slots }
    }

    pub fn descriptions(&self) -> Vec<Description> {
        self.slots.iter().map(|s| s.source.description()).collect()
    }

    /// Look at every source that is due.
    pub fn look(&mut self, cx: &Cx, sink: &dyn Sink) {
        for s in self.slots.iter_mut().filter(|s| cx.now >= s.next) {
            s.next = cx.now + s.every;
            let changes = match s.source.look(cx) {
                Ok(c) => c,
                Err(Fail::Wait(secs)) => {
                    s.next = cx.now + secs.max(s.every);
                    continue;
                }
                Err(Fail::Broken(e)) => {
                    // A broken answer (the phone not linked yet, the network down) is
                    // tried again soon, not after the app's whole refresh time.
                    s.next = cx.now + s.every.min(RETRY_SECS);
                    eprintln!("{}: {e}", s.app);
                    continue;
                }
                Err(f) => shown(s.app, s.light, &f),
            };
            sink.changes(s.app, changes);
        }
    }

    /// Carry out one job for the person.
    pub fn work(&mut self, cx: &Cx, job: &Job, sink: &dyn Sink) {
        let Some(s) = self.slots.iter_mut().find(|s| s.app == job.app) else {
            return;
        };
        let result = match &job.kind {
            JobKind::SignIn(sealed) => {
                let answer = cx.vault.open(s.app, sealed).unwrap_or_default();
                s.signed_in(cx, &answer)
            }
            kind => s.source.act(cx, &job.task, kind),
        };
        s.report(result, sink);
    }

    /// Sign in to `app` (its name, any case) with an answer the hub's owner gave the hub
    /// itself when it started, never through a device: checked and kept exactly like an
    /// answer typed on a device.
    pub fn sign_in_given(&mut self, cx: &Cx, app: &str, answer: &str, sink: &dyn Sink) {
        let Some(s) = self
            .slots
            .iter_mut()
            .find(|s| s.app.eq_ignore_ascii_case(app))
        else {
            eprintln!("no live app {app} to sign in to");
            return;
        };
        let result = s.signed_in(cx, answer);
        s.report(result, sink);
    }
}

impl Slot {
    fn signed_in(&mut self, cx: &Cx, answer: &str) -> Result<Vec<Change>, Fail> {
        self.source.sign_in(cx, answer).and_then(|()| {
            let mut c = vec![Change::Gone(SIGN_IN.into())];
            c.extend(self.source.look(cx)?);
            Ok(c)
        })
    }

    fn report(&self, result: Result<Vec<Change>, Fail>, sink: &dyn Sink) {
        match result {
            Ok(c) => sink.changes(self.app, c),
            Err(Fail::Broken(e)) => {
                eprintln!("{}: {e}", self.app);
                sink.changes(self.app, vec![]);
            }
            Err(f) => sink.changes(self.app, shown(self.app, self.light, &f)),
        }
    }
}

/// The apps described as data (`demo/hub/apps`), built into the hub.
pub const FILES: [(&str, &str); 7] = [
    ("splitwise", include_str!("../../apps/splitwise.json")),
    ("calendar", include_str!("../../apps/calendar.json")),
    ("alarms", include_str!("../../apps/alarms.json")),
    ("maps", include_str!("../../apps/maps.json")),
    ("youtube", include_str!("../../apps/youtube.json")),
    ("twitch", include_str!("../../apps/twitch.json")),
    ("telegram", include_str!("../../apps/telegram.json")),
];

/// The internet, when the hub runs without it (`FABRIC_OFFLINE`): every request fails.
pub struct Offline;

impl Net for Offline {
    fn send(&self, _: &Request) -> Result<Reply, String> {
        Err("offline".into())
    }
}

/// The live apps this hub runs. A file that does not pass the rules is left out, loudly.
pub fn sources() -> Vec<Box<dyn Source>> {
    let mut out: Vec<Box<dyn Source>> = vec![];
    for (name, text) in FILES {
        match described::Described::parse(text) {
            Ok(d) => out.push(Box::new(d)),
            Err(e) => eprintln!("app file {name} refused: {e}"),
        }
    }
    out
}

#[cfg(test)]
mod tests;
