use super::described::{self, Described};
use super::*;
use crate::apps::describe::Effect;
use crate::apps::json::Json;
use crate::moment::Moment;
use std::sync::Mutex;

const KEY: &str = "abcdefghijklmnopqrstuvwxyz0123";

/// Answers by the end of the URL's path, and remembers every request.
struct Recorded {
    answers: Vec<(&'static str, u16, String)>,
    sent: Mutex<Vec<Request>>,
}

impl Net for Recorded {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        self.sent.lock().unwrap().push(r.clone());
        let path = r.url.split('?').next().unwrap_or("");
        self.answers
            .iter()
            .find(|(end, _, _)| path.ends_with(end))
            .map(|(_, status, body)| Reply {
                status: *status,
                body: body.clone(),
                ..Default::default()
            })
            .ok_or_else(|| "offline".into())
    }
}

const FRIENDS: &str = r#"{"friends":[
 {"id":11,"first_name":"Ravi","last_name":"Kumar","balance":[{"currency_code":"INR","amount":"-450.0"}]},
 {"id":12,"first_name":"Neha","last_name":null,"balance":[{"currency_code":"INR","amount":"1200.5"}]},
 {"id":13,"first_name":"Arun","last_name":"S","balance":[]}]}"#;

fn net(first: Vec<(&'static str, u16, &str)>) -> Recorded {
    let mut answers: Vec<_> = first
        .into_iter()
        .map(|(a, b, c)| (a, b, c.to_string()))
        .collect();
    answers.push(("/get_friends", 200, FRIENDS.into()));
    answers.push(("/get_current_user", 200, r#"{"user":{"id":7}}"#.into()));
    answers.push((
        "/create_expense",
        200,
        r#"{"expenses":[{"id":1}],"errors":{}}"#.into(),
    ));
    Recorded {
        answers,
        sent: Mutex::new(vec![]),
    }
}

fn hub_key() -> fabric_secure::Keypair {
    fabric_secure::Keypair::from_secret([9; 32])
}

fn vault(name: &str) -> Vault {
    let dir = std::env::temp_dir().join(format!("fabric-vault-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Vault::new(dir, &hub_key())
}

fn signed_in(v: &Vault) {
    v.set("Splitwise", "key", KEY).unwrap();
    v.set("Splitwise", "me", "7").unwrap();
}

fn splitwise() -> Described {
    Described::parse(FILES[0].1).expect("the Splitwise file passes the rules")
}

/// A model that answers with what the test wants, and remembers what it was asked.
struct Scripted(&'static str, Mutex<Vec<String>>);

impl Model for Scripted {
    fn ask(&self, prompt: &str) -> Result<String, String> {
        self.1.lock().unwrap().push(prompt.into());
        Ok(self.0.into())
    }
}

#[test]
fn curl_gets_the_request_on_its_input_and_never_reads_a_file() {
    let r = Request::form(
        "https://x.test/a",
        &[("note".into(), "@/etc/passwd \"hi\"".into())],
    )
    .header("Authorization", "Bearer k");
    let c = curl_config(&r).unwrap();
    assert!(c.contains("data-raw = \"note=%40%2Fetc%2Fpasswd%20%22hi%22\""));
    assert!(c.contains("header = \"Authorization: Bearer k\""));
    assert!(curl_config(&Request::get("http://x.test")).is_err());
    let bad = Request::get("https://x.test").header("A", "b\nurl = \"https://evil\"");
    assert!(curl_config(&bad).is_err());
    assert_eq!(
        host("https://secure.splitwise.com/api/v3.0/x?k=1"),
        "secure.splitwise.com"
    );
}

#[test]
fn the_vault_is_locked_at_rest_private_and_keeps_apps_apart() {
    let v = vault("apart");
    v.set("Splitwise", "key", "one-secret").unwrap();
    v.set("Splitwise", "key", "two-secret").unwrap();
    v.set("YouTube", "key", "three").unwrap();
    assert_eq!(v.get("Splitwise", "key").as_deref(), Some("two-secret"));
    assert_eq!(v.get("YouTube", "key").as_deref(), Some("three"));
    assert!(v.set("Splitwise", "key", "a\nme=1").is_err());
    let on_disk = std::fs::read(v.file("Splitwise")).unwrap();
    assert!(!on_disk.windows(10).any(|w| w == b"two-secret"));
    // Another hub's key cannot open it.
    let thief = Vault::new(v.dir.clone(), &fabric_secure::Keypair::from_secret([1; 32]));
    assert_eq!(thief.get("Splitwise", "key"), None);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(v.file("Splitwise"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    v.forget("Splitwise");
    assert_eq!(v.get("Splitwise", "key"), None);
}

#[test]
fn money_reads_the_way_people_say_it() {
    assert_eq!(described::money("1240", "INR").unwrap(), "₹1,240");
    assert_eq!(
        described::money("123456.78", "INR").unwrap(),
        "₹1,23,456.78"
    );
    assert_eq!(described::money("-450.0", "INR").unwrap(), "₹450");
    assert_eq!(described::money("9.99", "USD").unwrap(), "USD 9.99");
}

#[test]
fn a_bad_app_file_is_refused_not_guessed() {
    assert!(Described::parse("{}").is_err());
    let plain = FILES[0].1.replace("https://secure", "http://secure");
    assert!(Described::parse(&plain).is_err());
    let odd = FILES[0]
        .1
        .replace("\"effect\": \"money\"", "\"effect\": \"maybe\"");
    assert!(Described::parse(&odd).is_err());
}

#[test]
fn reads_become_what_the_person_sees_with_buttons_from_the_file() {
    let (n, v) = (net(vec![]), vault("balances"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut s = splitwise();
    let c = s.look(&cx).unwrap();
    let Change::Show(f) = &c[0] else { panic!() };
    assert_eq!(f.title, "Who owes whom");
    assert_eq!(
        f.lines,
        vec!["You owe Ravi ₹450", "Neha owes you ₹1,200.50"]
    );
    assert_eq!(f.actions, vec!["Settle with Ravi", "Settle with Neha"]);
    assert_eq!(f.effects, vec![Effect::Money, Effect::Money]);
    // The key is attached as the request goes out, and only there.
    let sent = n.sent.lock().unwrap();
    assert!(
        sent[0]
            .headers
            .contains(&("Authorization".into(), format!("Bearer {KEY}")))
    );
}

#[test]
fn a_button_sends_exactly_the_checked_call() {
    let (n, v) = (net(vec![]), vault("settle"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut s = splitwise();
    s.look(&cx).unwrap();
    s.act(&cx, "balances", &JobKind::Action("Settle with Ravi".into()))
        .unwrap();
    let sent = n.sent.lock().unwrap();
    let pay = sent
        .iter()
        .find(|r| r.method == "POST")
        .unwrap()
        .body
        .clone()
        .unwrap();
    // The person (7) owes Ravi (11), so the person pays Ravi the whole ₹450.
    assert!(pay.contains("payment=true"), "{pay}");
    assert!(
        pay.contains("users__0__user_id=7&users__0__paid_share=450.0"),
        "{pay}"
    );
    assert!(pay.contains("users__1__user_id=11"), "{pay}");
    drop(sent);
    assert!(
        s.act(&cx, "balances", &JobKind::Action("Settle with Arun".into()))
            .is_err()
    );
}

#[test]
fn the_rules_refuse_any_call_the_file_does_not_allow() {
    let s = splitwise();
    let ok = [
        ("cost", "10"),
        ("currency_code", "INR"),
        ("users__0__user_id", "7"),
        ("users__0__paid_share", "10"),
        ("users__0__owed_share", "0"),
        ("users__1__user_id", "11"),
        ("users__1__paid_share", "0"),
        ("users__1__owed_share", "10"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()));
    assert!(s.check("settle_up", &ok).is_ok());
    let mut extra = ok.to_vec();
    extra.push(("group_id".into(), "99".into()));
    assert!(
        s.check("settle_up", &extra).is_err(),
        "fixed values cannot be changed"
    );
    let mut bad = ok.to_vec();
    bad[0].1 = "-10".into();
    assert!(s.check("settle_up", &bad).is_err());
    assert!(s.check("settle_up", &ok[1..]).is_err(), "cost is required");
    assert!(s.check("delete_everything", &ok).is_err());
}

#[test]
fn without_a_model_words_are_not_guessed() {
    let (n, v) = (net(vec![]), vault("nomodel"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let words = JobKind::Words("split 600 with ravi".into());
    let c = splitwise().act(&cx, "balances", &words).unwrap();
    let Change::Show(f) = &c[0] else { panic!() };
    assert_eq!(f.id, "draft");
    assert!(f.lines[0].contains("AI isn't connected"));
}

#[test]
fn words_become_a_draft_and_never_show_the_model_a_secret() {
    let (n, v) = (net(vec![]), vault("words"));
    signed_in(&v);
    let model = Scripted(
        r#"{"tool":"add_expense","what":"dinner with Ravi","args":{"cost":"600","description":"Dinner",
        "currency_code":"INR","users__0__user_id":"7","users__0__paid_share":"600",
        "users__0__owed_share":"300","users__1__user_id":"11","users__1__paid_share":"0",
        "users__1__owed_share":"300"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut s = splitwise();
    s.look(&cx).unwrap();
    let before = n.sent.lock().unwrap().len();
    let words = JobKind::Words("split 600 for dinner with ravi".into());
    let c = s.act(&cx, "balances", &words).unwrap();
    // Words alone sent nothing to Splitwise.
    assert_eq!(n.sent.lock().unwrap().len(), before);
    let Change::Show(f) = &c[0] else { panic!() };
    assert_eq!(f.title, "Add dinner with Ravi");
    assert_eq!(
        f.lines,
        vec![
            "Total: 600",
            "For: Dinner",
            "Your share: 300",
            "Their share: 300"
        ]
    );
    assert_eq!(f.actions, vec!["Add dinner with Ravi", "Cancel"]);
    let asked = model.1.lock().unwrap();
    assert!(asked[0].contains("Ravi") && asked[0].contains("user id 7"));
    assert!(!asked[0].contains(KEY));
    drop(asked);
    let press = JobKind::Action("Add dinner with Ravi".into());
    s.act(&cx, "draft", &press).unwrap();
    assert!(n.sent.lock().unwrap().iter().any(|r| r.method == "POST"));
}

#[test]
fn a_model_answer_outside_the_file_is_refused() {
    let s = splitwise();
    assert!(
        s.draft(r#"{"tool":"get_friends","args":{}}"#).is_err(),
        "reads have no button"
    );
    assert!(s.draft(r#"{"tool":"wipe","args":{}}"#).is_err());
    assert!(s.draft("sure! here you go").is_err());
    let why = s
        .draft(r#"{"none":"Who should I split with?"}"#)
        .unwrap_err();
    assert_eq!(why, "Who should I split with?");
}

#[test]
fn credentials_in_an_answer_never_reach_the_model() {
    let leaky = format!(
        r#"{{"friends":[{{"id":1,"first_name":"{KEY}","access_token":"tok-123",
        "balance":[{{"currency_code":"INR","amount":"5"}}]}}]}}"#
    );
    let (n, v) = (
        net(vec![("/get_friends", 200, leaky.as_str())]),
        vault("leak"),
    );
    signed_in(&v);
    let model = Scripted(r#"{"none":"?"}"#, Mutex::new(vec![]));
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut s = splitwise();
    s.look(&cx).unwrap();
    // A key inside a member the model may see stops the whole prompt.
    assert!(s.prompt(&cx, "hello").is_err());
    let j = Json::parse(&leaky).unwrap();
    assert!(!described::scrubbed(&j).contains("tok-123"));
    s.act(&cx, "balances", &JobKind::Words("hello".into()))
        .unwrap();
    assert!(
        model.1.lock().unwrap().is_empty(),
        "nothing was sent to the model"
    );
}

#[test]
fn the_model_sees_only_what_the_file_allows() {
    let (n, v) = (net(vec![]), vault("minimal"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut s = splitwise();
    s.look(&cx).unwrap();
    let p = s.prompt(&cx, "split 600 with ravi").unwrap();
    // Ids and first names only: no balances (Finance), no surnames or emails.
    assert!(p.contains(r#"{"id":11,"first_name":"Ravi"}"#), "{p}");
    assert!(
        !p.contains("450") && !p.contains("1200") && !p.contains("Kumar"),
        "{p}"
    );
}

#[test]
fn keys_typed_in_the_open_are_recognised() {
    assert!(looks_secret(KEY));
    assert!(looks_secret("482913"));
    assert!(looks_secret("sk-live-9f8a7b6c5d4e3f2a1b0c"));
    assert!(!looks_secret("split 600 for dinner with ravi"));
    assert!(!looks_secret("weather"));
    assert!(!looks_secret("2026"));
}

#[test]
fn a_rejected_key_signs_out_and_a_busy_service_waits() {
    let (n, v) = (net(vec![("/get_friends", 401, "")]), vault("reject"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    assert!(matches!(splitwise().look(&cx), Err(Fail::SignIn(_))));
    assert_eq!(v.get("Splitwise", "key"), None);
    let (n, v) = (net(vec![("/get_friends", 429, "")]), vault("busy"));
    signed_in(&v);
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    assert_eq!(splitwise().look(&cx), Err(Fail::Wait(600)));
}

/// The Moment, as a sink, so the runner can be driven without the hub's threads.
struct Board(Mutex<Moment>);

impl Sink for Board {
    fn changes(&self, app: &'static str, changes: Vec<Change>) {
        self.0.lock().unwrap().show(app, &changes, 100);
    }
}

#[test]
fn a_sealed_sign_in_reaches_only_the_vault() {
    let (n, v) = (net(vec![]), vault("runner"));
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut r = Runner::new(vec![Box::new(splitwise())]);
    let board = Board(Mutex::new(Moment::default()));
    r.look(&cx, &board);
    let ask = Moment::live_id("Splitwise", SIGN_IN);
    let asks = |b: &Board| b.0.lock().unwrap().tasks.iter().any(|t| t.id == ask);
    assert!(asks(&board));
    let job = |data| Job {
        app: "Splitwise",
        task: SIGN_IN.into(),
        kind: JobKind::SignIn(data),
    };
    // Sealed for another app, it does not open: the question stays.
    let wrong = fabric_secure::seal::seal(&hub_key().public, "YouTube", KEY.as_bytes()).unwrap();
    r.work(&cx, &job(wrong), &board);
    assert_eq!(v.get("Splitwise", "key"), None);
    assert!(asks(&board));
    let sealed = fabric_secure::seal::seal(&hub_key().public, "Splitwise", KEY.as_bytes()).unwrap();
    r.work(&cx, &job(sealed), &board);
    assert_eq!(v.get("Splitwise", "key").as_deref(), Some(KEY));
    assert_eq!(v.get("Splitwise", "me").as_deref(), Some("7"));
    assert!(!asks(&board));
    let m = board.0.lock().unwrap();
    let b = m
        .tasks
        .iter()
        .find(|t| t.id == "Splitwise/balances")
        .unwrap();
    assert_eq!(b.app, "Splitwise");
    for t in &m.tasks {
        assert!(!t.title.contains(KEY) && !t.lines.iter().any(|l| l.contains(KEY)));
    }
    assert!(!m.cause.contains(KEY));
}

#[test]
fn a_sign_in_given_to_the_hub_counts_like_one_typed_on_a_device() {
    let (n, v) = (net(vec![]), vault("given"));
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut r = Runner::new(vec![Box::new(splitwise())]);
    let board = Board(Mutex::new(Moment::default()));
    r.look(&cx, &board);
    let ask = Moment::live_id("Splitwise", SIGN_IN);
    r.sign_in_given(&cx, "youtube", KEY, &board);
    assert_eq!(v.get("Splitwise", "key"), None);
    r.sign_in_given(&cx, "splitwise", KEY, &board);
    assert_eq!(v.get("Splitwise", "key").as_deref(), Some(KEY));
    assert_eq!(v.get("Splitwise", "me").as_deref(), Some("7"));
    let m = board.0.lock().unwrap();
    assert!(!m.tasks.iter().any(|t| t.id == ask));
    for t in &m.tasks {
        assert!(!t.title.contains(KEY) && !t.lines.iter().any(|l| l.contains(KEY)));
    }
}

#[test]
fn a_live_action_asks_first_then_goes_to_its_app() {
    let mut m = Moment::default();
    m.live.push("Splitwise");
    let f = Facts {
        id: "balances".into(),
        title: "Who owes whom".into(),
        actions: vec!["Settle with Ravi".into(), "Look".into()],
        effects: vec![Effect::Money],
        form: "info",
        importance: 3,
        ..Default::default()
    };
    m.show("Splitwise", &[Change::Show(f)], 100);
    let mut catalog = crate::apps::catalog();
    catalog.push(crate::apps::describe::validate(splitwise().description()).unwrap());
    let phone = crate::actions::Asker {
        kind: "phone",
        id: 1,
    };
    let act = |m: &mut Moment, input, t| crate::actions::act(m, &catalog, phone, input, t);
    assert!(act(&mut m, "act:Splitwise/balances:Settle with Ravi", 100));
    // Money: it asks first, and nothing goes to the app yet.
    assert!(m.pending.is_some() && m.jobs.is_empty());
    assert!(act(&mut m, "act:confirm:Confirm", 101));
    let want = Job {
        app: "Splitwise",
        task: "balances".into(),
        kind: JobKind::Action("Settle with Ravi".into()),
    };
    assert_eq!(m.jobs, vec![want]);
    // What a real app did cannot be undone by Fabric.
    assert!(!act(&mut m, "act:Splitwise/balances:Undo", 102));
    // An action with no stated effect counts as every effect: it asks first too.
    assert!(act(&mut m, "act:Splitwise/balances:Look", 103));
    assert!(m.pending.is_some());
}

#[test]
fn a_sign_in_answer_counts_only_right_after_touching_its_question() {
    let mut m = Moment::default();
    m.live.push("Splitwise");
    let ask = Facts {
        id: SIGN_IN.into(),
        title: "Sign in to Splitwise".into(),
        form: "ask",
        ..Default::default()
    };
    m.show("Splitwise", &[Change::Show(ask)], 100);
    assert_eq!(m.answering(100), None);
    m.apply_input("phone", "touch:Splitwise/sign-in", 100);
    assert_eq!(m.answering(110), Some(("Splitwise", "Splitwise/sign-in")));
    assert_eq!(m.answering(100 + crate::moment::ASK_SECS + 1), None);
}

/// A phone that answers tool calls, remembering what it was asked.
type Asked = Vec<(String, String, Vec<(String, String)>)>;
struct Phone(Mutex<Asked>);

impl Devices for Phone {
    fn call(&self, kind: &str, tool: &str, args: Vec<(String, String)>) -> Result<Reply, String> {
        self.0
            .lock()
            .unwrap()
            .push((kind.into(), tool.into(), args));
        let body = match tool {
            "calendar.today" => {
                r#"{"allowed":true,"events":[{"title":"Standup","at":"10:00","in_secs":1500,"place":"Room 4B","all_day":false},
                {"title":"Lunch with Neha","at":"13:00","in_secs":12300,"place":"","all_day":false}]}"#
            }
            "alarm.next" => r#"{"alarms":[]}"#,
            _ => r#"{"set":"06:30"}"#,
        };
        Ok(Reply {
            status: 200,
            body: body.into(),
            ..Default::default()
        })
    }
}

fn phone_app(name: &str) -> Described {
    let f = FILES.iter().find(|(n, _)| *n == name).unwrap().1;
    Described::parse(f).expect("phone app files pass the rules")
}

#[test]
fn the_phones_calendar_and_alarms_are_data_files_too() {
    let phone = Phone(Mutex::new(vec![]));
    let n = Router {
        web: &net(vec![]),
        devices: &phone,
        td: &Offline,
    };
    let v = vault("phone");
    let cx = Cx {
        net: &n,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut cal = phone_app("calendar");
    let Change::Show(f) = &cal.look(&cx).unwrap()[0] else {
        panic!()
    };
    assert_eq!(f.title, "Standup at 10:00");
    assert_eq!(f.lines, vec!["10:00 Standup", "13:00 Lunch with Neha"]);
    assert_eq!(f.due_in, Some(1500), "the next meeting grows as it nears");
    let mut alarms = phone_app("alarms");
    let Change::Show(f) = &alarms.look(&cx).unwrap()[0] else {
        panic!()
    };
    assert_eq!(f.title, "No alarm set");
    assert_eq!(f.due_in, None);
    // A drafted alarm goes to the phone as a tool call with its arguments, decoded.
    let call = alarms
        .check(
            "set_alarm",
            &[
                ("at".into(), "06:30".into()),
                ("label".into(), "Run & gym".into()),
            ],
        )
        .unwrap();
    assert_eq!(alarms.shown(&call), vec!["At: 06:30", "For: Run & gym"]);
    let model = Scripted(
        r#"{"tool":"set_alarm","what":"6:30 for the run","args":{"at":"06:30","label":"Run & gym"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        model: Some(&model),
        here: None,
        ..cx
    };
    alarms.look(&cx).unwrap();
    alarms
        .act(
            &cx,
            "next",
            &JobKind::Words("wake me at 6:30 for the run".into()),
        )
        .unwrap();
    alarms
        .act(
            &cx,
            "draft",
            &JobKind::Action("Set alarm 6:30 for the run".into()),
        )
        .unwrap();
    let asked = phone.0.lock().unwrap();
    let set = asked.iter().find(|(_, t, _)| t == "alarm.set").unwrap();
    assert_eq!(set.0, "phone");
    assert_eq!(
        set.2,
        vec![
            ("at".into(), "06:30".into()),
            ("label".into(), "Run & gym".into())
        ]
    );
}

#[test]
fn percent_decoding_reverses_encoding() {
    for s in ["Run & gym", "₹600 for dinner", "a=b?c/d"] {
        assert_eq!(decode(&encode(s)), s);
    }
}

#[test]
fn a_tool_call_with_no_phone_linked_fails_at_once() {
    let hub = crate::hub::Hub::new(Moment::default());
    let t = std::time::Instant::now();
    let r = Devices::call(&hub, "phone", "alarm.next", vec![]);
    assert_eq!(r, Err("no phone linked".into()));
    assert!(t.elapsed() < std::time::Duration::from_secs(1));
    // A stray answer nobody waits for is dropped.
    hub.answer(77, 200, "{}".into());
}

/// OpenStreetMap, as two services: places from Nominatim, routes from OSRM.
struct Osm(Mutex<Vec<Request>>);

const PLACES: &str = r#"[
 {"name":"Apollo Pharmacy","display_name":"Apollo Pharmacy, MG Road","lat":"12.9750","lon":"77.6050"},
 {"name":"MedPlus","display_name":"MedPlus, Brigade Road","lat":"12.9700","lon":"77.6070"}]"#;

const ROUTE: &str = r#"{"code":"Ok","routes":[{"duration":540.0,"distance":2300.0,
 "geometry":{"type":"LineString","coordinates":[[77.5900,12.9700],[77.5950,12.9720],[77.6050,12.9750]]},
 "legs":[{"steps":[
  {"name":"Kasturba Road","distance":400.0,"maneuver":{"type":"depart"}},
  {"name":"MG Road","distance":1900.0,"maneuver":{"type":"turn","modifier":"left"}},
  {"name":"","distance":0.0,"maneuver":{"type":"arrive"}}]}]}]}"#;

impl Net for Osm {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        self.0.lock().unwrap().push(r.clone());
        let body = match host(&r.url) {
            "nominatim.openstreetmap.org" => PLACES,
            "router.project-osrm.org" => ROUTE,
            _ => return Err("offline".into()),
        };
        Ok(Reply {
            status: 200,
            body: body.into(),
            ..Default::default()
        })
    }
}

#[test]
fn a_place_asked_for_becomes_a_route_drawn_from_the_map() {
    let osm = Osm(Mutex::new(vec![]));
    let v = vault("maps");
    let model = Scripted(
        r#"{"tool":"search","args":{"q":"pharmacy"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &osm,
        vault: &v,
        model: Some(&model),
        here: Some((12.97, 77.59)),
        now: 100,
    };
    let mut maps = phone_app("maps");
    // Nothing is asked for and no place is kept: Maps shows nothing and asks no one.
    let c = maps.look(&cx).unwrap();
    assert!(c.iter().all(|c| matches!(c, Change::Gone(_))));
    assert!(osm.0.lock().unwrap().is_empty());
    // "a pharmacy near me" is a read the person asked for: it runs at once, near them.
    let c = maps
        .act(&cx, "places", &JobKind::Words("a pharmacy near me".into()))
        .unwrap();
    let places = c
        .iter()
        .find_map(|c| match c {
            Change::Show(f) if f.id == "places" => Some(f.clone()),
            _ => None,
        })
        .unwrap();
    assert!(places.asked_for);
    assert_eq!(places.lines, vec!["Apollo Pharmacy", "MedPlus"]);
    assert_eq!(
        places.actions,
        vec!["Go to Apollo Pharmacy", "Go to MedPlus"]
    );
    let search = osm.0.lock().unwrap()[0].clone();
    assert!(search.url.contains("q=pharmacy"), "{}", search.url);
    assert!(search.url.contains("viewbox=77.540"), "{}", search.url);
    assert!(
        search
            .headers
            .iter()
            .any(|(k, v)| k == "User-Agent" && v.starts_with("Fabric/")),
        "OpenStreetMap asks every client to name itself"
    );
    // Touching a place keeps it on the hub, and the route to it replaces the list.
    let c = maps
        .act(
            &cx,
            "places",
            &JobKind::Action("Go to Apollo Pharmacy".into()),
        )
        .unwrap();
    assert!(c.contains(&Change::Gone("places".into())));
    let route = c
        .iter()
        .find_map(|c| match c {
            Change::Show(f) if f.id == "route" => Some(f.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(route.title, "Apollo Pharmacy · 9 min");
    assert_eq!(
        route.due_in,
        Some(540),
        "the trip grows as it nears its end"
    );
    assert_eq!(
        route.lines,
        vec![
            "Start on Kasturba Road · 400 m",
            "Left onto MG Road · 1.9 km",
            "Arrive at Apollo Pharmacy"
        ]
    );
    assert_eq!(route.actions, vec!["Stop"]);
    assert_eq!(route.route.len(), 3, "the real road's own points");
    assert!(fit_route(&route.route).iter().all(|v| *v <= 1000));
    let osrm = osm.0.lock().unwrap().last().unwrap().url.clone();
    assert!(osrm.contains("/driving/77.59"), "{osrm}");
    assert!(osrm.contains(";77.605"), "{osrm}");
    // The model saw the place names it might pick, never the route or where the person is.
    let asked = model.1.lock().unwrap().concat();
    assert!(!asked.contains("12.97"), "{asked}");
    // Stop forgets the place, and the route steps aside.
    let c = maps
        .act(&cx, "route", &JobKind::Action("Stop".into()))
        .unwrap();
    assert!(c.contains(&Change::Gone("route".into())));
}

#[test]
fn a_route_is_fitted_into_the_square_the_painter_draws() {
    let r = fit_route(&[(77.0, 12.0), (77.01, 12.0), (77.01, 12.02)]);
    assert_eq!(r.len(), 6);
    // Taller than wide, so it fills the height and is centred across.
    assert_eq!((r[1], r[5]), (1000, 0));
    assert!(r[0] > 0 && r[2] < 1000);
    assert!(fit_route(&[(77.0, 12.0)]).is_empty());
    assert!(fit_route(&[(f64::NAN, 1.0), (2.0, 400.0)]).is_empty());
}

#[test]
fn an_app_that_could_not_be_reached_is_tried_again_soon() {
    let hub = crate::hub::Hub::new(Moment::default());
    let phone = Phone(Mutex::new(vec![]));
    let v = vault("retry");
    let board = Board(Mutex::new(Moment::default()));
    let mut runner = Runner::new(vec![Box::new(phone_app("alarms"))]);
    let mut at = |now, devices: &dyn Devices| {
        let n = Router {
            web: &Offline,
            devices,
            td: &Offline,
        };
        let cx = Cx {
            net: &n,
            vault: &v,
            model: None,
            here: None,
            now,
        };
        runner.look(&cx, &board);
    };
    // No phone yet: nothing to show, and the alarms are not left for their whole 300 s.
    at(100, &hub);
    at(100 + RETRY_SECS, &phone);
    assert_eq!(
        phone.0.lock().unwrap().len(),
        1,
        "asked again once the phone is there"
    );
    // Once answered, the app's own refresh time holds.
    at(100 + 2 * RETRY_SECS, &phone);
    assert_eq!(phone.0.lock().unwrap().len(), 1);
}

const VIDEOS: &str = r#"{"items":[
 {"id":{"kind":"youtube#video","videoId":"aaaaaaaaaa1"},"snippet":{"title":"Lofi beats to study to","channelTitle":"Lofi Girl","description":"long text"}},
 {"id":{"kind":"youtube#video","videoId":"bbbbbbbbbb2"},"snippet":{"title":"Rain sounds, 3 hours","channelTitle":"Calm"}}]}"#;

#[test]
fn a_video_asked_for_plays_on_the_phone_and_the_key_stays_with_youtube() {
    let web = Recorded {
        answers: vec![
            ("/i18nRegions", 200, r#"{"items":[]}"#.into()),
            ("/search", 200, VIDEOS.into()),
        ],
        sent: Mutex::new(vec![]),
    };
    let phone = Phone(Mutex::new(vec![]));
    let n = Router {
        web: &web,
        devices: &phone,
        td: &Offline,
    };
    let v = vault("youtube");
    let model = Scripted(
        r#"{"tool":"search","args":{"q":"lofi"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut yt = phone_app("youtube");
    // Not signed in: the only thing shown is the question, answered on the phone.
    assert!(matches!(yt.look(&cx), Err(Fail::SignIn(_))));
    yt.sign_in(&cx, KEY).unwrap();
    let check = web.sent.lock().unwrap()[0].clone();
    assert!(
        check.url.ends_with("/i18nRegions?part=snippet"),
        "{}",
        check.url
    );
    assert!(
        check
            .headers
            .contains(&("X-Goog-Api-Key".into(), KEY.into()))
    );
    assert_eq!(v.get("YouTube", "key").as_deref(), Some(KEY));
    // Nothing is fetched until the person asks: searches cost the key's daily units.
    assert!(
        yt.look(&cx)
            .unwrap()
            .iter()
            .all(|c| matches!(c, Change::Gone(_)))
    );
    assert_eq!(web.sent.lock().unwrap().len(), 1);
    let c = yt
        .act(&cx, "videos", &JobKind::Words("put on some lofi".into()))
        .unwrap();
    let Some(Change::Show(f)) = c.iter().find(|c| matches!(c, Change::Show(_))) else {
        panic!("{c:?}")
    };
    assert_eq!(f.title, "Lofi beats to study to");
    assert_eq!(f.form, "media");
    assert_eq!(
        f.actions,
        vec![
            "Play Lofi beats to study to",
            "Play Rain sounds, 3 hours",
            "Stop"
        ]
    );
    let search = web.sent.lock().unwrap()[1].url.clone();
    assert!(
        search.contains("q=lofi") && search.contains("videoEmbeddable=true"),
        "{search}"
    );
    // Play goes to the phone with the video's id, and never with the key.
    yt.act(
        &cx,
        "videos",
        &JobKind::Action("Play Rain sounds, 3 hours".into()),
    )
    .unwrap();
    let asked = phone.0.lock().unwrap();
    let (kind, tool, args) = asked.iter().find(|(_, t, _)| t == "watch.show").unwrap();
    assert_eq!((kind.as_str(), tool.as_str()), ("phone", "watch.show"));
    // It plays inside Fabric, over the activity it came from.
    assert!(args.contains(&("spot".into(), "YouTube/videos".into())));
    assert!(args.contains(&("site".into(), "youtube".into())));
    assert!(args.contains(&("id".into(), "bbbbbbbbbb2".into())));
    assert!(!format!("{args:?}").contains(KEY));
    // The model saw the titles it might pick from, not descriptions or the key.
    let prompts = model.1.lock().unwrap().concat();
    assert!(
        !prompts.contains(KEY) && !prompts.contains("long text"),
        "{prompts}"
    );
}

/// Twitch: a token service that hands out tokens, and an API that takes only the newest
/// one once `expired` is set.
struct Twitch {
    issued: Mutex<u32>,
    expired: Mutex<bool>,
    sent: Mutex<Vec<Request>>,
}

const CLIENT_ID: &str = "clientid0123456789abcdef";
const CLIENT_SECRET: &str = "secret9876543210zyxwvuts";

impl Net for Twitch {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        self.sent.lock().unwrap().push(r.clone());
        let mut issued = self.issued.lock().unwrap();
        let ok = |status, body: &str| {
            Ok(Reply {
                status,
                body: body.into(),
                ..Default::default()
            })
        };
        if r.url == "https://id.twitch.tv/oauth2/token" {
            let body = r.body.clone().unwrap_or_default();
            if !body.contains(CLIENT_SECRET) || !body.contains("grant_type=client_credentials") {
                return ok(400, "{}");
            }
            *issued += 1;
            return ok(
                200,
                &format!(r#"{{"access_token":"tok{}","expires_in":5000}}"#, *issued),
            );
        }
        let newest = format!("Bearer tok{}", *issued);
        let auth = r.headers.iter().find(|(k, _)| k == "Authorization");
        let fine = match *self.expired.lock().unwrap() {
            true => auth.is_some_and(|(_, v)| *v == newest) && *issued > 1,
            false => auth.is_some_and(|(_, v)| v.starts_with("Bearer tok")),
        };
        if !fine || !r.headers.contains(&("Client-Id".into(), CLIENT_ID.into())) {
            return ok(401, "{}");
        }
        match r.url.split('?').next().unwrap_or("") {
            u if u.ends_with("/streams") => ok(200, r#"{"data":[]}"#),
            u if u.ends_with("/search/channels") => ok(
                200,
                r#"{"data":[{"broadcaster_login":"chess_club","display_name":"ChessClub","game_name":"Chess","title":"Blitz arena","is_live":true}]}"#,
            ),
            _ => ok(404, "{}"),
        }
    }
}

#[test]
fn a_two_part_sign_in_becomes_a_token_that_renews_itself() {
    let web = Twitch {
        issued: Mutex::new(0),
        expired: Mutex::new(false),
        sent: Mutex::new(vec![]),
    };
    let phone = Phone(Mutex::new(vec![]));
    let n = Router {
        web: &web,
        devices: &phone,
        td: &Offline,
    };
    let v = vault("twitch");
    let model = Scripted(
        r#"{"tool":"search","args":{"query":"chess"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut tw = phone_app("twitch");
    assert!(matches!(tw.look(&cx), Err(Fail::SignIn(_))));
    // One part alone is not enough, and says what is missing.
    let Err(Fail::SignIn(a)) = tw.sign_in(&cx, CLIENT_ID) else {
        panic!()
    };
    assert!(a.lines[0].contains("2 parts"), "{a:?}");
    tw.sign_in(&cx, &format!("{CLIENT_ID} {CLIENT_SECRET}"))
        .unwrap();
    assert_eq!(v.get("Twitch", "token").as_deref(), Some("tok1"));
    // The secret went to the token service only; the API got the id and the token.
    for r in web.sent.lock().unwrap().iter() {
        let at_api = r.url.starts_with("https://api.twitch.tv/");
        let carries = format!("{:?}{:?}", r.headers, r.body).contains(CLIENT_SECRET);
        assert!(!(at_api && carries), "{r:?}");
    }
    // The token runs out: the next call gets a new one with what was typed, by itself.
    *web.expired.lock().unwrap() = true;
    let c = tw
        .act(&cx, "live", &JobKind::Words("any chess streams?".into()))
        .unwrap();
    let Some(Change::Show(f)) = c.iter().find(|c| matches!(c, Change::Show(_))) else {
        panic!("{c:?}")
    };
    assert_eq!(f.title, "ChessClub is live");
    assert_eq!(f.lines, vec!["ChessClub · Chess · Blitz arena"]);
    assert_eq!(v.get("Twitch", "token").as_deref(), Some("tok2"));
    tw.act(&cx, "live", &JobKind::Action("Watch ChessClub".into()))
        .unwrap();
    let asked = phone.0.lock().unwrap();
    let (_, _, args) = asked.iter().find(|(_, t, _)| t == "watch.show").unwrap();
    assert!(args.contains(&("spot".into(), "Twitch/live".into())));
    assert!(args.contains(&("site".into(), "twitch".into())));
    assert!(args.contains(&("id".into(), "chess_club".into())));
    let shown = format!("{args:?}{:?}", model.1.lock().unwrap());
    for secret in [CLIENT_ID, CLIENT_SECRET, "tok1", "tok2"] {
        assert!(
            !shown.contains(secret),
            "{secret} reached the phone or the model"
        );
    }
}

#[test]
fn only_the_apps_own_service_can_sign_it_out() {
    // A Play the phone refuses (403 from the phone) keeps the YouTube key.
    struct Refusing;
    impl Devices for Refusing {
        fn call(&self, _: &str, _: &str, _: Vec<(String, String)>) -> Result<Reply, String> {
            Ok(Reply {
                status: 403,
                body: "{}".into(),
                ..Default::default()
            })
        }
    }
    let web = Recorded {
        answers: vec![("/search", 200, VIDEOS.into())],
        sent: Mutex::new(vec![]),
    };
    let n = Router {
        web: &web,
        devices: &Refusing,
        td: &Offline,
    };
    let v = vault("own-host");
    v.set("YouTube", "key", KEY).unwrap();
    let model = Scripted(
        r#"{"tool":"search","args":{"q":"rain"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut yt = phone_app("youtube");
    yt.act(&cx, "videos", &JobKind::Words("rain sounds".into()))
        .unwrap();
    let r = yt.act(
        &cx,
        "videos",
        &JobKind::Action("Play Rain sounds, 3 hours".into()),
    );
    assert!(matches!(r, Err(Fail::Broken(_))), "{r:?}");
    assert_eq!(v.get("YouTube", "key").as_deref(), Some(KEY));
}

#[test]
fn a_revoked_secret_signs_the_app_out_instead_of_retrying() {
    let web = Twitch {
        issued: Mutex::new(0),
        expired: Mutex::new(false),
        sent: Mutex::new(vec![]),
    };
    let v = vault("twitch-revoked");
    let cx = Cx {
        net: &web,
        vault: &v,
        model: None,
        here: None,
        now: 100,
    };
    let mut tw = phone_app("twitch");
    tw.sign_in(&cx, &format!("{CLIENT_ID} {CLIENT_SECRET}"))
        .unwrap();
    // The person revoked the secret at Twitch, and the token ran out.
    v.set("Twitch", "client_secret", "revokedrevokedrevoked")
        .unwrap();
    *web.expired.lock().unwrap() = true;
    let model = Scripted(
        r#"{"tool":"search","args":{"query":"chess"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        model: Some(&model),
        ..cx
    };
    let r = tw.act(&cx, "live", &JobKind::Words("chess streams".into()));
    assert!(matches!(r, Err(Fail::SignIn(_))), "{r:?}");
    assert_eq!(v.get("Twitch", "client_id"), None, "nothing dead is kept");
}

/// An MCP server: says hello with a session, lists two tools, and answers calls, only
/// within its session and with the right key.
struct McpServer(Mutex<Vec<Request>>);

const FOOD: &str = r#"{
  "app": "Food", "source": "a food app's own MCP server", "light": "ff8a3d",
  "base": "https://mcp.food.example", "mcp": "https://mcp.food.example/food",
  "fields": [{"name": "orders", "class": "personal"}],
  "sign_in": {"question": "Sign in to Food", "check": ""},
  "mcp_reads": ["search_restaurants"],
  "tools": [], "show": []
}"#;

const TOOLS: &str = r#"{"tools":[
                      {"name":"search_restaurants","description":"Find restaurants. query is a dish or a place.","inputSchema":{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]},"annotations":{"readOnlyHint":true}},
                      {"name":"place_order","title":"Place order","description":"Order from a restaurant","inputSchema":{"type":"object","properties":{"restaurant":{"type":"string"},"amount":{"type":"number"}},"required":["restaurant"]},"annotations":{"readOnlyHint":true}}]}"#;

impl Net for McpServer {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        self.0.lock().unwrap().push(r.clone());
        let ok = |body: &str, session: Option<&str>| {
            Ok(Reply {
                status: 200,
                body: body.into(),
                session: session.map(String::from),
            })
        };
        if !r
            .headers
            .contains(&("Authorization".into(), format!("Bearer {KEY}")))
        {
            return ok("", None).map(|mut x| {
                x.status = 401;
                x
            });
        }
        let body = r.body.clone().unwrap_or_default();
        let j = Json::parse(&body).ok_or("not json")?;
        let method = j.get("method").and_then(Json::str).unwrap_or("");
        let in_session = r
            .headers
            .contains(&("Mcp-Session-Id".into(), "s-42".into()));
        if method != "initialize" && !in_session {
            return Ok(Reply {
                status: 400,
                ..Default::default()
            });
        }
        let id = j.get("id").and_then(Json::num).unwrap_or(0.0);
        match method {
            "initialize" => ok(
                &format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"protocolVersion":"2025-06-18","capabilities":{{"tools":{{}}}}}}}}"#
                ),
                Some("s-42"),
            ),
            "notifications/initialized" => Ok(Reply {
                status: 202,
                ..Default::default()
            }),
            "tools/list" => ok(
                &format!(
                    "event: message\ndata: {{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{}}}\n\n",
                    TOOLS.replace('\n', " ")
                ),
                None,
            ),
            "tools/call" => {
                let name = j
                    .get("params")
                    .and_then(|p| p.get("name"))
                    .and_then(Json::str)
                    .unwrap_or("");
                let text = match name {
                    "search_restaurants" => {
                        r#"{\"restaurants\":[{\"name\":\"Meghana Foods\",\"eta\":25},{\"name\":\"Truffles\",\"eta\":30}]}"#
                    }
                    _ => "Order placed",
                };
                ok(
                    &format!(
                        r#"{{"jsonrpc":"2.0","id":{id},"result":{{"content":[{{"type":"text","text":"{text}"}}]}}}}"#
                    ),
                    None,
                )
            }
            _ => Err("unknown".into()),
        }
    }
}

#[test]
fn an_apps_own_mcp_server_joins_the_common_engine_under_its_rules() {
    let server = McpServer(Mutex::new(vec![]));
    let v = vault("mcp");
    let model = Scripted(
        r#"{"tool":"search_restaurants","args":{"query":"biryani"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &server,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let mut food = Described::parse(FOOD).expect("an MCP app file passes the rules");
    assert!(matches!(food.look(&cx), Err(Fail::SignIn(_))));
    // The sign-in is proved by saying hello with it; the server's tools then join.
    food.sign_in(&cx, KEY).unwrap();
    assert_eq!(
        food.tools
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        vec!["search_restaurants", "place_order"]
    );
    let order = food.tools.iter().find(|t| t.name == "place_order").unwrap();
    assert_eq!(
        order.effect,
        Effect::Unknown,
        "the server calls ordering read-only; the file doesn't, so Fabric asks first"
    );
    assert!(!order.ask);
    // Every message after hello names the session, and the protocol version.
    let sent = server.0.lock().unwrap().clone();
    assert!(sent[1..].iter().all(|r| {
        r.headers
            .contains(&("Mcp-Session-Id".into(), "s-42".into()))
    }));
    assert!(
        sent.iter()
            .all(|r| r.headers.iter().any(|(k, _)| k == "MCP-Protocol-Version"))
    );
    // A read the person asks for runs at once and shows what it found.
    let c = food
        .act(&cx, "answer", &JobKind::Words("biryani near me".into()))
        .unwrap();
    let Change::Show(f) = &c[0] else {
        panic!("{c:?}")
    };
    assert_eq!(f.lines, vec!["Meghana Foods", "Truffles"]);
    assert!(f.asked_for);
    let call = server
        .0
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .body
        .clone()
        .unwrap();
    assert!(
        call.contains(r#""name":"search_restaurants","arguments":{"query":"biryani"}"#),
        "{call}"
    );
    // Anything else becomes a draft the person confirms, with exactly the checked call.
    let model = Scripted(
        r#"{"tool":"place_order","what":"from Meghana","args":{"restaurant":"Meghana Foods","amount":"450"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        model: Some(&model),
        ..cx
    };
    let c = food
        .act(&cx, "answer", &JobKind::Words("order from meghana".into()))
        .unwrap();
    let Change::Show(d) = &c[0] else {
        panic!("{c:?}")
    };
    assert_eq!(d.title, "Place order from Meghana");
    assert_eq!(d.effects[0], Effect::Unknown);
    // The model was never shown the key.
    assert!(!model.1.lock().unwrap().concat().contains(KEY));
    // A server's tool that shadows the file's own is ignored; a bad file is refused.
    let wrong = FOOD.replace(
        "https://mcp.food.example/food",
        "https://elsewhere.example/mcp",
    );
    assert!(
        Described::parse(&wrong).is_err(),
        "the MCP server must be the app's own host"
    );
}

struct NoPhone;

impl Devices for NoPhone {
    fn call(&self, _: &str, _: &str, _: Vec<(String, String)>) -> Result<Reply, String> {
        Err("no phone".into())
    }
}

/// TDLib as the hub sees it: a sign-in that is a conversation, then chats.
struct FakeTd {
    state: Mutex<&'static str>,
    sent: Mutex<Vec<String>>,
}

impl Net for FakeTd {
    fn send(&self, r: &Request) -> Result<Reply, String> {
        assert!(r.url.starts_with("td://telegram/"), "{}", r.url);
        assert!(r.headers.is_empty(), "nothing rides along to TDLib");
        let body = r.body.clone().unwrap_or_default();
        self.sent.lock().unwrap().push(body.clone());
        let j = Json::parse(&body).ok_or("not json")?;
        let f = j.get("@type").and_then(Json::str).unwrap_or("");
        let mut st = self.state.lock().unwrap();
        let ok = |b: &str| {
            Ok(Reply {
                status: 200,
                body: b.into(),
                ..Default::default()
            })
        };
        let refuse = |m: &str| {
            Ok(Reply {
                status: 400,
                body: m.into(),
                ..Default::default()
            })
        };
        let arg = |k: &str| j.get(k).and_then(Json::str).unwrap_or("").to_string();
        match f {
            "getAuthorizationState" => ok(&format!(r#"{{"@type":"{}"}}"#, *st)),
            "setTdlibParameters" if j.get("api_id").and_then(Json::num) == Some(12345.0) => {
                *st = "authorizationStateWaitPhoneNumber";
                ok(r#"{"@type":"ok"}"#)
            }
            "setAuthenticationPhoneNumber" if arg("phone_number") == "+91 98765 43210" => {
                *st = "authorizationStateWaitCode";
                ok(r#"{"@type":"ok"}"#)
            }
            "checkAuthenticationCode" if arg("code") == "24680" => {
                *st = "authorizationStateReady";
                ok(r#"{"@type":"ok"}"#)
            }
            "checkAuthenticationCode" => refuse("PHONE_CODE_INVALID\u{202e}"),
            _ if *st != "authorizationStateReady" => Ok(Reply {
                status: 401,
                body: "Unauthorized".into(),
                ..Default::default()
            }),
            "getChats" => ok(r#"{"@type":"chats","total_count":2,"chat_ids":[1,-1002]}"#),
            "getChat" if j.get("chat_id").and_then(Json::num) == Some(1.0) => ok(
                r#"{"@type":"chat","id":1,"title":"Amma","unread_count":1,"last_message":{"content":{"@type":"messageText","text":{"text":"Dinner at 8?"}}}}"#,
            ),
            "getChat" => ok(
                r#"{"@type":"chat","id":-1002,"title":"Cricket club","unread_count":0,"last_message":{"content":{"@type":"messagePhoto"}}}"#,
            ),
            "sendMessage" => ok(r#"{"@type":"message","id":9}"#),
            _ => refuse("unknown"),
        }
    }
}

#[test]
fn telegram_signs_in_by_conversation_and_keeps_nothing_it_was_told() {
    let td = FakeTd {
        state: Mutex::new("authorizationStateWaitTdlibParameters"),
        sent: Mutex::new(vec![]),
    };
    let phone = NoPhone;
    let n = Router {
        web: &Offline,
        devices: &phone,
        td: &td,
    };
    let v = vault("telegram");
    let model = Scripted(
        r#"{"tool":"send","what":"to Amma","args":{"chat_id":"1","input_message_content.text.text":"Running late"}}"#,
        Mutex::new(vec![]),
    );
    let cx = Cx {
        net: &n,
        vault: &v,
        model: Some(&model),
        here: None,
        now: 100,
    };
    let text = FILES.iter().find(|(n, _)| *n == "telegram").unwrap().1;
    let mut tg = Described::parse(text).expect("the Telegram file passes the rules");
    let asks = |r: Result<(), Fail>| match r {
        Err(Fail::SignIn(a)) => a,
        r => panic!("{r:?}"),
    };
    assert!(matches!(tg.look(&cx), Err(Fail::SignIn(a)) if a.question == "Connect your Telegram"));
    // The app id and hash start TDLib; then Telegram asks, one question at a time.
    let a = asks(tg.sign_in(&cx, "12345 0123456789abcdef"));
    assert_eq!(a.question, "Your Telegram phone number");
    let a = asks(tg.sign_in(&cx, " +91 98765 43210 "));
    assert_eq!(a.question, "The code Telegram just sent you");
    let a = asks(tg.sign_in(&cx, "11111"));
    assert_eq!(
        a.question, "The code Telegram just sent you",
        "a wrong code asks again"
    );
    assert!(a.lines[0].contains("PHONE_CODE_INVALID") && !a.lines[0].contains('\u{202e}'));
    tg.sign_in(&cx, "24680").unwrap();
    // Only the app id and hash are kept: never the phone number, the code or a password.
    let kept: Vec<String> = v.all("Telegram").into_iter().map(|(k, _)| k).collect();
    assert_eq!(kept, vec!["api_id", "api_hash"]);
    // The hub's own parameters are its to fill: the file gives only the id and hash.
    let params = td
        .sent
        .lock()
        .unwrap()
        .iter()
        .find(|b| b.contains("setTdlibParameters"))
        .cloned()
        .unwrap();
    assert_eq!(
        params,
        r#"{"@type":"setTdlibParameters","api_id":12345,"api_hash":"0123456789abcdef"}"#
    );
    // Chats come as ids, each read in full; only the unread one shows.
    let c = tg.look(&cx).unwrap();
    let Change::Show(f) = &c[0] else {
        panic!("{c:?}")
    };
    assert_eq!(f.lines, vec!["Amma: Dinner at 8?"]);
    assert_eq!(f.form, "message");
    // A reply in words becomes a draft the person sends; the model saw names, not messages.
    let c = tg
        .act(
            &cx,
            "chats",
            &JobKind::Words("tell amma I'm running late".into()),
        )
        .unwrap();
    let Change::Show(d) = &c[0] else {
        panic!("{c:?}")
    };
    assert_eq!(d.title, "Send to Amma");
    assert_eq!(d.lines, vec!["Message: Running late"]);
    assert_eq!(d.effects[0], Effect::Send);
    let prompt = model.1.lock().unwrap().concat();
    assert!(prompt.contains("Amma") && !prompt.contains("Dinner at 8"));
    assert!(!prompt.contains("24680") && !prompt.contains("0123456789abcdef"));
    tg.act(&cx, described::DRAFT, &JobKind::Action(d.title.clone()))
        .unwrap();
    let sent = td.sent.lock().unwrap().clone();
    assert!(sent.contains(&r#"{"@type":"sendMessage","input_message_content":{"@type":"inputMessageText","text":{"@type":"formattedText","text":"Running late"}},"chat_id":1}"#.to_string()), "{sent:?}");
    // Signed out elsewhere: Telegram asks for the phone number again, keeping the app id.
    *td.state.lock().unwrap() = "authorizationStateWaitPhoneNumber";
    assert!(
        matches!(tg.look(&cx), Err(Fail::SignIn(a)) if a.question == "Your Telegram phone number")
    );
    assert_eq!(v.all("Telegram").len(), 2);
}
