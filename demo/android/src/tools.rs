//! What the phone itself offers the hub, as tools: today's calendar, the next alarm,
//! setting an alarm and adding an event. The hub calls them like any app's tools (from
//! `demo/hub/apps/phone-*.json`); the phone only answers, it decides nothing.
//!
//! Adding an event opens the phone's own calendar with it filled in, so the person saves it
//! there. Reading the calendar needs the person's permission, asked for once.

use crate::jni::{JObject, Jni, boolean, int, long, obj};
use std::time::{SystemTime, UNIX_EPOCH};

const READ_CALENDAR: &str = "android.permission.READ_CALENDAR";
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

/// Whether the person allowed reading the calendar; asks once if not.
fn allowed(j: &Jni, permission: &str) -> Result<bool, String> {
    let p = j.string(permission)?;
    let sig = "(Ljava/lang/String;)I";
    if j.call_int(j.activity, "checkSelfPermission", sig, &[obj(p)])? == 0 {
        return Ok(true);
    }
    let all = j.strings(&[permission])?;
    j.call_void(
        j.activity,
        "requestPermissions",
        "([Ljava/lang/String;I)V",
        &[obj(all), int(1)],
    )?;
    Ok(false)
}

fn today(j: &Jni) -> Result<String, String> {
    if !allowed(j, READ_CALENDAR)? {
        return Ok("{\"allowed\":false,\"events\":[]}".into());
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
    let mut events = vec![];
    while events.len() < 8 && j.call_bool(c, "moveToNext", "()Z", &[])? {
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
    j.call_void(c, "close", "()V", &[])?;
    Ok(format!(
        "{{\"allowed\":true,\"events\":[{}]}}",
        events.join(",")
    ))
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
    let k = j.string("android.intent.extra.alarm.SKIP_UI")?;
    j.call(
        i,
        "putExtra",
        "(Ljava/lang/String;Z)Landroid/content/Intent;",
        &[obj(k), boolean(true)],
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
    }
}
