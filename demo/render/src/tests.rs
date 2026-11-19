use super::*;
use canvas::Canvas;
use fabric_link::{Item, Screen};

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
    s.rest[1].form = "media".into();
    s.leader.share = 34;
    s.rest[0].share = 24;
    s.rest[1].share = 18;
    s.rest.push(Item {
        id: "music".into(),
        title: "Morning run mix".into(),
        form: "audio".into(),
        depth: 3,
        share: 8,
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
        ..Item::default()
    });
    s
}

#[test]
fn phone_places_each_task_by_its_form() {
    for scale in 1..=3 {
        let mut cv = Canvas::new(360 * scale, 760 * scale);
        let hits = draw_at(&mut cv, "phone", scale, &shaped(), "");
        let at = |input: &str| {
            hits.iter()
                .find(|h| h.input == input)
                .unwrap_or_else(|| panic!("{input} at scale {scale}"))
                .clone()
        };
        // Every activity gets space in proportion to its share, biggest first.
        let area = |id: &str| {
            let h = at(&format!("touch:{id}"));
            h.w * h.h
        };
        assert!(area("shoe") > area("ride") && area("ride") > area("music"));
        assert!(at("touch:shoe").y < at("touch:ride").y);
        at("act:ride:Share trip");
        at(ASK);
        // A message can be answered where it sits.
        at("act:arun:Yes");
        at("act:shoe:Buy");
        for h in &hits {
            assert!(
                h.x >= 0 && h.y >= 0 && h.x + h.w <= 360 && h.y + h.h <= 760,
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

#[test]
fn small_activities_pair_up_side_by_side() {
    let placed = hand::layout(&shaped(), 360, 760);
    let r = |id: &str| placed.iter().find(|(i, _)| i == id).unwrap().1;
    // The music and the message are small: they share one row.
    assert_eq!(r("music").y, r("arun").y);
    assert!(r("music").w < 200 && r("shoe").w > 300);
    for (_, a) in &placed {
        assert!(a.y >= 0 && a.y + a.h <= 760);
    }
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
