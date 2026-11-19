//! Draw sample phone screens to PPM files (developer preview): cargo run -p fabric-render --example preview OUTDIR
use fabric_link::{Item, Screen};
use fabric_render::{canvas::Canvas, draw_at, prompt_at};
use std::io::Write;

#[allow(clippy::too_many_arguments)]
fn item(
    id: &str,
    form: &str,
    title: &str,
    light: u32,
    lines: &[&str],
    actions: &[&str],
    due: Option<(u32, u32)>,
    depth: u8,
) -> Item {
    Item {
        id: id.into(),
        form: form.into(),
        title: title.into(),
        light,
        lines: lines.iter().map(|s| s.to_string()).collect(),
        actions: actions.iter().map(|s| s.to_string()).collect(),
        deadline_in: due.map(|d| d.0),
        window: due.map_or(0, |d| d.1),
        depth,
        leads_on: String::new(),
    }
}

fn save(cv: &Canvas, path: &str) {
    let mut f = std::fs::File::create(path).unwrap();
    write!(f, "P6\n{} {}\n255\n", cv.w, cv.h).unwrap();
    let bytes: Vec<u8> = cv
        .px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    f.write_all(&bytes).unwrap();
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or(".".into());
    let shoe = item(
        "shoe",
        "product",
        "Feather Run 3",
        0xff9a5a,
        &[
            "₹8,999 · 212 g, 40 g lighter than yours · 4.6★",
            "10 min left to order for Friday",
        ],
        &["Buy"],
        Some((540, 600)),
        0,
    );
    let ride = item(
        "ride",
        "trip",
        "Ride to the office",
        0x5aa9ff,
        &["KA 01 AB 4321 · Ravi", "Fare ₹312"],
        &["Share trip", "Call"],
        Some((780, 840)),
        1,
    );
    let reel = item(
        "reel",
        "media",
        "10K pacing",
        0xffcf5a,
        &["Reel paused at 0:25"],
        &["Play"],
        None,
        1,
    );
    let standup = item(
        "standup",
        "agenda",
        "Standup at 10:00",
        0x9b7bff,
        &["Your three points are ready"],
        &["Read my update"],
        Some((1320, 1380)),
        2,
    );
    let music = item(
        "music",
        "audio",
        "Morning run mix",
        0x5affc8,
        &["Playing in earbuds"],
        &[],
        None,
        3,
    );
    let weather = item(
        "weather",
        "info",
        "Weather at the office",
        0x7fd4ff,
        &["24° · clear"],
        &[],
        None,
        3,
    );
    let arun = item(
        "arun",
        "message",
        "Arun: move the review?",
        0x9b7bff,
        &["Suggested reply: Yes"],
        &["Yes", "Suggest a time"],
        None,
        2,
    );
    let a = Screen {
        leader: shoe.clone(),
        rest: vec![
            ride.clone(),
            reel.clone(),
            standup.clone(),
            arun.clone(),
            music.clone(),
            weather.clone(),
        ],
        held: 1,
        cause: "14 min to the office".into(),
    };
    let mut reel0 = reel.clone();
    reel0.depth = 0;
    let mut shoe2 = shoe.clone();
    shoe2.depth = 1;
    let b = Screen {
        leader: reel0,
        rest: vec![shoe2, ride.clone(), standup.clone(), music.clone()],
        held: 0,
        cause: "you touched the reel".into(),
    };
    let mut st = standup.clone();
    st.depth = 0;
    st.lines = vec![
        "Pricing page is live on staging.".into(),
        "Still waiting on legal for the vendor terms.".into(),
        "Today I'm locking the Q4 date with Arun, now at 3 pm.".into(),
    ];
    let c = Screen {
        leader: st,
        rest: vec![ride, shoe, music],
        held: 2,
        cause: "you asked: read my update".into(),
    };
    let (w, h, s) = (360, 760, 3);
    for (name, scr) in [("a", &a), ("b", &b), ("c", &c)] {
        let mut cv = Canvas::new(w * s, h * s);
        draw_at(&mut cv, "phone", s, scr, "");
        save(&cv, &format!("{out}/{name}.ppm"));
    }
    let mut cv = Canvas::new(w * s, h * s);
    prompt_at(
        &mut cv,
        s,
        &[
            "Pair this phone with your hub".into(),
            "On the hub's computer run: fabric-keys invite KEYS phone".into(),
        ],
        "",
    );
    save(&cv, &format!("{out}/p.ppm"));
}
