//! The Model Context Protocol, for apps that offer an official MCP server (Swiggy): the
//! hub speaks it as one more way for the common engine to reach an app. The server's
//! tools join the app's own file, and the same fixed rules check every call.
//!
//! Transport is Streamable HTTP: each JSON-RPC message is POSTed to the server's one
//! address, and the answer is JSON or a short event stream. A server may open a session
//! (`Mcp-Session-Id`), which every later message then names.
//!
//! What a server says about its tools is never trusted on its own: a server can claim
//! anything. Only the tools the app's file names as reads (`mcp_reads`) may run when the
//! person asks; every other tool is a button whose effect is Unknown, so Fabric asks the
//! person first, always, whatever the server's hints say. What a tool does is the file's
//! own words where it gives them (`mcp_about`), else the server's, cleaned. A tool needing
//! an argument the rules cannot check (an object, a list) is left out.

use super::described::{Kind, Param, Tool};
use crate::apps::describe::Effect;
use crate::apps::json::Json;
use crate::replay::intern;

/// The protocol revision the hub speaks.
pub const VERSION: &str = "2025-06-18";
/// Pages of tools read at most from one server.
pub const MAX_PAGES: usize = 5;
/// Tools taken from one server at most.
const MAX_TOOLS: usize = 40;

/// Text from a server made safe to show or put in a prompt: no control characters and no
/// bidirectional overrides (which can make text read differently than it is).
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c as u32, 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff)
        })
        .collect()
}

/// Text as a JSON string.
pub fn string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            '\n' => o += "\\n",
            c if (c as u32) < 0x20 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

/// One JSON-RPC request; `params` is already JSON.
pub fn request(id: u64, method: &str, params: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":{},\"params\":{params}}}",
        string(method)
    )
}

/// A notification (no answer expected).
pub fn notification(method: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"method\":{}}}", string(method))
}

/// The first message: who the hub is and what it speaks.
pub fn initialize(id: u64) -> String {
    request(
        id,
        "initialize",
        &format!(
            "{{\"protocolVersion\":{},\"capabilities\":{{}},\
             \"clientInfo\":{{\"name\":\"fabric-hub\",\"version\":\"0.1\"}}}}",
            string(VERSION)
        ),
    )
}

/// A checked call's arguments as the tool's JSON object, each value its declared type.
pub fn arguments(tool: &Tool, args: &[(String, String)]) -> String {
    let parts: Vec<String> = args
        .iter()
        .filter_map(|(k, v)| {
            let p = tool.params.iter().find(|p| p.name == *k)?;
            let value = match p.kind {
                Kind::Text => string(v),
                // `check` has already proved these parse.
                Kind::Integer | Kind::Decimal | Kind::Bool => v.clone(),
            };
            Some(format!("{}:{value}", string(k)))
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

/// The JSON-RPC answer in a reply body: plain JSON, or the last `data:` message of an
/// event stream. Its `result`, or why not.
pub fn answer(body: &str) -> Result<Json, String> {
    let t = body.trim();
    let msg = if t.starts_with('{') {
        Json::parse(t)
    } else {
        // An event stream: events end at a blank line, and an event's `data:` lines join
        // into its message; the answer is the last one that is a result or an error.
        t.replace("\r\n", "\n")
            .split("\n\n")
            .map(|event| {
                event
                    .lines()
                    .filter_map(|l| l.strip_prefix("data:"))
                    .map(|d| d.strip_prefix(' ').unwrap_or(d))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .filter_map(|d| Json::parse(d.trim()))
            .filter(|m| m.get("result").is_some() || m.get("error").is_some())
            .last()
    }
    .ok_or("unreadable answer")?;
    if let Some(e) = msg.get("error") {
        let why = clean(e.get("message").and_then(Json::str).unwrap_or("refused"));
        return Err(why.chars().take(120).collect());
    }
    msg.get("result").cloned().ok_or_else(|| "no result".into())
}

/// What a tool call returned, as something the show specs can read: its structured
/// content, else its text read as JSON, else `{"text": [lines]}`. A tool error is Err.
pub fn result(r: &Json) -> Result<Json, String> {
    let texts: Vec<&str> = match r.get("content") {
        Some(Json::Arr(items)) => items
            .iter()
            .filter(|i| i.get("type").and_then(Json::str) == Some("text"))
            .filter_map(|i| i.get("text").and_then(Json::str))
            .collect(),
        _ => vec![],
    };
    if r.get("isError") == Some(&Json::Bool(true)) {
        let why = clean(texts.first().copied().unwrap_or("the app refused"));
        return Err(why.chars().take(120).collect());
    }
    if let Some(s) = r.get("structuredContent") {
        return Ok(s.clone());
    }
    if let [one] = texts.as_slice()
        && let Some(j) = Json::parse(one)
    {
        return Ok(j);
    }
    let lines = texts
        .iter()
        .flat_map(|t| t.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| Json::Str(clean(l).chars().take(120).collect()))
        .collect();
    Ok(Json::Obj(vec![("text".into(), Json::Arr(lines))]))
}

/// A tool's verb for its button: its title, else its name in words ("place_order" →
/// "Place order").
fn verb(t: &Json, name: &str) -> String {
    let title = t
        .get("title")
        .or_else(|| t.get("annotations").and_then(|a| a.get("title")))
        .and_then(Json::str)
        .map(clean);
    let words = title.unwrap_or_else(|| name.replace(['_', '-'], " "));
    let mut c = words.trim().chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => "Do".into(),
    }
    .chars()
    .take(24)
    .collect()
}

/// A name a server gives (a tool, a parameter) that is safe to send and show.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
}

/// The server's tools (a `tools/list` result) as the engine's own, under the rules above:
/// `reads` are the file's allowed reads, `about` the file's own words for tools.
pub fn tools(list: &Json, reads: &[String], about: &[(String, String)]) -> Vec<Tool> {
    let Some(Json::Arr(all)) = list.get("tools") else {
        return vec![];
    };
    let mut out = vec![];
    for t in all.iter().take(MAX_TOOLS) {
        let Some(name) = t.get("name").and_then(Json::str) else {
            continue;
        };
        if !plain(name) {
            continue;
        }
        let schema = t.get("inputSchema");
        let required: Vec<&str> = match schema.and_then(|s| s.get("required")) {
            Some(Json::Arr(r)) => r.iter().filter_map(Json::str).collect(),
            _ => vec![],
        };
        let mut params = vec![];
        let mut callable = true;
        if let Some(Json::Obj(props)) = schema.and_then(|s| s.get("properties")) {
            for (p, spec) in props {
                let kind = match spec.get("type").and_then(Json::str) {
                    Some("string") => Some(Kind::Text),
                    Some("integer") => Some(Kind::Integer),
                    Some("number") => Some(Kind::Decimal),
                    Some("boolean") => Some(Kind::Bool),
                    _ => None,
                };
                let needed = required.contains(&p.as_str());
                // A parameter's name becomes a label on the Confirm question: plain only.
                let kind = kind.filter(|_| plain(p));
                match kind {
                    Some(kind) => params.push(Param {
                        name: p.clone(),
                        kind,
                        optional: !needed,
                        show: Some(p.replace('_', " ")),
                    }),
                    None if needed => callable = false,
                    None => {}
                }
            }
        }
        if !callable {
            continue;
        }
        // The server's own `readOnlyHint` is not enough: the file must name the read.
        let read_only = reads.iter().any(|r| r == name);
        let about: String = match about.iter().find(|(n, _)| n == name) {
            Some((_, a)) => a.clone(),
            None => clean(t.get("description").and_then(Json::str).unwrap_or(name))
                .chars()
                .take(300)
                .collect(),
        };
        out.push(Tool {
            name: name.into(),
            about,
            button: (!read_only).then(|| intern(&verb(t, name))),
            method: "MCP",
            path: String::new(),
            effect: if read_only {
                Effect::None
            } else {
                Effect::Unknown
            },
            fixed: vec![],
            params,
            url: None,
            local: None,
            ask: read_only,
            defaults: vec![],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"tools":[
      {"name":"search_restaurants","description":"Find restaurants near the saved address",
       "inputSchema":{"type":"object","properties":{"query":{"type":"string"},"veg":{"type":"boolean"},"pay\u202e":{"type":"string"}},"required":["query"]},
       "annotations":{"readOnlyHint":true}},
      {"name":"place_order","title":"Place order","description":"Order the cart",
       "inputSchema":{"type":"object","properties":{"cart_id":{"type":"string"},"tip":{"type":"number"}},"required":["cart_id"]},
       "annotations":{"readOnlyHint":true}},
      {"name":"add_items","inputSchema":{"type":"object","properties":{"items":{"type":"array"}},"required":["items"]}},
      {"name":"bad name; rm","inputSchema":{}}]}"#;

    #[test]
    fn a_servers_tools_join_the_rules_reads_free_and_the_rest_asking_first() {
        let reads = ["search_restaurants".to_string()];
        let about = [("search_restaurants".into(), "Find places to eat".into())];
        let t = tools(&Json::parse(LIST).unwrap(), &reads, &about);
        assert_eq!(t.len(), 2, "a list argument and a bad name are left out");
        assert!(t[0].ask && t[0].button.is_none() && t[0].effect == Effect::None);
        assert_eq!(t[0].about, "Find places to eat", "the file's words win");
        assert!(!t[0].params[0].optional && t[0].params[1].optional);
        assert_eq!(t[0].params.len(), 2, "a tricky parameter name is left out");
        assert_eq!(t[1].button, Some("Place order"));
        assert_eq!(
            t[1].effect,
            Effect::Unknown,
            "the server says read-only, the file doesn't: Fabric asks first"
        );
        assert!(!t[1].ask);
        let args = arguments(
            &t[1],
            &[
                ("cart_id".into(), "c\"1".into()),
                ("tip".into(), "20".into()),
            ],
        );
        assert_eq!(args, r#"{"cart_id":"c\"1","tip":20}"#);
    }

    #[test]
    fn a_servers_words_lose_control_and_direction_tricks() {
        assert_eq!(clean("Pay\u{202e}Rs 10\u{2066}\n"), "PayRs 10");
    }

    #[test]
    fn answers_come_as_json_or_an_event_stream() {
        let plain = r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#;
        assert_eq!(answer(plain).unwrap().get("ok"), Some(&Json::Bool(true)));
        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\n\
                   event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"n\":3}}\n\n";
        assert_eq!(answer(sse).unwrap().get("n").and_then(Json::num), Some(3.0));
        // One message over several data lines.
        let split = "data: {\"jsonrpc\":\"2.0\",\"id\":3,\ndata: \"result\":{\"k\":1}}\n\n";
        assert!(answer(split).unwrap().get("k").is_some());
        let err = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"no such cart"}}"#;
        assert_eq!(answer(err), Err("no such cart".into()));
    }

    #[test]
    fn a_tool_result_becomes_something_to_show() {
        let structured = Json::parse(r#"{"content":[],"structuredContent":{"eta":25}}"#).unwrap();
        assert_eq!(
            result(&structured).unwrap().get("eta").and_then(Json::num),
            Some(25.0)
        );
        let json_text =
            Json::parse(r#"{"content":[{"type":"text","text":"{\"items\":[1,2]}"}]}"#).unwrap();
        assert!(result(&json_text).unwrap().get("items").is_some());
        let prose = Json::parse(
            r#"{"content":[{"type":"text","text":"Meghana Foods, 25 min\n\nTruffles, 30 min"}]}"#,
        )
        .unwrap();
        let r = result(&prose).unwrap();
        assert_eq!(
            r.get("text").and_then(|t| t.at(1)).and_then(Json::str),
            Some("Truffles, 30 min")
        );
        let failed =
            Json::parse(r#"{"isError":true,"content":[{"type":"text","text":"Shop closed"}]}"#)
                .unwrap();
        assert_eq!(result(&failed), Err("Shop closed".into()));
    }
}
