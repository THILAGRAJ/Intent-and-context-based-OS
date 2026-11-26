//! Apps described as data: one engine for every app with a web API.
//!
//! An app's file (`demo/hub/apps/*.json`) lists its web API as MCP-style tools (a name,
//! what it does, its address and its typed parameters), how the person signs in once, and
//! how what its tools answer becomes what the person sees. No app has code of its own.
//!
//! Who decides what:
//! - The file decides which calls exist. Nothing else can ever be sent.
//! - Fixed rules here check every call against its tool: only listed parameters, each of
//!   its type, every required one present. A tool's `effect` decides in `actions` whether
//!   the person is asked first, and the parameters it marks `show` are what the question
//!   shows, exactly as they will be sent.
//! - The hosted model (ADR 0006) turns the person's words into one call, which only becomes
//!   a draft with a button: words alone never send, record or pay anything.

use super::{Ask, Change, Cx, Facts, Fail, JobKind, Request, Source, encode};
use crate::apps::describe::{Action, DataClass, Description, Effect, Field};
use crate::apps::json::Json;
use crate::replay::intern;
use std::collections::HashMap;

/// The activity a request in words becomes.
pub const DRAFT: &str = "draft";
pub const CANCEL: &str = "Cancel";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Integer,
    Decimal,
    Bool,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub kind: Kind,
    pub optional: bool,
    /// Shown, under this label, when the call is drafted or asks first.
    pub show: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub about: String,
    /// The button's verb, for tools the person can press; reads have none.
    pub button: Option<&'static str>,
    pub method: &'static str,
    pub path: String,
    pub effect: Effect,
    pub fixed: Vec<(String, String)>,
    pub params: Vec<Param>,
    /// A full address on another host of the same app (a map's search and its routes).
    pub url: Option<String>,
    /// Sends nothing: pressing it only keeps its arguments (a place to go) for the app's
    /// reads, or forgets them.
    pub local: Option<Local>,
    /// A read the person may ask for in words; it runs at once and shows its answer.
    pub ask: bool,
    /// Values sent when the call does not give them, filled from where the person is or
    /// what is kept (`{here.box}`: about 5 km around them); left out if they cannot be.
    pub defaults: Vec<(String, String)>,
}

impl Tool {
    /// Whether the person's words may turn into this tool: a button that sends, or a read
    /// they may ask for.
    fn wordable(&self) -> bool {
        (self.button.is_some() && self.local.is_none()) || self.ask
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Local {
    Keep,
    Forget,
}

/// `<path> <op> 0` over one item of an answer.
#[derive(Clone, Debug)]
pub struct Cond {
    path: String,
    op: String,
    /// "0" compares numbers; any other word compares the text (`maneuver.type == arrive`).
    to: String,
}

#[derive(Clone, Debug)]
pub struct Button {
    when: Option<Cond>,
    label: String,
    tool: String,
    args: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Show {
    id: String,
    read: String,
    title: String,
    form: &'static str,
    keywords: Vec<String>,
    each: Option<String>,
    filter: Option<Cond>,
    lines: Vec<(Option<Cond>, String)>,
    buttons: Vec<Button>,
    /// The read's arguments, filled from what is kept and where the person is; if one
    /// cannot be filled, the activity is not shown.
    args: Vec<(String, String)>,
    /// Shown only after the person asked for it in words (search results).
    on_ask: bool,
    /// Buttons for the activity as a whole, not for each item.
    root_buttons: Vec<Button>,
    /// Where in the answer the route is, as [longitude, latitude] points.
    route: Option<String>,
    /// At most this many lines.
    max: usize,
    /// Where in the answer the seconds to its deadline are (the next meeting, the alarm).
    due: Option<String>,
    /// Titles tried in order when the title cannot be filled (nothing to show).
    empty: Vec<String>,
    /// Each item is an id to read in full with this read (`{item}` in its arguments): a
    /// list of chats gives only their ids.
    expand: Option<(String, Vec<(String, String)>)>,
    /// The only parts of each item the model may see (ADR 0006: Finance not by default,
    /// Personal minimised). Empty: the model sees nothing of this read.
    model_sees: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SignIn {
    question: String,
    help: String,
    /// What the person types, in order, split at spaces (`["key"]` by default).
    parts: Vec<String>,
    /// Headers sent with each call, filled from what the vault keeps (`{key}`, `{token}`).
    headers: Vec<(String, String)>,
    /// A service that turns what was typed into a working token (OAuth client credentials).
    exchange: Option<Exchange>,
    check: String,
    keep: Vec<(String, String)>,
    /// A sign-in that is a conversation (TDLib): the call that says where it stands, the
    /// answer that means signed in, and what each other answer needs.
    state: String,
    ready: String,
    steps: Vec<Step>,
}

/// One point of a conversational sign-in: in `state`, send `send` (filled from what was
/// typed at the start, and `{answer}`: what the person types to `question`, never kept).
/// A step without a question is the hub's own to take.
#[derive(Clone, Debug)]
pub struct Step {
    state: String,
    question: Option<String>,
    help: String,
    function: String,
    send: Vec<(String, String)>,
}

/// Turn typed credentials into a token: a form POSTed to `url` (https), filled from the
/// typed parts; `keep` names what to keep from its answer (kept as secrets).
#[derive(Clone, Debug)]
pub struct Exchange {
    url: String,
    form: Vec<(String, String)>,
    keep: Vec<(String, String)>,
}

/// A call that passed the rules, ready to send.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tool: String,
    pub args: Vec<(String, String)>,
}

pub struct Described {
    pub app: &'static str,
    source: &'static str,
    base: String,
    light: u32,
    refresh: u64,
    importance: u32,
    fields: Vec<Field>,
    sign_in: Option<SignIn>,
    pub tools: Vec<Tool>,
    show: Vec<Show>,
    /// The calls behind the buttons on screen, by activity and label.
    calls: HashMap<(String, String), Call>,
    /// The latest answer of each read, for the model's context.
    seen: Vec<(String, String)>,
    /// Headers every request carries (who is asking, for services that want to know).
    headers: Vec<(String, String)>,
    /// What a `keep` button kept (a place to go), for the app's reads: `{kept.name}`.
    kept: Vec<(String, String)>,
    /// The arguments of each read the person asked for in words.
    asked: HashMap<String, Vec<(String, String)>>,
    /// The app's official MCP server, if it has one (on the app's own host); its tools
    /// join the file's once it is reached (see `mcp`).
    mcp: Option<String>,
    /// The server's tools that may run when asked; every other one asks first.
    mcp_reads: Vec<String>,
    /// The file's own words for the server's tools, over the server's.
    mcp_about: Vec<(String, String)>,
    mcp_ready: std::sync::atomic::AtomicBool,
    mcp_session: std::sync::Mutex<Option<String>>,
    rpc: std::sync::atomic::AtomicU64,
}

fn s(j: &Json, k: &str) -> Option<String> {
    j.get(k).and_then(Json::str).map(String::from)
}

fn arr<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    match j.get(k) {
        Some(Json::Arr(a)) => a,
        _ => &[],
    }
}

fn pairs(j: Option<&Json>) -> Vec<(String, String)> {
    match j {
        Some(Json::Obj(m)) => m
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), text(v)?)))
            .collect(),
        _ => vec![],
    }
}

fn cond(j: Option<&Json>) -> Option<Cond> {
    let t = j?.str()?;
    let mut w = t.split_whitespace();
    let (path, op, to) = (w.next()?, w.next()?, w.next()?);
    let ok = match to {
        "0" => ["<", ">", "!=", "=="].contains(&op),
        _ => ["!=", "=="].contains(&op),
    };
    ok.then(|| Cond {
        path: path.into(),
        op: op.into(),
        to: to.into(),
    })
}

fn buttons(j: Option<&Json>) -> Vec<Button> {
    let all = match j {
        Some(Json::Arr(a)) => a.as_slice(),
        _ => &[],
    };
    all.iter()
        .filter_map(|b| {
            Some(Button {
                when: cond(b.get("when")),
                label: s(b, "label")?,
                tool: s(b, "tool")?,
                args: pairs(b.get("args")),
            })
        })
        .collect()
}

fn effect(e: &str) -> Option<Effect> {
    Some(match e {
        "none" => Effect::None,
        "send" => Effect::Send,
        "share" => Effect::Share,
        "delete" => Effect::Delete,
        "money" => Effect::Money,
        _ => return None,
    })
}

fn capability(e: Effect) -> &'static str {
    match e {
        Effect::None => "show",
        Effect::Send => "message",
        Effect::Share => "share",
        Effect::Delete => "delete",
        _ => "record-money",
    }
}

impl Described {
    /// Read an app's file. Anything malformed is refused with the reason, never guessed.
    pub fn parse(file: &str) -> Result<Described, String> {
        let j = Json::parse(file).ok_or("not JSON")?;
        let app = intern(&s(&j, "app").ok_or("no app")?);
        let base = s(&j, "base").ok_or("no base")?;
        let mcp = s(&j, "mcp");
        if let Some(m) = &mcp
            && (!m.starts_with("https://") || super::host(m) != super::host(&base))
        {
            return Err("an MCP server must be https, on the app's own host".into());
        }
        let td = base.starts_with("td://");
        if !base.starts_with("https://") && !base.starts_with("phone://") && !td {
            return Err("base must be https, the phone's own tools, or TDLib".into());
        }
        let mut tools = vec![];
        for t in arr(&j, "tools") {
            let name = s(t, "name").ok_or("tool without name")?;
            let method = match s(t, "method").as_deref() {
                Some("GET") => "GET",
                Some("POST") => "POST",
                // A TDLib function (`path` names it), only in a TDLib app.
                Some("TD") if td => "TD",
                _ => return Err(format!("{name}: method must be GET or POST")),
            };
            let mut params = vec![];
            for p in arr(t, "params") {
                let kind = match s(p, "type").as_deref() {
                    Some("text") => Kind::Text,
                    Some("integer") => Kind::Integer,
                    Some("decimal") => Kind::Decimal,
                    Some("boolean") => Kind::Bool,
                    _ => return Err(format!("{name}: unknown parameter type")),
                };
                params.push(Param {
                    name: s(p, "name").ok_or("parameter without name")?,
                    kind,
                    optional: p.get("optional") == Some(&Json::Bool(true)),
                    show: s(p, "show"),
                });
            }
            tools.push(Tool {
                about: s(t, "about").unwrap_or_default(),
                button: s(t, "button").map(|b| intern(&b)),
                method,
                path: s(t, "path")
                    .filter(|p| p.starts_with('/'))
                    .or_else(|| {
                        (t.get("url").is_some() || t.get("local").is_some()).then(String::new)
                    })
                    .ok_or("bad path")?,
                effect: s(t, "effect")
                    .and_then(|e| effect(&e))
                    .ok_or(format!("{name}: unknown effect"))?,
                fixed: pairs(t.get("fixed")),
                url: s(t, "url").filter(|u| u.starts_with("https://") || u.starts_with("phone://")),
                local: match s(t, "local").as_deref() {
                    Some("keep") => Some(Local::Keep),
                    Some("forget") => Some(Local::Forget),
                    _ => None,
                },
                ask: t.get("ask") == Some(&Json::Bool(true))
                    && (method == "GET"
                        || (method == "TD" && s(t, "effect").as_deref() == Some("none"))),
                defaults: pairs(t.get("defaults")),
                params,
                name,
            });
        }
        let show = arr(&j, "show")
            .iter()
            .map(|v| Show {
                id: s(v, "id").unwrap_or_else(|| "main".into()),
                read: s(v, "read").unwrap_or_default(),
                title: s(v, "title").unwrap_or_else(|| app.into()),
                form: intern(&s(v, "form").unwrap_or_else(|| "info".into())),
                keywords: arr(v, "keywords").iter().filter_map(text).collect(),
                each: s(v, "each"),
                filter: cond(v.get("where")),
                lines: arr(v, "lines")
                    .iter()
                    .filter_map(|l| Some((cond(l.get("when")), s(l, "text")?)))
                    .collect(),
                buttons: buttons(v.get("buttons")),
                model_sees: arr(v, "model_sees").iter().filter_map(text).collect(),
                due: s(v, "due"),
                empty: match v.get("empty") {
                    Some(Json::Arr(a)) => a.iter().filter_map(text).collect(),
                    Some(e) => text(e).into_iter().collect(),
                    None => vec![],
                },
                args: pairs(v.get("args")),
                on_ask: v.get("on_ask") == Some(&Json::Bool(true)),
                root_buttons: buttons(v.get("root_buttons")),
                route: s(v, "route"),
                expand: v
                    .get("expand")
                    .and_then(|e| Some((s(e, "read")?, pairs(e.get("args"))))),
                max: v.get("max").and_then(Json::num).map_or(4, |n| n as usize),
            })
            .collect();
        let sign_in = match j.get("sign_in") {
            None => None,
            Some(v) => {
                let mut parts: Vec<String> = arr(v, "parts").iter().filter_map(text).collect();
                if parts.is_empty() {
                    parts.push("key".into());
                }
                let mut headers = pairs(v.get("headers"));
                if headers.is_empty() {
                    headers.push((
                        s(v, "header").unwrap_or_else(|| "Authorization".into()),
                        s(v, "value").unwrap_or_else(|| "Bearer {key}".into()),
                    ));
                }
                let exchange = match v.get("exchange") {
                    None => None,
                    Some(e) => Some(Exchange {
                        url: s(e, "url")
                            .filter(|u| u.starts_with("https://"))
                            .ok_or("the sign-in exchange must be https")?,
                        form: pairs(e.get("form")),
                        keep: pairs(e.get("keep")),
                    }),
                };
                Some(SignIn {
                    question: s(v, "question").unwrap_or_else(|| format!("Sign in to {app}")),
                    help: s(v, "help").unwrap_or_default(),
                    parts,
                    headers,
                    exchange,
                    check: s(v, "check").unwrap_or_default(),
                    keep: pairs(v.get("keep")),
                    state: s(v, "state").unwrap_or_default(),
                    ready: s(v, "ready").unwrap_or_default(),
                    steps: arr(v, "steps")
                        .iter()
                        .map(|st| {
                            let mut send = pairs(st.get("send"));
                            let at = send.iter().position(|(k, _)| k == "@type");
                            let function =
                                at.map(|i| send.remove(i).1).ok_or("a step sends nothing")?;
                            Ok(Step {
                                state: s(st, "state").ok_or("a step without a state")?,
                                question: s(st, "question"),
                                help: s(st, "help").unwrap_or_default(),
                                function,
                                send,
                            })
                        })
                        .collect::<Result<_, String>>()?,
                })
            }
        };
        let fields = arr(&j, "fields")
            .iter()
            .filter_map(|f| {
                let class = match s(f, "class")?.as_str() {
                    "public" => DataClass::Public,
                    "personal" => DataClass::Personal,
                    "work" => DataClass::Work,
                    "finance" => DataClass::Finance,
                    _ => DataClass::Health,
                };
                Some(Field {
                    name: intern(&s(f, "name")?),
                    class,
                })
            })
            .collect();
        let num = |k, d: u64| j.get(k).and_then(Json::num).map_or(d, |n| n as u64);
        Ok(Described {
            app,
            source: intern(&s(&j, "source").unwrap_or_else(|| app.into())),
            base,
            light: s(&j, "light")
                .and_then(|l| u32::from_str_radix(&l, 16).ok())
                .unwrap_or(0x8fa8ff),
            refresh: num("refresh", 300),
            importance: num("importance", 2).min(9) as u32,
            fields,
            sign_in,
            tools,
            show,
            calls: HashMap::new(),
            seen: vec![],
            headers: pairs(j.get("headers")),
            kept: vec![],
            asked: HashMap::new(),
            mcp,
            mcp_reads: arr(&j, "mcp_reads")
                .iter()
                .filter_map(|r| r.str().map(String::from))
                .collect(),
            mcp_about: pairs(j.get("mcp_about")),
            mcp_ready: Default::default(),
            mcp_session: Default::default(),
            rpc: Default::default(),
        })
    }

    /// Reach the app's MCP server once (again after its session ends): say hello, then
    /// take its tools, under the rules (`mcp::tools`), beside the file's own.
    fn mcp_start(&mut self, cx: &Cx) -> Result<(), Fail> {
        use std::sync::atomic::Ordering;
        if self.mcp.is_none() || self.mcp_ready.load(Ordering::SeqCst) {
            return Ok(());
        }
        *self.mcp_session.lock().unwrap() = None;
        let id = self.rpc.fetch_add(1, Ordering::SeqCst);
        self.mcp_post(cx, super::mcp::initialize(id))?;
        self.mcp_post(cx, super::mcp::notification("notifications/initialized"))?;
        let mut found = vec![];
        let mut cursor: Option<String> = None;
        for _ in 0..super::mcp::MAX_PAGES {
            let params = match &cursor {
                Some(c) => format!("{{\"cursor\":{}}}", super::mcp::string(c)),
                None => "{}".into(),
            };
            let id = self.rpc.fetch_add(1, Ordering::SeqCst);
            let list = self.mcp_post(cx, super::mcp::request(id, "tools/list", &params))?;
            found.extend(super::mcp::tools(&list, &self.mcp_reads, &self.mcp_about));
            cursor = list.get("nextCursor").and_then(text);
            if cursor.is_none() {
                break;
            }
        }
        // The file's own tools win: the server cannot redefine what the file says.
        self.tools.retain(|t| t.method != "MCP");
        for t in found {
            if !self.tools.iter().any(|o| o.name == t.name) {
                self.tools.push(t);
            }
        }
        self.mcp_ready.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// One JSON-RPC message to the app's MCP server, and its result (Null for a
    /// notification). Sign-in headers go with it, as to the app's own host.
    fn mcp_post(&self, cx: &Cx, body: String) -> Result<Json, Fail> {
        let url = self
            .mcp
            .clone()
            .ok_or(Fail::Broken("no MCP server".into()))?;
        let creds = self.creds(cx)?;
        let mut r = Request {
            method: "POST",
            url,
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
                (
                    "Accept".into(),
                    "application/json, text/event-stream".into(),
                ),
                ("MCP-Protocol-Version".into(), super::mcp::VERSION.into()),
            ],
            body: Some(body),
        };
        for (k, v) in &self.headers {
            r = r.header(k, v);
        }
        if let Some(sid) = self.mcp_session.lock().unwrap().clone() {
            r = r.header("Mcp-Session-Id", &sid);
        }
        if let Some(si) = &self.sign_in {
            for (h, tpl) in &si.headers {
                r = r.header(h, &fill_from(tpl, &creds));
            }
        }
        let reply = cx.net.send(&r).map_err(Fail::Broken)?;
        if let Some(sid) = &reply.session {
            *self.mcp_session.lock().unwrap() = Some(sid.clone());
        }
        match reply.status {
            202 => Ok(Json::Null),
            200..=299 => super::mcp::answer(&reply.body).map_err(Fail::Broken),
            401 | 403 => {
                cx.vault.forget(self.app);
                Err(self.signed_out("The app no longer accepts the sign-in"))
            }
            // The server ended the session: say hello again next time.
            404 => {
                self.mcp_ready
                    .store(false, std::sync::atomic::Ordering::SeqCst);
                Err(Fail::Broken(format!("{} ended the session", self.app)))
            }
            429 => Err(Fail::Wait(600)),
            s => Err(Fail::Broken(format!("{} answered {s}", self.app))),
        }
    }

    /// What the sign-in keeps that is not a credential (the person's own user id).
    fn open(&self) -> Vec<String> {
        self.sign_in
            .as_ref()
            .map(|s| s.keep.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default()
    }

    /// A call's effect is its tool's, and an unknown tool counts as every effect.
    fn effect(&self, c: &Call) -> Effect {
        self.tool(&c.tool).map_or(Effect::Unknown, |t| t.effect)
    }

    fn tool(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().find(|t| t.name == name)
    }

    fn signed_out(&self, why: &str) -> Fail {
        let help = self
            .sign_in
            .as_ref()
            .map(|s| s.help.clone())
            .unwrap_or_default();
        Fail::SignIn(Ask {
            question: self
                .sign_in
                .as_ref()
                .map_or(format!("Sign in to {}", self.app), |s| s.question.clone()),
            lines: vec![why.into(), help],
        })
    }

    /// The rules for one call: its tool exists, only its parameters, each of its type,
    /// every required one present. Values the person sees are kept exactly as sent.
    pub fn check(&self, tool: &str, args: &[(String, String)]) -> Result<Call, String> {
        let t = self.tool(tool).ok_or(format!("no tool {tool}"))?;
        for (k, v) in args {
            let p = t
                .params
                .iter()
                .find(|p| &p.name == k)
                .ok_or(format!("{tool}: no {k}"))?;
            let ok = match p.kind {
                Kind::Text => !v.trim().is_empty() && v.len() <= 200,
                // Whole numbers, below zero too (a Telegram group's id).
                Kind::Integer => v.parse::<i64>().is_ok(),
                Kind::Decimal => v.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.0),
                Kind::Bool => v == "true" || v == "false",
            };
            if !ok {
                return Err(format!("{tool}: {k} is not a valid {:?}", p.kind));
            }
        }
        if let Some(p) = t
            .params
            .iter()
            .find(|p| !p.optional && !args.iter().any(|(k, _)| k == &p.name))
        {
            return Err(format!("{tool}: {} is missing", p.name));
        }
        Ok(Call {
            tool: tool.into(),
            args: args.to_vec(),
        })
    }

    /// The facts a call shows before it runs: the parameters its tool marks `show`.
    pub fn shown(&self, c: &Call) -> Vec<String> {
        let Some(t) = self.tool(&c.tool) else {
            return vec![];
        };
        t.params
            .iter()
            .filter_map(|p| {
                let label = p.show.as_ref()?;
                let v = c.args.iter().find(|(k, _)| k == &p.name)?;
                Some(format!("{label}: {}", v.1))
            })
            .collect()
    }

    fn send(&self, cx: &Cx, c: &Call) -> Result<Json, Fail> {
        if let Some(t) = self.tool(&c.tool).filter(|t| t.method == "MCP") {
            let params = format!(
                "{{\"name\":{},\"arguments\":{}}}",
                super::mcp::string(&t.name),
                super::mcp::arguments(t, &c.args)
            );
            let id = self.rpc.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let r = self.mcp_post(cx, super::mcp::request(id, "tools/call", &params))?;
            return super::mcp::result(&r).map_err(Fail::Broken);
        }
        let mut creds = self.creds(cx)?;
        let req = self.request(cx, c, &creds)?;
        // Only the app's own service can say its sign-in no longer works.
        let own = super::host(&req.url) == super::host(&self.base);
        let mut reply = cx.net.send(&req).map_err(Fail::Broken)?;
        // An exchanged token runs out: get a new one with what was typed, once.
        if own
            && matches!(reply.status, 401 | 403)
            && let Some(ex) = self.sign_in.as_ref().and_then(|s| s.exchange.as_ref())
        {
            let fresh = self.exchange(cx, ex, &creds)?;
            for (k, v) in &fresh {
                cx.vault
                    .set(self.app, k, v)
                    .map_err(|e| Fail::Broken(format!("could not keep the sign-in: {e}")))?;
            }
            creds.retain(|(k, _)| !fresh.iter().any(|(f, _)| f == k));
            creds.extend(fresh);
            reply = cx
                .net
                .send(&self.request(cx, c, &creds)?)
                .map_err(Fail::Broken)?;
        }
        match reply.status {
            200..=299 => Json::parse(&reply.body).ok_or(Fail::Broken("unreadable answer".into())),
            // A conversational sign-in starts over where it stands (the account signed out
            // elsewhere); what was typed at the start still holds.
            401 | 403 if own && self.sign_in.as_ref().is_some_and(|s| !s.steps.is_empty()) => {
                Err(self
                    .creds(cx)
                    .err()
                    .unwrap_or(self.signed_out("Signed out")))
            }
            401 | 403 if own => {
                cx.vault.forget(self.app);
                Err(self.signed_out("The app no longer accepts the sign-in"))
            }
            429 => Err(Fail::Wait(600)),
            s => Err(Fail::Broken(format!("{} answered {s}", self.app))),
        }
    }

    /// What the vault keeps for this app, if it is signed in (every header can be filled).
    fn creds(&self, cx: &Cx) -> Result<Vec<(String, String)>, Fail> {
        let Some(si) = &self.sign_in else {
            return Ok(vec![]);
        };
        let all = cx.vault.all(self.app);
        if !si.steps.is_empty() {
            return self.converse(cx, si, all);
        }
        let filled = si
            .headers
            .iter()
            .all(|(_, tpl)| slots(tpl).iter().all(|n| all.iter().any(|(k, _)| k == n)));
        match filled && !all.is_empty() {
            true => Ok(all),
            false => Err(self.signed_out("Not signed in yet")),
        }
    }

    /// The person's answer to the question the sign-in stands at (a phone number, a code,
    /// a password): sent once, never kept.
    fn answer_step(
        &self,
        cx: &Cx,
        si: &SignIn,
        all: Vec<(String, String)>,
        answer: &str,
    ) -> Result<(), Fail> {
        let state = self.td(cx, &si.state, &[])?;
        let now = state.get("@type").and_then(Json::str).unwrap_or("");
        let Some(step) = si
            .steps
            .iter()
            .find(|s| s.state == now && s.question.is_some())
        else {
            return self.converse(cx, si, all).map(|_| ());
        };
        let answer = answer.trim();
        let again = |why: String| {
            Fail::SignIn(Ask {
                question: step.question.clone().unwrap_or_default(),
                lines: vec![why, step.help.clone()],
            })
        };
        if answer.is_empty() || answer.len() > 256 || answer.chars().any(char::is_control) {
            return Err(again("That doesn't look right".into()));
        }
        let r = self.td_reply(cx, &step.function, &self.step_values(step, &all, answer))?;
        if r.status == 429 {
            return Err(Fail::Wait(600));
        }
        if r.status != 200 {
            let said: String = super::mcp::clean(&r.body).chars().take(80).collect();
            return Err(again(format!("{} didn't accept that: {said}", self.app)));
        }
        self.converse(cx, si, all).map(|_| ())
    }

    /// Move a conversational sign-in on as far as the hub can alone: signed in, or the next
    /// question for the person.
    fn converse(
        &self,
        cx: &Cx,
        si: &SignIn,
        all: Vec<(String, String)>,
    ) -> Result<Vec<(String, String)>, Fail> {
        if !si.parts.iter().all(|p| all.iter().any(|(k, _)| k == p)) {
            return Err(self.signed_out("Not signed in yet"));
        }
        for _ in 0..4 {
            let state = self.td(cx, &si.state, &[])?;
            let now = state.get("@type").and_then(Json::str).unwrap_or("");
            if now == si.ready {
                return Ok(all);
            }
            let step = si
                .steps
                .iter()
                .find(|s| s.state == now)
                .ok_or(Fail::Broken(format!("{}: sign-in is at {now}", self.app)))?;
            match &step.question {
                Some(q) => {
                    return Err(Fail::SignIn(Ask {
                        question: q.clone(),
                        lines: vec![step.help.clone()],
                    }));
                }
                None => {
                    let values = self.step_values(step, &all, "");
                    let r = self.td_reply(cx, &step.function, &values)?;
                    if r.status != 200 {
                        cx.vault.forget(self.app);
                        return Err(self.signed_out("Telegram didn't accept that app id and hash"));
                    }
                }
            }
        }
        Err(Fail::Broken(format!(
            "{}: sign-in did not settle",
            self.app
        )))
    }

    fn step_values(
        &self,
        step: &Step,
        all: &[(String, String)],
        answer: &str,
    ) -> Vec<(String, String)> {
        let mut with = all.to_vec();
        with.push(("answer".into(), answer.into()));
        step.send
            .iter()
            .map(|(k, tpl)| {
                let v = fill_from(tpl, &with);
                // What the person typed is always text; the file's own values keep their type.
                match tpl.contains("{answer}") {
                    true => (k.clone(), super::mcp::string(&v)),
                    false => (k.clone(), super::td::value(&v)),
                }
            })
            .collect()
    }

    /// One TDLib call, its answer whatever it is.
    fn td_reply(
        &self,
        cx: &Cx,
        function: &str,
        values: &[(String, String)],
    ) -> Result<super::Reply, Fail> {
        let body = super::td::body(function, values).map_err(Fail::Broken)?;
        let r = Request {
            method: "POST",
            url: format!("{}/{function}", self.base),
            headers: vec![],
            body: Some(body),
        };
        cx.net.send(&r).map_err(Fail::Broken)
    }

    /// One TDLib call that must succeed.
    fn td(&self, cx: &Cx, function: &str, values: &[(String, String)]) -> Result<Json, Fail> {
        let r = self.td_reply(cx, function, values)?;
        match r.status {
            200 => Json::parse(&r.body).ok_or(Fail::Broken("unreadable answer".into())),
            429 => Err(Fail::Wait(600)),
            s => Err(Fail::Broken(format!("{} answered {s}", self.app))),
        }
    }

    /// Ask the app's token service for a token; what its answer names in `keep`.
    fn exchange(
        &self,
        cx: &Cx,
        ex: &Exchange,
        creds: &[(String, String)],
    ) -> Result<Vec<(String, String)>, Fail> {
        let form: Vec<(String, String)> = ex
            .form
            .iter()
            .map(|(k, tpl)| (k.clone(), fill_from(tpl, creds)))
            .collect();
        let reply = cx
            .net
            .send(&Request::form(&ex.url, &form))
            .map_err(Fail::Broken)?;
        // The token service refusing what was typed (a revoked secret) signs the app out,
        // so it is not asked again on every refresh.
        if matches!(reply.status, 400 | 401 | 403) {
            cx.vault.forget(self.app);
        }
        let j = (reply.status == 200)
            .then(|| Json::parse(&reply.body))
            .flatten()
            .ok_or_else(|| self.signed_out("The app didn't accept those"))?;
        ex.keep
            .iter()
            .map(|(name, path)| {
                let v = pick(&j, path)
                    .and_then(text)
                    .ok_or(Fail::Broken(format!("no {path}")))?;
                Ok((name.clone(), v))
            })
            .collect()
    }

    /// The request for a checked call. Sign-in headers go only to the app's own host: a
    /// call to the phone or to another service (a player, a router) never carries them.
    fn request(&self, cx: &Cx, c: &Call, creds: &[(String, String)]) -> Result<Request, Fail> {
        let t = self.tool(&c.tool).ok_or(Fail::Broken("no tool".into()))?;
        let mut all = t.fixed.clone();
        all.extend(c.args.iter().cloned());
        for (k, tpl) in &t.defaults {
            if !all.iter().any(|(n, _)| n == k)
                && let Some(v) = self.fill(cx, tpl, &Json::Null)
            {
                all.push((k.clone(), v));
            }
        }
        if t.method == "TD" {
            let fixed = t
                .fixed
                .iter()
                .map(|(k, v)| (k.clone(), super::td::value(v)));
            let given = all.iter().skip(t.fixed.len()).map(|(k, v)| {
                let text = t
                    .params
                    .iter()
                    .find(|p| &p.name == k)
                    .is_none_or(|p| p.kind == Kind::Text);
                match text {
                    true => (k.clone(), super::mcp::string(v)),
                    false => (k.clone(), v.clone()),
                }
            });
            let values: Vec<(String, String)> = fixed.chain(given).collect();
            let function = t.path.trim_start_matches('/');
            return Ok(Request {
                method: "POST",
                url: format!("{}/{function}", self.base),
                headers: vec![],
                body: Some(super::td::body(function, &values).map_err(Fail::Broken)?),
            });
        }
        let mut url = match &t.url {
            Some(u) => u.clone(),
            None => format!("{}{}", self.base, t.path),
        };
        // Arguments named in the address go there, encoded, and not again in the query.
        all.retain(|(k, v)| {
            let slot = format!("{{{k}}}");
            let inside = url.contains(&slot);
            url = url.replace(&slot, &encode(v));
            !inside
        });
        let mut r = if t.method == "GET" {
            let q: Vec<String> = all
                .iter()
                .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
                .collect();
            match q.is_empty() {
                true => Request::get(&url),
                false => Request::get(&format!("{url}?{}", q.join("&"))),
            }
        } else {
            Request::form(&url, &all)
        };
        // The file's plain headers (naming Fabric to the service) go to every web service;
        // never to the phone.
        if url.starts_with("https://") {
            for (k, v) in &self.headers {
                r = r.header(k, v);
            }
        }
        let own = super::host(&url) == super::host(&self.base) && url.starts_with("https://");
        if let (Some(si), true) = (&self.sign_in, own && !creds.is_empty()) {
            for (h, tpl) in &si.headers {
                r = r.header(h, &fill_from(tpl, creds));
            }
        }
        Ok(r)
    }

    /// Fill a template from one item of an answer and what the sign-in kept.
    fn fill(&self, cx: &Cx, template: &str, item: &Json) -> Option<String> {
        let mut out = String::new();
        let mut rest = template;
        while let Some(i) = rest.find('{') {
            out += &rest[..i];
            let j = rest[i..].find('}')? + i;
            let mut parts = rest[i + 1..j].split('|');
            let path = parts.next()?;
            let mut v = match pick(item, path).and_then(text) {
                Some(v) => v,
                None if path.starts_with("kept.") => {
                    let k = &path[5..];
                    self.kept.iter().find(|(n, _)| n == k)?.1.clone()
                }
                None if path == "here.lat" => format!("{:.5}", cx.here?.0),
                None if path == "here.lon" => format!("{:.5}", cx.here?.1),
                None if path == "here.box" => {
                    let (lat, lon) = cx.here?;
                    format!(
                        "{:.3},{:.3},{:.3},{:.3}",
                        lon - 0.05,
                        lat + 0.05,
                        lon + 0.05,
                        lat - 0.05
                    )
                }
                // Never a credential: only what the sign-in chose to keep in the open.
                None if self.open().iter().any(|k| k == path) => cx.vault.get(self.app, path)?,
                None => return None,
            };
            for f in parts {
                v = match f.split_once(':') {
                    Some(("money", cur)) => money(&v, &pick(item, cur).and_then(text)?)?,
                    _ if f == "abs" => v.trim_start_matches('-').to_string(),
                    _ if f == "first" => v.split_whitespace().next()?.to_string(),
                    _ if f == "km" => distance(v.parse().ok()?),
                    _ if f == "min" => {
                        format!("{} min", (v.parse::<f64>().ok()? / 60.0).ceil().max(1.0))
                    }
                    _ if f == "cap" => {
                        let mut c = v.chars();
                        c.next()
                            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
                    }
                    _ => return None,
                };
            }
            out += &v;
            rest = &rest[j + 1..];
        }
        Some(out + rest)
    }

    fn render(&mut self, cx: &Cx, sh: &Show, answer: &Json) -> Facts {
        let items = each(answer, &sh.each);
        let mut lines = vec![];
        let mut actions = vec![];
        let mut effects = vec![];
        self.calls.retain(|(task, _), _| task != &sh.id);
        for it in items.into_iter().filter(|it| holds(&sh.filter, it)) {
            if let Some(l) = sh.lines.iter().find(|(c, _)| holds(c, it))
                && lines.len() < sh.max
            {
                // What others wrote (a message) can't turn the text around on screen.
                lines.extend(self.fill(cx, &l.1, it).map(|l| super::mcp::clean(&l)));
            }
            for b in sh.buttons.iter().filter(|b| holds(&b.when, it)) {
                let label = self.fill(cx, &b.label, it);
                let args: Option<Vec<_>> = b
                    .args
                    .iter()
                    .map(|(k, v)| Some((k.clone(), self.fill(cx, v, it)?)))
                    .collect();
                // One label, one call: a second button with the same words is dropped, so
                // a label can never stand for two calls with different effects.
                if let (Some(label), Some(args)) = (label, args)
                    && !actions.contains(&label)
                {
                    match self.check(&b.tool, &args) {
                        Ok(call) => {
                            effects.push(self.effect(&call));
                            self.calls.insert((sh.id.clone(), label.clone()), call);
                            actions.push(label);
                        }
                        Err(e) => eprintln!("{}: button refused: {e}", self.app),
                    }
                }
            }
        }
        for b in &sh.root_buttons {
            let label = self.fill(cx, &b.label, answer);
            let args: Option<Vec<_>> = b
                .args
                .iter()
                .map(|(k, v)| Some((k.clone(), self.fill(cx, v, answer)?)))
                .collect();
            let (Some(label), Some(args)) = (label, args) else {
                continue;
            };
            if let Ok(call) = self.check(&b.tool, &args)
                && !actions.contains(&label)
            {
                effects.push(self.effect(&call));
                self.calls.insert((sh.id.clone(), label.clone()), call);
                actions.push(label);
            }
        }
        let route = match sh.route.as_ref().and_then(|p| pick(answer, p)) {
            Some(Json::Arr(a)) => a
                .iter()
                .filter_map(|p| Some((p.at(0)?.num()?, p.at(1)?.num()?)))
                .collect(),
            _ => vec![],
        };
        let title = self
            .fill(cx, &sh.title, answer)
            .or_else(|| sh.empty.iter().find_map(|e| self.fill(cx, e, answer)))
            .unwrap_or_else(|| self.app.to_string());
        let due_in = sh
            .due
            .as_ref()
            .and_then(|p| pick(answer, p))
            .and_then(Json::num)
            .filter(|n| *n >= 0.0)
            .map(|n| n as u64);
        Facts {
            id: sh.id.clone(),
            title,
            lines,
            actions,
            effects,
            form: sh.form,
            importance: self.importance,
            light: self.light,
            due_in,
            keywords: sh.keywords.clone(),
            route,
            asked_for: false,
        }
    }

    /// What the model may see of a read: only the parts the file names, for each item,
    /// with credential-like members dropped all the same.
    fn model_view(&self, sh: &Show, answer: &Json) -> Option<String> {
        if sh.model_sees.is_empty() {
            return None;
        }
        let items = each(answer, &sh.each);
        let rows: Vec<String> = items
            .iter()
            .map(|it| {
                let m: Vec<(String, Json)> = sh
                    .model_sees
                    .iter()
                    .filter(|p| !super::secret_name(p))
                    .filter_map(|p| Some((p.clone(), pick(it, p)?.clone())))
                    .filter(|(_, v)| !matches!(v, Json::Obj(_) | Json::Arr(_)))
                    .collect();
                scrubbed(&Json::Obj(m))
            })
            .collect();
        Some(format!("[{}]", rows.join(",")))
    }

    /// The question for the model: the tools the person can use, what they see, and what
    /// they said. The answer must be one call or a reason.
    pub fn prompt(&self, cx: &Cx, words: &str) -> Result<String, String> {
        let mut p = format!(
            "You turn a person's request into one call to the {} app. Answer only JSON: \
             {{\"tool\":\"<name>\",\"args\":{{\"<param>\":\"<value>\"}},\"what\":\"<3 to 6 \
             words>\"}} or {{\"none\":\"<why, in one short sentence>\"}}.\nTools:\n",
            self.app
        );
        for t in self.tools.iter().filter(|t| t.wordable()) {
            let about = self
                .fill(cx, &t.about, &Json::Null)
                .unwrap_or(t.about.clone());
            p += &format!("- {}: {about} Params:", t.name);
            for a in &t.params {
                let opt = if a.optional { " optional" } else { "" };
                p += &format!(" {} ({:?}{opt})", a.name, a.kind);
            }
            p += "\n";
        }
        for (read, body) in &self.seen {
            let cut: String = body.chars().take(4000).collect();
            p += &format!("Latest {read}: {cut}\n");
        }
        p += &format!("The person said: {words}\n");
        // The last line of defence: a prompt that would carry any credential the vault
        // keeps for this app is not sent at all.
        let secrets = cx.vault.secrets(self.app, &self.open());
        if secrets.iter().any(|k| p.contains(k.as_str())) {
            return Err("that would have shown the model a sign-in, so it was not sent".into());
        }
        Ok(p)
    }

    /// The model's answer to a draft: one checked call with its button, or why not.
    pub fn draft(&self, answer: &str) -> Result<(String, Call), String> {
        let j = Json::parse(answer.trim()).ok_or("I couldn't understand that")?;
        if let Some(why) = s(&j, "none") {
            return Err(why.chars().take(120).collect());
        }
        let tool = s(&j, "tool").ok_or("I couldn't understand that")?;
        let t = self
            .tool(&tool)
            .filter(|t| t.wordable())
            .ok_or("not something I can do")?;
        let call = self.check(&tool, &pairs(j.get("args")))?;
        let what: String = s(&j, "what")
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(40)
            .collect();
        if t.button.is_none() {
            // A read the person asked for: no button, it runs at once.
            return Ok((String::new(), call));
        }
        Ok((
            format!("{} {what}", t.button.unwrap_or("Do"))
                .trim()
                .to_string(),
            call,
        ))
    }
}

impl Described {
    /// What a read with no show of its own answered, as a few lines: its text, or the
    /// names or titles of what it lists.
    fn answered(&self, call: &Call, got: &Json) -> Facts {
        let item = |j: &Json| -> Option<String> {
            match j {
                Json::Str(s) => Some(s.clone()),
                Json::Obj(_) => ["name", "title", "label"]
                    .iter()
                    .find_map(|k| j.get(k).and_then(text)),
                _ => None,
            }
        };
        let list = match got {
            Json::Arr(a) => a.clone(),
            Json::Obj(m) => m
                .iter()
                .find_map(|(_, v)| match v {
                    Json::Arr(a) => Some(a.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
            _ => vec![],
        };
        let mut lines: Vec<String> = list
            .iter()
            .filter_map(item)
            .map(|l| super::mcp::clean(&l).chars().take(80).collect())
            .take(4)
            .collect();
        if lines.is_empty() {
            lines.push("Nothing found".into());
        }
        let about = self.tool(&call.tool).map_or("", |t| t.about.as_str());
        let title: String = about
            .split(['.', '\n'])
            .next()
            .unwrap_or(self.app)
            .chars()
            .take(60)
            .collect();
        Facts {
            id: "answer".into(),
            title,
            lines,
            actions: vec![CANCEL.into()],
            effects: vec![Effect::None],
            form: "info",
            importance: 4,
            light: self.light,
            asked_for: true,
            ..Default::default()
        }
    }
}

/// The `{name}` slots of a template.
fn slots(tpl: &str) -> Vec<String> {
    tpl.split('{')
        .skip(1)
        .filter_map(|r| r.split_once('}').map(|(n, _)| n.to_string()))
        .collect()
}

/// A template filled from named values; a slot with no value is left empty.
fn fill_from(tpl: &str, values: &[(String, String)]) -> String {
    let mut out = tpl.to_string();
    for n in slots(tpl) {
        let v = values
            .iter()
            .find(|(k, _)| *k == n)
            .map_or("", |(_, v)| v.as_str());
        out = out.replace(&format!("{{{n}}}"), v);
    }
    out
}

/// Metres as people say them: "350 m", "1.2 km".
pub fn distance(m: f64) -> String {
    if m < 1000.0 {
        format!("{} m", ((m / 10.0).round() * 10.0) as i64)
    } else {
        format!("{:.1} km", m / 1000.0)
    }
}

/// What a request in words becomes when it cannot be understood.
fn unclear(app: &str, light: u32, why: &str) -> Facts {
    Facts {
        id: DRAFT.into(),
        title: format!("{app} didn't get that"),
        lines: vec![why.into()],
        actions: vec![CANCEL.into()],
        effects: vec![Effect::None],
        form: "info",
        importance: 4,
        light,
        asked_for: true,
        ..Default::default()
    }
}

/// An answer as compact JSON for the model, without any member whose name says it holds
/// a credential (`token`, `secret`, `password`...).
pub fn scrubbed(j: &Json) -> String {
    fn esc(s: &str) -> String {
        s.chars()
            .flat_map(|c| match c {
                '"' => vec!['\\', '"'],
                '\\' => vec!['\\', '\\'],
                c if c.is_control() => vec![' '],
                c => vec![c],
            })
            .collect()
    }
    match j {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Num(_) => text(j).unwrap_or_default(),
        Json::Str(s) => format!("\"{}\"", esc(s)),
        Json::Arr(a) => format!("[{}]", a.iter().map(scrubbed).collect::<Vec<_>>().join(",")),
        Json::Obj(m) => format!(
            "{{{}}}",
            m.iter()
                .filter(|(k, _)| !super::secret_name(k))
                .map(|(k, v)| format!("\"{}\":{}", esc(k), scrubbed(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

/// The items of an answer: the array at `each` (`""` is the answer itself as an array),
/// or the whole answer as one item.
fn each<'a>(answer: &'a Json, path: &Option<String>) -> Vec<&'a Json> {
    let at = match path.as_deref() {
        None => return vec![answer],
        Some("") => Some(answer),
        Some(p) => pick(answer, p),
    };
    match at {
        Some(Json::Arr(a)) => a.iter().collect(),
        _ => vec![],
    }
}

/// `a.b.0.c` inside an answer.
pub fn pick<'a>(j: &'a Json, path: &str) -> Option<&'a Json> {
    path.split('.')
        .try_fold(j, |v, k| match k.parse::<usize>() {
            Ok(i) => v.at(i),
            Err(_) => v.get(k),
        })
}

/// A value as text: strings as they are, whole numbers without a decimal point.
pub fn text(j: &Json) -> Option<String> {
    match j {
        Json::Str(s) => Some(s.clone()),
        Json::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => Some(format!("{}", *n as i64)),
        Json::Num(n) => Some(n.to_string()),
        Json::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn holds(c: &Option<Cond>, item: &Json) -> bool {
    let Some(c) = c else { return true };
    if c.to != "0" {
        let same = pick(item, &c.path).and_then(text).as_deref() == Some(c.to.as_str());
        return same == (c.op == "==");
    }
    let v = pick(item, &c.path)
        .and_then(text)
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(0.0);
    match c.op.as_str() {
        "<" => v < 0.0,
        ">" => v > 0.0,
        "!=" => v != 0.0,
        _ => v == 0.0,
    }
}

/// Money as people say it: ₹1,240 or ₹1,23,456.78; other currencies by their code.
pub fn money(amount: &str, currency: &str) -> Option<String> {
    let v: f64 = amount.trim().parse().ok()?;
    let minor = (v.abs() * 100.0).round() as i64;
    let (major, cents) = (minor / 100, minor % 100);
    let mut digits = major.to_string();
    if currency == "INR" {
        // Indian grouping: the last three digits, then pairs.
        let (head, tail) = digits.split_at(digits.len().saturating_sub(3));
        let mut h = String::new();
        for (i, c) in head.chars().enumerate() {
            if i > 0 && (head.len() - i) % 2 == 0 {
                h.push(',');
            }
            h.push(c);
        }
        digits = if h.is_empty() {
            tail.into()
        } else {
            format!("{h},{tail}")
        };
    }
    let sym = if currency == "INR" {
        "₹".into()
    } else {
        format!("{currency} ")
    };
    Some(match cents {
        0 => format!("{sym}{digits}"),
        c => format!("{sym}{digits}.{c:02}"),
    })
}

impl Source for Described {
    fn description(&self) -> Description {
        let mut actions: Vec<Action> = self
            .tools
            .iter()
            .filter_map(|t| {
                Some(Action {
                    name: t.button?,
                    capability: capability(t.effect),
                    effect: t.effect,
                })
            })
            .collect();
        actions.push(Action {
            name: CANCEL,
            capability: "show",
            effect: Effect::None,
        });
        Description {
            app: self.app,
            source: self.source,
            fields: self.fields.clone(),
            importance: self.importance,
            refresh: self.refresh,
            must_show: vec![],
            actions,
            ai_written: true,
        }
    }

    fn light(&self) -> u32 {
        self.light
    }

    fn web(&self) -> bool {
        !self.base.starts_with("phone://") || self.tools.iter().any(|t| t.url.is_some())
    }

    fn look(&mut self, cx: &Cx) -> Result<Vec<Change>, Fail> {
        self.creds(cx)?;
        self.mcp_start(cx)?;
        let mut out = vec![];
        for sh in self.show.clone() {
            let args = if sh.on_ask {
                self.asked.get(&sh.read).cloned()
            } else {
                sh.args
                    .iter()
                    .map(|(k, v)| Some((k.clone(), self.fill(cx, v, &Json::Null)?)))
                    .collect()
            };
            // Nothing asked for yet, or nothing to fill it with (no place to go): not shown.
            let Some(args) = args else {
                out.push(Change::Gone(sh.id.clone()));
                continue;
            };
            let mut answer = self.send(
                cx,
                &Call {
                    tool: sh.read.clone(),
                    args,
                },
            )?;
            let mut sh = sh;
            if let Some((read, tpl)) = sh.expand.clone() {
                let ids: Vec<String> = each(&answer, &sh.each)
                    .into_iter()
                    .filter_map(text)
                    .collect();
                let mut full = vec![];
                for id in ids.iter().take(sh.max * 3) {
                    let args: Vec<(String, String)> = tpl
                        .iter()
                        .map(|(k, v)| (k.clone(), v.replace("{item}", id)))
                        .collect();
                    if let Ok(call) = self.check(&read, &args) {
                        full.extend(self.send(cx, &call).ok());
                    }
                }
                answer = Json::Arr(full);
                sh.each = Some(String::new());
            }
            self.seen.retain(|(r, _)| r != &sh.id);
            if let Some(view) = self.model_view(&sh, &answer) {
                self.seen.push((sh.id.clone(), view));
            }
            out.push(Change::Show(self.render(cx, &sh, &answer)));
        }
        Ok(out)
    }

    fn act(&mut self, cx: &Cx, task: &str, job: &JobKind) -> Result<Vec<Change>, Fail> {
        match job {
            JobKind::Words(w) => {
                let Some(model) = cx.model else {
                    let why = "Fabric's AI isn't connected yet, so typed requests can't be read";
                    return Ok(vec![Change::Show(unclear(self.app, self.light, why))]);
                };
                self.mcp_start(cx)?;
                let prompt = match self.prompt(cx, w) {
                    Ok(p) => p,
                    Err(why) => return Ok(vec![Change::Show(unclear(self.app, self.light, &why))]),
                };
                let answer = model.ask(&prompt).map_err(Fail::Broken)?;
                if let Ok((label, call)) = self.draft(&answer)
                    && label.is_empty()
                    && !self.show.iter().any(|s| s.read == call.tool)
                {
                    // A read the file shows nothing for (a server's own tool): its answer
                    // as words, at once.
                    let got = self.send(cx, &call)?;
                    return Ok(vec![Change::Show(self.answered(&call, &got))]);
                }
                if let Ok((label, call)) = self.draft(&answer)
                    && label.is_empty()
                {
                    self.asked.insert(call.tool.clone(), call.args);
                    let mut c = self.look(cx)?;
                    for ch in c.iter_mut() {
                        if let Change::Show(f) = ch {
                            f.asked_for = true;
                        }
                    }
                    return Ok(c);
                }
                Ok(vec![Change::Show(match self.draft(&answer) {
                    Ok((label, call)) => {
                        let lines = self.shown(&call);
                        let effect = self.effect(&call);
                        self.calls.retain(|(t, _), _| t != DRAFT);
                        self.calls.insert((DRAFT.into(), label.clone()), call);
                        Facts {
                            id: DRAFT.into(),
                            title: label.clone(),
                            lines,
                            actions: vec![label, CANCEL.into()],
                            effects: vec![effect, Effect::None],
                            form: "info",
                            importance: 5,
                            light: self.light,
                            asked_for: true,
                            ..Default::default()
                        }
                    }
                    Err(why) => unclear(self.app, self.light, &why),
                })])
            }
            JobKind::Action(a) if a == CANCEL => {
                self.calls.retain(|(t, _), _| t != task);
                Ok(vec![Change::Gone(task.into())])
            }
            JobKind::Action(a) => {
                let call = self
                    .calls
                    .get(&(task.to_string(), a.clone()))
                    .cloned()
                    .ok_or(Fail::Broken(format!("no longer offered: {a}")))?;
                let mut c = vec![];
                match self.tool(&call.tool).and_then(|t| t.local) {
                    Some(Local::Keep) => {
                        self.kept = call.args.clone();
                        // What was asked for is answered: its results step aside.
                        let asked: Vec<String> = self.asked.drain().map(|(t, _)| t).collect();
                        for sh in self.show.iter().filter(|s| asked.contains(&s.read)) {
                            c.push(Change::Gone(sh.id.clone()));
                        }
                    }
                    Some(Local::Forget) => self.kept.clear(),
                    None => {
                        self.send(cx, &call)?;
                    }
                }
                if task == DRAFT {
                    self.calls.retain(|(t, _), _| t != DRAFT);
                    c.push(Change::Gone(DRAFT.into()));
                }
                c.extend(self.look(cx)?);
                Ok(c)
            }
            JobKind::SignIn(_) => Ok(vec![]),
        }
    }

    fn sign_in(&mut self, cx: &Cx, answer: &str) -> Result<(), Fail> {
        let Some(si) = self.sign_in.clone() else {
            return Ok(());
        };
        let all = cx.vault.all(self.app);
        if !si.steps.is_empty() && si.parts.iter().all(|p| all.iter().any(|(k, _)| k == p)) {
            return self.answer_step(cx, &si, all, answer);
        }
        // One part: the whole answer without spaces. Several: one per space-separated word.
        let typed: Vec<String> = match si.parts.len() {
            1 => vec![answer.chars().filter(|c| !c.is_whitespace()).collect()],
            _ => answer.split_whitespace().map(String::from).collect(),
        };
        // An app id can be short (Telegram's is a number); a key never is.
        let least = if si.steps.is_empty() { 8 } else { 4 };
        let good = |k: &String| {
            k.len() >= least && k.len() <= 512 && k.chars().all(|c| c.is_ascii_graphic())
        };
        if typed.len() != si.parts.len() || !typed.iter().all(good) {
            let what = match si.parts.len() {
                1 => "That doesn't look like a key".to_string(),
                n => format!("Type the {n} parts with a space between"),
            };
            return Err(self.signed_out(&what));
        }
        let mut creds: Vec<(String, String)> = si.parts.iter().cloned().zip(typed).collect();
        // A conversational sign-in keeps what was typed, then goes as far as it can.
        if !si.steps.is_empty() {
            for (k, v) in &creds {
                cx.vault
                    .set(self.app, k, v)
                    .map_err(|e| Fail::Broken(format!("could not keep the sign-in: {e}")))?;
            }
            return self.creds(cx).map(|_| ());
        }
        if let Some(ex) = &si.exchange {
            let got = self.exchange(cx, ex, &creds)?;
            creds.extend(got);
        }
        // An app reached over MCP proves the sign-in by saying hello with it.
        if si.check.is_empty() && self.mcp.is_some() {
            for (k, v) in &creds {
                cx.vault
                    .set(self.app, k, v)
                    .map_err(|e| Fail::Broken(format!("could not keep the sign-in: {e}")))?;
            }
            self.mcp_ready
                .store(false, std::sync::atomic::Ordering::SeqCst);
            return self
                .mcp_start(cx)
                .inspect_err(|_| cx.vault.forget(self.app));
        }
        let check = self.check(&si.check, &[]).map_err(Fail::Broken)?;
        let r = self.request(cx, &check, &creds)?;
        let reply = cx.net.send(&r).map_err(Fail::Broken)?;
        let j = (reply.status == 200)
            .then(|| Json::parse(&reply.body))
            .flatten()
            .ok_or_else(|| self.signed_out("The app didn't accept that key"))?;
        let mut keep = creds;
        for (name, path) in &si.keep {
            let v = pick(&j, path)
                .and_then(text)
                .ok_or(Fail::Broken(format!("no {path}")))?;
            keep.push((name.clone(), v));
        }
        for (k, v) in keep {
            cx.vault
                .set(self.app, &k, &v)
                .map_err(|e| Fail::Broken(format!("could not keep the sign-in: {e}")))?;
        }
        Ok(())
    }
}
