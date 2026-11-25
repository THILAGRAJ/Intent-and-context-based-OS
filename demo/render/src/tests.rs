use super::*;
use canvas::Canvas;
use fabric_link::{Item, Role, Screen};
use shape::Shape;

fn screen() -> Screen {
    Screen {
        leader: Item {
            id: "shoe".into(),
            title: "Feather Run 3".into(),
            lines: vec!["₹8,999 · 212 g, 40 g lighter than yours · 4.6★".into()],
            actions: vec!["Buy".into()],
            light: 0xff9a5a,
            deadline_in: Some(300),
            window: 600,
            share: 50,
            ..Item::default()
        },
        rest: vec![
            Item {
                id: "ride".into(),
                title: "Ride to the office".into(),
                deadline_in: Some(840),
                depth: 1,
                share: 30,
                ..Item::default()
            },
            Item {
                id: "reel".into(),
                title: "10K pacing".into(),
                depth: 2,
                share: 20,
                leads_on: "tv".into(),
                ..Item::default()
            },
        ],
        held: 1,
        cause: "14 min to the office".into(),
    }
}

#[test]
fn font_has_ascii_and_symbols() {
    for s in [
        font::Size::Small,
        font::Size::Body,
        font::Size::Title,
        font::Size::Huge,
        font::Size::Lead,
    ] {
        assert_eq!(
            font::face_at(s, 3).px,
            3 * font::face(s).px,
            "each scale holds every size"
        );
        let f = font::face(s);
        assert!(f.width("A") > 0 && f.width("₹★…") > 0);
        assert!(
            f.fit("a very long title that will not fit", 60)
                .ends_with('…')
        );
        assert!(f.wrap("one two three four five six", 80).len() > 1);
    }
}

#[test]
fn every_kind_draws_and_gives_touch_regions() {
    for kind in ["phone", "watch", "tv", "tablet", "laptop"] {
        let (w, h) = logical_size(kind);
        let mut cv = Canvas::new(w, h);
        let hits = draw(&mut cv, kind, &screen(), "");
        assert!(!hits.is_empty(), "{kind}");
        assert!(
            cv.px.iter().any(|&p| p == FG || p > 0xd0d0d0),
            "{kind}: text drawn"
        );
        assert!(hits.iter().any(|h| h.input == "touch:shoe"), "{kind}");
    }
}

#[test]
fn rest_items_and_actions_are_touchable_on_the_phone() {
    let mut cv = Canvas::new(390, 780);
    let hits = draw(&mut cv, "phone", &screen(), "");
    assert!(hits.iter().any(|h| h.input == "touch:ride"));
    assert!(hits.iter().any(|h| h.input == "act:shoe:Buy"));
    let reel = hits.iter().find(|h| h.input == "touch:reel").unwrap();
    assert!(reel.contains(reel.x + 1, reel.y + 1));
}

#[test]
fn deadline_bar_drains() {
    let amber = |left| {
        let mut s = screen();
        s.leader.deadline_in = Some(left);
        let mut cv = Canvas::new(390, 780);
        draw(&mut cv, "phone", &s, "");
        cv.px.iter().filter(|&&p| p == AMBER).count()
    };
    assert!(amber(540) > amber(60));
}

#[test]
fn watch_is_round() {
    let mut cv = Canvas::new(240, 240);
    draw(&mut cv, "watch", &screen(), "");
    assert_eq!(cv.get(0, 0), 0);
    assert_ne!(cv.get(120, 120), 0);
}

#[test]
fn blur_and_fade_keep_size_and_mix() {
    let mut a = Canvas::new(40, 20);
    a.fill_rect(0, 0, 20, 20, 0xffffff, 255);
    let before = a.get(19, 10);
    a.blur(3);
    assert!(a.get(19, 10) < before && a.get(21, 10) > 0);
    let b = Canvas::new(40, 20);
    a.fade_to(&b, 255);
    assert!(a.px.iter().all(|&p| p == 0));
}

#[test]
fn deeper_items_sit_further_back() {
    // On the laptop the panes narrow with depth; the phone shows depth by size and light.
    let mut cv = Canvas::new(1100, 690);
    let hits = draw(&mut cv, "laptop", &screen(), "");
    let w = |id: &str| {
        hits.iter()
            .find(|h| h.input == format!("touch:{id}"))
            .unwrap()
            .w
    };
    assert!(w("reel") < w("ride"), "depth 2 is narrower than depth 1");
}

#[test]
fn laptop_puts_the_rest_beside_the_leader() {
    let mut cv = Canvas::new(1100, 690);
    let hits = draw(&mut cv, "laptop", &screen(), "");
    let at = |id: &str| {
        hits.iter()
            .find(|h| h.input == format!("touch:{id}"))
            .unwrap()
            .x
    };
    assert!(at("ride") > 550 && at("shoe") < 200);
}

#[test]
fn the_leader_pane_is_lit_by_its_task() {
    let red_near_leader = |light: u32| {
        let mut s = screen();
        s.leader.light = light;
        let mut cv = Canvas::new(390, 780);
        draw(&mut cv, "phone", &s, "");
        let (r, _, _) = canvas::rgb(cv.get(60, 200));
        r
    };
    assert!(red_near_leader(0xff2020) > red_near_leader(0x2020ff));
}

#[test]
fn setup_prompt_wraps_instead_of_cutting() {
    let (w, h) = crate::logical_size("phone");
    let mut cv = Canvas::new(w, h);
    let long = "On the hub's computer run: fabric-keys invite KEYS phone".to_string();
    let hits = crate::prompt(
        &mut cv,
        &["Pair this phone with your hub".into(), long.clone()],
        "",
    );
    assert_eq!(hits.len(), 1, "only the Ask bar is tappable");
    let f = crate::font::face(crate::font::Size::Body);
    let parts = f.wrap(&long, w - 2 * (w / 14).max(16));
    assert!(
        parts.len() > 1,
        "the phone is narrow enough to need wrapping"
    );
    assert_eq!(parts.join(" "), long, "no words are lost");
}

/// The cab-ride moment with a form on each task, as the hub sends it.
fn shaped() -> Screen {
    let mut s = screen();
    s.leader.form = "product".into();
    s.rest[0].form = "trip".into();
    s.rest[0].actions = vec!["Share trip".into(), "Call".into()];
    // The pieces the hub gives a ride: its route among them.
    s.rest[0].pieces = ["time", "title", "map", "facts", "actions"]
        .map(String::from)
        .to_vec();
    s.rest[1].form = "media".into();
    s.leader.share = 34;
    s.rest[0].share = 24;
    s.rest[0].role = Role::Large as u8;
    s.rest[1].share = 9;
    s.rest[1].role = Role::Small as u8;
    s.rest.push(Item {
        id: "music".into(),
        title: "Morning run mix".into(),
        form: "audio".into(),
        depth: 3,
        share: 8,
        role: Role::Ambient as u8,
        ..Item::default()
    });
    s.rest.push(Item {
        id: "arun".into(),
        title: "Arun: move the review?".into(),
        form: "message".into(),
        actions: vec!["Yes".into()],
        lines: vec!["Suggested reply: Yes".into()],
        depth: 2,
        share: 12,
        role: Role::Small as u8,
        ..Item::default()
    });
    s
}

#[test]
fn phone_paints_one_scene_led_by_the_stage() {
    for scale in 1..=3 {
        let mut cv = Canvas::new(360 * scale, 760 * scale);
        let hits = draw_at(&mut cv, "phone", scale, &shaped(), "");
        let at = |input: &str| {
            hits.iter()
                .find(|h| h.input == input)
                .unwrap_or_else(|| panic!("{input} at scale {scale}"))
                .clone()
        };
        // The leader takes the most room, wherever it sits; the others take what it leaves.
        let area = |id: &str| {
            let h = at(&format!("touch:{id}"));
            h.w * h.h
        };
        assert!(area("shoe") > area("ride") && area("ride") > area("arun"));
        // Each keeps its actions where it sits, and Ask is always there.
        at("act:ride:Share trip");
        at("act:arun:Yes");
        at(ASK);
        // The action to take is a large touch target, though no box is drawn.
        let buy = at("act:shoe:Buy");
        assert!(buy.h >= 44, "{buy:?}");
        for h in &hits {
            assert!(
                h.x >= -10 && h.y >= 0 && h.x + h.w <= 370 && h.y + h.h <= 760,
                "{h:?}"
            );
        }
    }
}

#[test]
fn activities_without_a_share_stay_hidden() {
    let mut s = shaped();
    s.rest[1].share = 0;
    let mut cv = Canvas::new(360, 760);
    let hits = draw(&mut cv, "phone", &s, "");
    assert!(!hits.iter().any(|h| h.input == "touch:reel"));
    assert!(hits.iter().any(|h| h.input == "touch:ride"));
}

/// The pieces shown activities take, other than background audio.
fn pieces(s: &Screen, w: i32, h: i32) -> Vec<(String, Shape)> {
    let music: Vec<String> = std::iter::once(&s.leader)
        .chain(&s.rest)
        .filter(|i| i.role == Role::Ambient as u8)
        .map(|i| i.id.clone())
        .collect();
    scene::layout(s, w, h)
        .into_iter()
        .filter(|(id, _)| !music.contains(id))
        .collect()
}

fn share_of(s: &Screen, id: &str) -> u8 {
    std::iter::once(&s.leader)
        .chain(&s.rest)
        .find(|i| i.id == id)
        .map_or(0, |i| i.share)
}

#[test]
fn the_screen_is_shared_with_no_gaps_and_no_overlap() {
    for s in &situations() {
        for (w, h) in [(360, 760), (390, 780), (600, 960)] {
            let p = pieces(s, w, h);
            let room = (w * (h - 56 - 14)) as i64;
            let total: i64 = p.iter().map(|(_, s)| s.area()).sum();
            assert!(
                (total - room).abs() * 100 < room,
                "covers {total} of {room} for {}",
                s.leader.form
            );
            for y in 0..h {
                let mut spans: Vec<(i32, i32)> = p.iter().filter_map(|(_, s)| s.span(y)).collect();
                spans.sort();
                for q in spans.windows(2) {
                    assert!(q[0].1 <= q[1].0 + 1, "pieces overlap on row {y}: {spans:?}");
                }
            }
        }
    }
}

#[test]
fn area_follows_importance() {
    for s in &situations() {
        let p = pieces(s, 360, 760);
        let lead = scene::stage(s).id.clone();
        assert_eq!(p[0].0, lead, "the leader comes first");
        for (id, a) in &p[1..] {
            assert!(p[0].1.area() > a.area(), "{id} outgrows the leader");
        }
        // Among the others, more share means more area (the solver itself is checked
        // for exact areas in shape.rs).
        for (i, a) in &p[1..] {
            for (j, b) in &p[1..] {
                let (sa, sb) = (share_of(s, i) as f32, share_of(s, j) as f32);
                if sa > sb * 1.2 {
                    assert!(a.area() > b.area(), "{i} matters more than {j}");
                }
            }
        }
    }
}

fn situations() -> Vec<Screen> {
    let mut cases = vec![];
    for n in 1..=5 {
        let mut s = shaped();
        s.rest.truncate(n);
        cases.push(s.clone());
        for form in ["agenda", "trip", "media"] {
            let mut t = s.clone();
            t.leader.form = form.into();
            cases.push(t);
        }
        let mut grown = s.clone();
        grown.leader.share = 70;
        cases.push(grown);
        let mut level = s.clone();
        for i in &mut level.rest {
            i.share = 15;
        }
        cases.push(level);
    }
    cases
}

#[test]
fn pieces_never_form_rows_or_columns() {
    // Three or more pieces are never a stack of bands (each its own rows) nor a row of
    // columns (each its own columns): some share rows and some share columns.
    for s in &situations() {
        let p = pieces(s, 360, 760);
        if p.len() < 3 {
            continue;
        }
        let b: Vec<scene::Rect> = p.iter().map(|(_, s)| s.bounds()).collect();
        let mut rows_meet = false;
        let mut cols_meet = false;
        for (k, a) in b.iter().enumerate() {
            for c in &b[k + 1..] {
                rows_meet |= a.y + 20 < c.y + c.h && c.y + 20 < a.y + a.h;
                cols_meet |= a.x + 20 < c.x + c.w && c.x + 20 < a.x + a.w;
            }
        }
        assert!(rows_meet && cols_meet, "a stack or a row: {b:?}");
    }
}

#[test]
fn a_stack_of_bands_fails_the_check() {
    let bands = [(0, 200), (200, 200), (400, 200)];
    let b: Vec<scene::Rect> = bands
        .iter()
        .map(|&(y, h)| scene::Rect { x: 0, y, w: 360, h })
        .collect();
    let rows_meet = b.iter().enumerate().any(|(k, a)| {
        b[k + 1..]
            .iter()
            .any(|c| a.y + 20 < c.y + c.h && c.y + 20 < a.y + a.h)
    });
    assert!(!rows_meet);
}

/// The longest straight step in brightness across the frame, along rows or columns: a
/// boundary that stays sharp for more than a few pixels to either side. Text and
/// buttons make short ones; a box or tile edge makes a long one.
fn longest_straight_edge(cv: &Canvas) -> (i32, i32) {
    let lum = |x: i32, y: i32| {
        let (r, g, b) = canvas::rgb(cv.get(x.clamp(0, cv.w - 1), y.clamp(0, cv.h - 1)));
        (r * 3 + g * 6 + b) as i32 / 10
    };
    let step = |a: (i32, i32), b: (i32, i32), c: (i32, i32), d: (i32, i32)| {
        (lum(a.0, a.1) - lum(b.0, b.1)).abs() > 14 && (lum(c.0, c.1) - lum(d.0, d.1)).abs() > 14
    };
    let (mut across, mut down) = (0, 0);
    for y in 6..cv.h - 6 {
        let mut run = 0;
        for x in 0..cv.w {
            run = if step((x, y - 1), (x, y + 1), (x, y - 6), (x, y + 6)) {
                run + 1
            } else {
                0
            };
            across = across.max(run);
        }
    }
    for x in 6..cv.w - 6 {
        let mut run = 0;
        for y in 0..cv.h {
            run = if step((x - 1, y), (x + 1, y), (x - 6, y), (x + 6, y)) {
                run + 1
            } else {
                0
            };
            down = down.max(run);
        }
    }
    (across, down)
}

#[test]
fn no_box_or_tile_edge_shows_on_screen() {
    // Checked on the drawn frame itself: no straight edge runs across a good part of the
    // screen, so no activity ever shows as a box, card or tile.
    for s in &situations() {
        let mut cv = Canvas::new(360, 760);
        draw(&mut cv, "phone", s, "");
        let (across, down) = longest_straight_edge(&cv);
        assert!(
            across < 150 && down < 150,
            "an edge {across} across, {down} down for {}",
            s.leader.form
        );
    }
}

#[test]
fn the_edge_check_sees_a_box() {
    let mut cv = Canvas::new(360, 760);
    cv.px.fill(scene::BASE);
    cv.fill_rect(20, 200, 300, 260, 0x3a4060, 255);
    let (across, down) = longest_straight_edge(&cv);
    assert!(across >= 150 && down >= 150);
}

#[test]
fn every_activity_fills_its_piece_with_whole_words() {
    // The same rules fit every activity in every piece: nothing cut mid-word, and no
    // piece left mostly empty.
    for s in &situations() {
        for (w, h) in [(360, 760), (390, 780), (600, 960)] {
            for (id, p) in pieces(s, w, h).iter().skip(1) {
                let i = s.rest.iter().find(|i| &i.id == id).unwrap();
                let r = scene::words_in(p, i);
                let inner = r.w - 20;
                assert!(scene::fit_whole(i, inner, r.h - 4), "{id} cut in {r:?}");
            }
        }
    }
}

#[test]
fn a_rising_activity_grows_in_place() {
    // The reel matters more: it takes more room, and the leader stays the leader.
    let s = shaped();
    let mut grown = shaped();
    grown.rest[1].share = 22;
    let (a, b) = (scene::layout(&s, 360, 760), scene::layout(&grown, 360, 760));
    let r =
        |v: &[(String, Shape)], id: &str| v.iter().find(|p| p.0 == id).map_or(0, |p| p.1.area());
    assert!(r(&b, "reel") > r(&a, "reel"), "the reel grows");
    assert_eq!(a[0].0, b[0].0);
}

#[test]
fn what_the_stage_features_joins_it() {
    let mut s = shaped();
    s.leader.form = "media".into();
    s.leader.id = "reel2".into();
    s.rest[1].near = "reel2".into();
    s.rest[1].note = "The shoe in this video.".into();
    s.rest[1].actions = vec!["Buy".into()];
    let placed = scene::layout(&s, 360, 760);
    let r = |id: &str| placed.iter().find(|(i, _)| i == id).unwrap().1.clone();
    let (a, b) = (r("reel"), r("reel2"));
    let touches = (0..760).any(|y| match (a.span(y), b.span(y)) {
        (Some(p), Some(q)) => (p.0 - q.1).abs() <= 1 || (q.0 - p.1).abs() <= 1,
        (Some(_), None) => b.span(y - 1).is_some(),
        _ => false,
    });
    assert!(touches, "right next to the leader");
    let first = placed.iter().position(|(i, _)| i == "reel").unwrap();
    assert_eq!(first, 1, "first after the leader");
    // Its answer is there to press on a tall phone and on a shorter one.
    for h in [760, 716] {
        let mut cv = Canvas::new(360, h);
        let hits = draw(&mut cv, "phone", &s, "");
        assert!(
            hits.iter().any(|h| h.input == "act:reel:Buy"),
            "at {h}: {:?} {:?}",
            scene::layout(&s, 360, h)
                .iter()
                .find(|p| p.0 == "reel")
                .map(|p| scene::words_in(&p.1, &s.rest[1])),
            hits.iter()
                .filter(|h| h.input.contains("reel"))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn pictures_decode_and_draw() {
    // A 2 x 1 QOI picture: one opaque red pixel, then one run of it.
    let mut q = b"qoif".to_vec();
    q.extend_from_slice(&[0, 0, 0, 2, 0, 0, 0, 1, 4, 0]);
    q.extend_from_slice(&[0xfe, 255, 0, 0, 0xc0]);
    q.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    let img = image::decode(&q).unwrap();
    assert_eq!((img.w, img.h), (2, 1));
    assert_eq!(img.px, vec![0xffff_0000, 0xffff_0000]);
    let mut cv = Canvas::new(8, 8);
    cv.image(&img, 0, 0, 8, 8, 255);
    assert_eq!(cv.get(4, 4), 0xff0000);
    // Malformed or huge pictures are refused.
    assert!(image::decode(&q[..12]).is_none());
    let mut big = q.clone();
    big[4..8].copy_from_slice(&100_000u32.to_be_bytes());
    assert!(image::decode(&big).is_none());
}

#[test]
fn frames_compress_and_come_back_exactly() {
    let s = shaped();
    let mut cv = Canvas::new(360, 760);
    draw(&mut cv, "phone", &s, "");
    let q = image::encode(360, 760, &cv.px);
    assert!(q.len() * 3 < cv.px.len() * 4, "{} bytes", q.len());
    let back = image::decode(&q).unwrap();
    let rgb: Vec<u32> = back.px.iter().map(|p| p & 0xffffff).collect();
    assert_eq!(rgb, cv.px);
}

#[test]
fn slow_devices_keep_the_scene_without_glow() {
    let s = shaped();
    let (mut a, mut b) = (Canvas::new(360, 760), Canvas::new(360, 760));
    let rich = scene::handheld(&mut ui::Ui::new(&mut a, 1), &s, "");
    let mut plain = ui::Ui::new(&mut b, 1);
    plain.effects = false;
    let plain = scene::handheld(&mut plain, &s, "");
    assert_eq!(rich, plain, "same places and actions");
    assert_ne!(a, b, "drawn more simply");
}

#[test]
fn drawing_scales_with_the_panel() {
    // The same screen at 3x has the same layout, drawn with three times the pixels.
    let mut one = Canvas::new(360, 760);
    let mut three = Canvas::new(1080, 2280);
    let a = draw_at(&mut one, "phone", 1, &shaped(), "");
    let b = draw_at(&mut three, "phone", 3, &shaped(), "");
    let ids = |h: &[Hit]| h.iter().map(|h| h.input.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&a), ids(&b));
    let bright = |c: &Canvas| c.px.iter().filter(|&&p| p > 0xd0d0d0).count();
    assert!(
        bright(&three) > 5 * bright(&one),
        "text is drawn at full density"
    );
}

#[test]
fn an_answer_owed_keeps_its_facts_and_both_buttons_in_a_late_place() {
    // Places are kept, not ranked, so a confirmation can arrive last, in the narrowest
    // corner of a full phone. It must still show what it asks and both answers.
    let mut s = shaped();
    s.rest.push(Item {
        id: "confirm".into(),
        title: "Order Feather Run 3?".into(),
        form: "confirm".into(),
        lines: vec!["₹8,999 · UPI".into()],
        actions: vec!["Confirm".into(), "Cancel".into()],
        pieces: vec!["title".into(), "facts".into(), "actions".into()],
        share: 12,
        role: Role::Large as u8,
        depth: 4,
        ..Item::default()
    });
    let places = scene::layout(&s, 360, 760);
    let r = places
        .iter()
        .find(|(id, _)| id == "confirm")
        .expect("shown")
        .1
        .clone();
    let piece = r.clone();
    let asked = s.rest.iter().find(|i| i.id == "confirm").unwrap();
    let r = scene::words_in(&r, asked);
    assert!(r.w >= 140 && r.h >= 70, "room for its words: {r:?}");
    let mut cv = Canvas::new(360, 760);
    let hits = draw(&mut cv, "phone", &s, "");
    for a in ["act:confirm:Confirm", "act:confirm:Cancel"] {
        let h = hits
            .iter()
            .find(|h| h.input == a)
            .unwrap_or_else(|| panic!("{a} in {r:?}"));
        let mid = h.y + h.h / 2;
        assert!(
            piece.contains(h.x + h.w / 2, mid),
            "{a} inside its piece: {h:?}"
        );
    }
    let lit = (r.y..r.y + r.h)
        .flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y)))
        .filter(|&(x, y)| cv.get(x, y) > 0x909090)
        .count();
    assert!(lit > 150, "its title and facts are drawn");
}

#[test]
fn the_front_layer_is_sharp_and_the_ones_behind_soften_gently() {
    for k in [1, 2, 3] {
        assert_eq!(scene::depth_blur(1.0, k), 0, "the biggest is in focus");
        assert_eq!(scene::depth_blur(0.92, k), 0, "a near-equal one too");
        let mut last = 0;
        for f in [0.8, 0.5, 0.2, 0.0] {
            let b = scene::depth_blur(f, k);
            assert!(b >= last, "smaller sits further back");
            assert!(b <= 2 * k, "never so soft that words are lost");
            last = b;
        }
        assert!(last > 0, "the smallest is softened");
    }
}

#[test]
fn a_layer_softens_only_inside_its_own_place() {
    let mut cv = Canvas::new(40, 40);
    for (n, p) in cv.px.iter_mut().enumerate() {
        *p = if (n / 40 + n % 40) % 2 == 0 {
            0xffffff
        } else {
            0
        };
    }
    let before = cv.clone();
    cv.blur_rect(10, 10, 20, 20, 2);
    for y in 0..40 {
        for x in 0..40 {
            let inside = (10..30).contains(&x) && (10..30).contains(&y);
            let same = cv.get(x, y) == before.get(x, y);
            assert_eq!(same, !inside, "({x},{y})");
        }
    }
}

#[test]
fn words_behind_the_front_stay_sharp_while_pictures_soften() {
    // A back layer draws only light and pictures (to be blurred), then its words go on top
    // exactly as a front layer would draw them.
    let mut whole = Canvas::new(200, 60);
    let mut split = Canvas::new(200, 60);
    let mut all = ui::Ui::new(&mut whole, 1);
    all.glow(30.0, 30.0, 20.0, 0xff0000, 200);
    all.text(font::Size::Body, 4, 4, "Play", FG, 255);
    let mut ui = ui::Ui::new(&mut split, 1);
    ui.layer = ui::Layer::Back;
    let w = ui.text(font::Size::Body, 4, 4, "Play", FG, 255);
    assert!(w > 0, "words are still measured");
    ui.glow(30.0, 30.0, 20.0, 0xff0000, 200);
    ui.layer = ui::Layer::Words;
    ui.glow(30.0, 30.0, 20.0, 0x00ff00, 200);
    ui.text(font::Size::Body, 4, 4, "Play", FG, 255);
    assert_eq!(whole, split);
}

#[test]
fn when_one_activity_rises_the_rest_stay_where_they_are() {
    let s = shaped();
    let mut grown = shaped();
    grown.rest[1].share = 22;
    let before = scene::layout(&s, 360, 760);
    let after = scene::layout_from(&grown, 360, 760, &before);
    let rising = &grown.rest[1].id;
    for (id, p) in &after {
        if id == rising {
            continue;
        }
        let Some((_, q)) = before.iter().find(|(b, _)| b == id) else {
            continue;
        };
        let ((x0, y0), (x1, y1)) = (q.centre(), p.centre());
        let moved = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        assert!(moved < 70.0, "{id} moved {moved} px");
    }
}

#[test]
fn a_real_route_is_drawn_where_the_trip_sits() {
    let paint = |route: Vec<u16>| {
        let mut s = shaped();
        s.rest[0].route = route;
        let mut cv = Canvas::new(360, 760);
        draw_at(&mut cv, "phone", 1, &s, "");
        cv
    };
    let (made_up, real) = (paint(vec![]), paint(vec![0, 1000, 400, 500, 1000, 0]));
    assert_ne!(
        made_up.px, real.px,
        "the road from the map replaces the sketched one"
    );
    // A route too short to be a road falls back to the sketch, never a broken line.
    assert_eq!(paint(vec![500, 500]).px, made_up.px);
}
