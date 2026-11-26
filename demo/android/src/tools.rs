//! What the phone itself offers the hub, as tools: today's calendar, the next alarm,
//! setting an alarm and adding an event. The hub calls them like any app's tools (from
//! `demo/hub/apps/phone-*.json`); the phone only answers, it decides nothing.
//!
//! Adding an event opens the phone's own calendar with it filled in, so the person saves it
//! there; setting an alarm opens the Clock app with it filled in. Reading the calendar and
//! the location needs the person's permission, asked for once on the main thread when the
//! app opens (`ask`); the tools here only check it.

use crate::jni::{JObject, Jni, boolean, int, long, obj};
use std::time::{SystemTime, UNIX_EPOCH};

const READ_CALENDAR: &str = "android.permission.READ_CALENDAR";
const FINE_LOCATION: &str = "android.permission.ACCESS_FINE_LOCATION";
const COARSE_LOCATION: &str = "android.permission.ACCESS_COARSE_LOCATION";
/// What `ask` asks for.
pub const ASKED: [&str; 3] = [READ_CALENDAR, FINE_LOCATION, COARSE_LOCATION];
/// Events read at most, so one day never fills the hub's screen or Java's reference table.
const MAX_EVENTS: usize = 8;
const MAX_ROWS: usize = 64;
const NEW_TASK: i32 = 0x1000_0000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// JSON text, escaped.
pub fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            c if c.is_control() => o.push(' '),
            c => o.push(c),
        }
    }
    o + "\""
}

/// The local wall-clock time of `ms`, given the zone's offset then.
pub fn clock(ms: i64, offset_ms: i64) -> String {
    let mins = ((ms + offset_ms) / 60_000).rem_euclid(24 * 60);
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// The next time the clock shows `h:m`, from `now` (both local), in ms.
pub fn next_at(now_ms: i64, offset_ms: i64, h: i64, m: i64) -> i64 {
    let day = 86_400_000;
    let local = now_ms + offset_ms;
    let start = local - local.rem_euclid(day);
    let mut t = start + (h * 60 + m) * 60_000;
    if t <= local {
        t += day;
    }
    t - offset_ms
}

fn arg<'a>(args: &'a [(String, String)], k: &str) -> Option<&'a str> {
    args.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// One call from the hub: its HTTP-like status and a JSON body.
pub fn call(j: &Jni, tool: &str, args: &[(String, String)]) -> (u16, String) {
    let r = j.frame(|j| match tool {
        "calendar.today" => today(j),
        "calendar.add" => add_event(j, args),
        "alarm.next" => next_alarm(j),
        "alarm.set" => set_alarm(j, args),
        "location.here" => here(j),
        "watch.open" => watch(j, args),
        "watch.show" => show(args),
        "watch.stop" => {
            crate::player::stop();
            Ok("{\"stopped\":true}".into())
        }
        _ => Err("no such tool".into()),
    });
    match r {
        Ok(body) => (200, body),
        Err(e) if e == "no such tool" => (404, "{}".into()),
        Err(e) => (500, format!("{{\"error\":{}}}", q(&e))),
    }
}

fn offset(j: &Jni, at: i64) -> Result<i64, String> {
    let tz = j.call_static(
        "java/util/TimeZone",
        "getDefault",
        "()Ljava/util/TimeZone;",
        &[],
    )?;
    Ok(j.call_int(tz, "getOffset", "(J)I", &[long(at)])? as i64)
}

/// Whether the person allowed `permission`.
fn allowed(j: &Jni, permission: &str) -> Result<bool, String> {
    let p = j.string(permission)?;
    let sig = "(Ljava/lang/String;)I";
    let ok = j.call_int(j.activity, "checkSelfPermission", sig, &[obj(p)])? == 0;
    j.drop(p);
    Ok(ok)
}

/// Ask once for what the tools need and is not yet allowed. Android shows its own prompt;
/// this must run on the main thread (NativeActivity's `onCreate`).
pub fn ask(j: &Jni) -> Result<(), String> {
    let mut missing = vec![];
    for p in ASKED {
        if !allowed(j, p)? {
            missing.push(p);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let all = j.strings(&missing)?;
    j.call_void(
        j.activity,
        "requestPermissions",
        "([Ljava/lang/String;I)V",
        &[obj(all), int(1)],
    )
}

/// What the screen says when the person has not allowed something.
fn not_allowed(what: &str) -> String {
    format!(
        "{{\"allowed\":false,\"events\":[],\"note\":{}}}",
        q(&format!(
            "Allow Fabric to read your {what} in the phone's settings"
        ))
    )
}

fn today(j: &Jni) -> Result<String, String> {
    if !allowed(j, READ_CALENDAR)? {
        return Ok(not_allowed("calendar"));
    }
    let now = now_ms();
    let off = offset(j, now)?;
    let cr = j.call(
        j.activity,
        "getContentResolver",
        "()Landroid/content/ContentResolver;",
        &[],
    )?;
    let base = j.static_field(
        "android/provider/CalendarContract$Instances",
        "CONTENT_URI",
        "Landroid/net/Uri;",
    )?;
    let b = j.call(base, "buildUpon", "()Landroid/net/Uri$Builder;", &[])?;
    let append = "(Landroid/net/Uri$Builder;J)Landroid/net/Uri$Builder;";
    j.call_static(
        "android/content/ContentUris",
        "appendId",
        append,
        &[obj(b), long(now)],
    )?;
    let end = now + 86_400_000;
    j.call_static(
        "android/content/ContentUris",
        "appendId",
        append,
        &[obj(b), long(end)],
    )?;
    let uri = j.call(b, "build", "()Landroid/net/Uri;", &[])?;
    let proj = j.strings(&["title", "begin", "eventLocation", "allDay"])?;
    let order = j.string("begin ASC")?;
    let sig = "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;\
               Ljava/lang/String;)Landroid/database/Cursor;";
    let none: JObject = std::ptr::null_mut();
    let c = j.call(
        cr,
        "query",
        sig,
        &[obj(uri), obj(proj), obj(none), obj(none), obj(order)],
    )?;
    if c.is_null() {
        return Ok("{\"allowed\":true,\"events\":[]}".into());
    }
    // The cursor is closed whatever happens while reading it.
    let events = read_events(j, c, now, off);
    let closed = j.call_void(c, "close", "()V", &[]);
    let events = events?;
    closed?;
    Ok(format!(
        "{{\"allowed\":true,\"events\":[{}]}}",
        events.join(",")
    ))
}

fn read_events(j: &Jni, c: JObject, now: i64, off: i64) -> Result<Vec<String>, String> {
    let mut events = vec![];
    let mut rows = 0;
    while events.len() < MAX_EVENTS
        && rows < MAX_ROWS
        && j.call_bool(c, "moveToNext", "()Z", &[])?
    {
        rows += 1;
        let s = j.call(c, "getString", "(I)Ljava/lang/String;", &[int(0)])?;
        let title = j.text(s);
        j.drop(s);
        let begin = j.call_long(c, "getLong", "(I)J", &[int(1)])?;
        let s = j.call(c, "getString", "(I)Ljava/lang/String;", &[int(2)])?;
        let place = j.text(s);
        j.drop(s);
        let all_day = j.call_int(c, "getInt", "(I)I", &[int(3)])? != 0;
        if begin + 60_000 < now && !all_day {
            continue;
        }
        let at = if all_day {
            "today".to_string()
        } else {
            clock(begin, off)
        };
        events.push(format!(
            "{{\"title\":{},\"at\":{},\"in_secs\":{},\"place\":{},\"all_day\":{all_day}}}",
            q(&title),
            q(&at),
            ((begin - now) / 1000).max(0),
            q(&place),
        ));
    }
    Ok(events)
}

fn next_alarm(j: &Jni) -> Result<String, String> {
    let name = j.string("alarm")?;
    let am = j.call(
        j.activity,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[obj(name)],
    )?;
    let info = j.call(
        am,
        "getNextAlarmClock",
        "()Landroid/app/AlarmManager$AlarmClockInfo;",
        &[],
    )?;
    if info.is_null() {
        return Ok("{\"alarms\":[]}".into());
    }
    let at = j.call_long(info, "getTriggerTime", "()J", &[])?;
    let now = now_ms();
    Ok(format!(
        "{{\"alarms\":[{{\"at\":{},\"in_secs\":{}}}]}}",
        q(&clock(at, offset(j, at)?)),
        ((at - now) / 1000).max(0)
    ))
}

/// The phone's last known place, from whichever provider knows one (no new fix is asked
/// for, so this never waits or wakes the GPS).
fn here(j: &Jni) -> Result<String, String> {
    if !allowed(j, FINE_LOCATION)? && !allowed(j, COARSE_LOCATION)? {
        return Ok("{\"allowed\":false}".into());
    }
    let name = j.string("location")?;
    let lm = j.call(
        j.activity,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[obj(name)],
    )?;
    let now = now_ms();
    let mut best: Option<(i64, f64, f64)> = None;
    for provider in ["fused", "gps", "network"] {
        let p = j.string(provider)?;
        // A provider this phone lacks throws; that is only "not known here".
        let at = j.call(
            lm,
            "getLastKnownLocation",
            "(Ljava/lang/String;)Landroid/location/Location;",
            &[obj(p)],
        );
        j.drop(p);
        let Ok(at) = at else { continue };
        if at.is_null() {
            continue;
        }
        let when = j.call_long(at, "getTime", "()J", &[])?;
        let lat = j.call_double(at, "getLatitude", "()D", &[])?;
        let lon = j.call_double(at, "getLongitude", "()D", &[])?;
        j.drop(at);
        if best.is_none_or(|(w, _, _)| when > w) {
            best = Some((when, lat, lon));
        }
    }
    Ok(match best {
        Some((when, lat, lon)) => format!(
            "{{\"lat\":{lat:.6},\"lon\":{lon:.6},\"age_secs\":{}}}",
            ((now - when) / 1000).max(0)
        ),
        None => "{}".into(),
    })
}

/// Where a video or stream plays, built here from its id alone, so a call can only ever open
/// a video page of a site this list names (never an address the hub or a model chose).
pub fn watch_url(site: &str, id: &str) -> Option<String> {
    let ok = |n: std::ops::RangeInclusive<usize>, extra: &str| {
        n.contains(&id.len())
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    match site {
        "youtube" if ok(11..=11, "-_") => Some(format!("https://www.youtube.com/watch?v={id}")),
        "twitch" if ok(1..=25, "_") => Some(format!("https://www.twitch.tv/{id}")),
        _ => None,
    }
}

/// Play a video or stream inside Fabric's screen, over the activity `spot` (see `player`).
fn show(args: &[(String, String)]) -> Result<String, String> {
    let (site, id) = (
        arg(args, "site").unwrap_or(""),
        arg(args, "id").unwrap_or(""),
    );
    let page = crate::player::page(site, id).ok_or("not a video this phone plays")?;
    let spot = arg(args, "spot")
        .filter(|s| !s.is_empty() && s.len() < 80)
        .ok_or("no spot")?;
    crate::player::want(spot, page);
    Ok("{\"playing\":true}".into())
}

/// Play a video or stream in its own app (or the browser), which the person returns from.
fn watch(j: &Jni, args: &[(String, String)]) -> Result<String, String> {
    let url = watch_url(
        arg(args, "site").unwrap_or(""),
        arg(args, "id").unwrap_or(""),
    )
    .ok_or("not a video this phone opens")?;
    let i = intent(j, "android.intent.action.VIEW")?;
    let u = j.string(&url)?;
    let uri = j.call_static(
        "android/net/Uri",
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[obj(u)],
    )?;
    j.call(
        i,
        "setData",
        "(Landroid/net/Uri;)Landroid/content/Intent;",
        &[obj(uri)],
    )?;
    start(j, i)?;
    Ok("{\"opened\":true}".into())
}

fn intent(j: &Jni, action: &str) -> Result<JObject, String> {
    let a = j.string(action)?;
    j.make("android/content/Intent", "(Ljava/lang/String;)V", &[obj(a)])
}

fn put_str(j: &Jni, i: JObject, k: &str, v: &str) -> Result<(), String> {
    let (k, v) = (j.string(k)?, j.string(v)?);
    let sig = "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;";
    j.call(i, "putExtra", sig, &[obj(k), obj(v)]).map(|_| ())
}

fn start(j: &Jni, i: JObject) -> Result<(), String> {
    j.call(
        i,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[int(NEW_TASK)],
    )?;
    j.call_void(
        j.activity,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[obj(i)],
    )
}

/// "07:30" as hours and minutes.
pub fn hm(s: &str) -> Option<(i64, i64)> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

fn set_alarm(j: &Jni, args: &[(String, String)]) -> Result<String, String> {
    let (h, m) = arg(args, "at")
        .and_then(hm)
        .ok_or("say a time like 07:30")?;
    let i = intent(j, "android.intent.action.SET_ALARM")?;
    let int_sig = "(Ljava/lang/String;I)Landroid/content/Intent;";
    for (k, v) in [
        ("android.intent.extra.alarm.HOUR", h),
        ("android.intent.extra.alarm.MINUTES", m),
    ] {
        let k = j.string(k)?;
        j.call(i, "putExtra", int_sig, &[obj(k), int(v as i32)])?;
    }
    if let Some(label) = arg(args, "label") {
        put_str(j, i, "android.intent.extra.alarm.MESSAGE", label)?;
    }
    // The Clock app shows the alarm, so the person sees it and confirms it there.
    let k = j.string("android.intent.extra.alarm.SKIP_UI")?;
    j.call(
        i,
        "putExtra",
        "(Ljava/lang/String;Z)Landroid/content/Intent;",
        &[obj(k), boolean(false)],
    )?;
    start(j, i)?;
    Ok(format!("{{\"set\":{}}}", q(&format!("{h:02}:{m:02}"))))
}

fn add_event(j: &Jni, args: &[(String, String)]) -> Result<String, String> {
    let title = arg(args, "title").ok_or("no title")?;
    let (h, m) = arg(args, "at")
        .and_then(hm)
        .ok_or("say a time like 15:00")?;
    let now = now_ms();
    let begin = next_at(now, offset(j, now)?, h, m);
    let i = intent(j, "android.intent.action.INSERT")?;
    let uri = j.static_field(
        "android/provider/CalendarContract$Events",
        "CONTENT_URI",
        "Landroid/net/Uri;",
    )?;
    j.call(
        i,
        "setData",
        "(Landroid/net/Uri;)Landroid/content/Intent;",
        &[obj(uri)],
    )?;
    put_str(j, i, "title", title)?;
    let long_sig = "(Ljava/lang/String;J)Landroid/content/Intent;";
    for (k, v) in [("beginTime", begin), ("endTime", begin + 3_600_000)] {
        let k = j.string(k)?;
        j.call(i, "putExtra", long_sig, &[obj(k), long(v)])?;
    }
    start(j, i)?;
    Ok("{\"opened\":true}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_in_the_phones_own_zone() {
        let ist = 19_800_000; // +05:30
        assert_eq!(clock(0, ist), "05:30");
        assert_eq!(clock(18 * 3_600_000 + 45 * 60_000, ist), "00:15");
        assert_eq!(hm("7:05"), Some((7, 5)));
        assert_eq!(hm("25:00"), None);
        // At 05:30 local, 07:00 is 90 minutes away; 05:00 is tomorrow.
        assert_eq!(next_at(0, ist, 7, 0), 90 * 60_000);
        assert_eq!(next_at(0, ist, 5, 0), 86_400_000 - 30 * 60_000);
        assert_eq!(q("a\"b\n"), "\"a\\\"b \"");
        assert_eq!(
            watch_url("youtube", "dQw4w9WgXcQ").as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(watch_url("youtube", "a/../evil.c"), None);
        assert_eq!(watch_url("youtube", "short"), None);
        assert_eq!(
            watch_url("twitch", "some_streamer").as_deref(),
            Some("https://www.twitch.tv/some_streamer")
        );
        assert_eq!(watch_url("twitch", "x?y=1"), None);
        assert_eq!(watch_url("file", "dQw4w9WgXcQ"), None);
        assert!(not_allowed("calendar").contains("\"note\":\"Allow Fabric"));
    }
}
