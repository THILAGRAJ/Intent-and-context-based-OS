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
            ..Item::default()
        },
        rest: vec![
            Item {
                id: "ride".into(),
                title: "Ride to the office".into(),
                deadline_in: Some(840),
                depth: 1,
                ..Item::default()
            },
            Item {
                id: "reel".into(),
                title: "10K pacing".into(),
                depth: 2,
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
    ] {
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
    let mut cv = Canvas::new(390, 780);
    let hits = draw(&mut cv, "phone", &screen(), "");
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
