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
        share: 0,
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

fn with(i: &Item, share: u8) -> Item {
    Item { share, ..i.clone() }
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
            "Order in time for Friday",
        ],
        &["Buy"],
        Some((50, 70)),
        0,
    );
    let ride = item(
        "ride",
        "trip",
        "Ride to the office",
        0x5aa9ff,
        &["KA 01 AB 4321 · Ravi · 4.9★", "Fare ₹312, paid by UPI"],
        &["Share trip", "Call"],
        Some((120, 140)),
        1,
    );
    let reel = item(
        "reel",
        "media",
        "10K pacing",
        0xffcf5a,
        &["Run Club · 0:25 of 0:48"],
        &["Play"],
        None,
        2,
    );
    let standup = item(
        "standup",
        "agenda",
        "Standup at 10:00",
        0x9b7bff,
        &[
            "Pricing page is live on staging.",
            "Still waiting on legal for the vendor terms.",
            "Locking the Q4 date with Arun today.",
        ],
        &["Read my update"],
        Some((580, 600)),
        2,
    );
    let music = item(
        "music",
        "audio",
        "Morning run mix",
        0x5affc8,
        &["Track 4 · in your earbuds"],
        &[],
        None,
        3,
    );
    let feed = item(
        "feed",
        "social",
        "Run Club",
        0xff7ab8,
        &[
            "Neha ran 10K in 48 min",
            "Arjun shared a new route",
            "Dev: who's in for Sunday?",
        ],
        &["Open"],
        None,
        3,
    );
    let mut ordered = item(
        "shoe",
        "product",
        "Ordered: Feather Run 3",
        0xff9a5a,
        &["Arrives Friday, 6 to 8 pm"],
        &["Undo"],
        None,
        3,
    );
    ordered.deadline_in = None;
    let mut arriving = item(
        "ride",
        "trip",
        "Arriving at Gate 2",
        0x5aa9ff,
        &[
            "KA 01 AB 4321 · Ravi",
            "Walk 2 min to Room 4B after drop-off",
        ],
        &[],
        Some((30, 40)),
        0,
    );
    arriving.depth = 0;
    let screens = [
        (
            "a",
            Screen {
                leader: with(&shoe, 34),
                rest: vec![
                    with(&ride, 28),
                    with(&standup, 18),
                    with(&reel, 12),
                    with(&music, 8),
                ],
                held: 0,
                cause: "you're choosing shoes".into(),
            },
        ),
        (
            "b",
            Screen {
                leader: with(&reel, 44),
                rest: vec![
                    with(&ride, 24),
                    with(&standup, 14),
                    with(&ordered, 9),
                    with(&music, 9),
                ],
                held: 0,
                cause: "you touched 10k pacing on your phone".into(),
            },
        ),
        (
            "c",
            Screen {
                leader: with(&arriving, 52),
                rest: vec![
                    with(&standup, 16),
                    with(&feed, 16),
                    with(&reel, 8),
                    with(&music, 8),
                ],
                held: 0,
                cause: "arriving at gate 2".into(),
            },
        ),
    ];
    let (w, h, s) = (360, 760, 3);
    for (name, scr) in &screens {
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
