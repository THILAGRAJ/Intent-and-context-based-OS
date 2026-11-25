use super::*;
use fabric_link::Item;

fn screen(leader: &str) -> Msg {
    Msg::Screen(Screen {
        leader: Item {
            id: leader.into(),
            title: leader.into(),
            light: 0xff9a5a,
            share: 70,
            ..Item::default()
        },
        rest: vec![Item {
            id: "ride".into(),
            title: "Ride".into(),
            depth: 1,
            share: 30,
            ..Item::default()
        }],
        held: 0,
        cause: String::new(),
    })
}

/// Let the opening animation finish; returns when it ended.
fn settle(app: &mut App) -> Instant {
    let t = app.received + MORPH;
    app.next_frame(t);
    app.next_frame(t);
    t
}

/// The rectangle each activity has on screen once the layout settles.
/// How much of the screen each activity has once the layout settles.
fn area_of(app: &App, id: &str) -> Option<i64> {
    app.places
        .iter()
        .find(|(i, _)| i.id == id)
        .map(|(_, r)| r.area())
}

#[test]
fn activities_share_the_screen_and_grow_shrink_and_step_aside() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    settle(&mut app);
    let (shoe, ride) = (
        area_of(&app, "shoe").unwrap(),
        area_of(&app, "ride").unwrap(),
    );
    assert!(shoe > ride, "the bigger share gets more of the screen");
    // The ride becomes urgent: it grows and the shoe shrinks, smoothly.
    let Msg::Screen(mut s) = screen("ride") else {
        unreachable!()
    };
    s.leader.share = 75;
    s.rest[0] = Item {
        id: "shoe".into(),
        title: "shoe".into(),
        share: 25,
        ..Item::default()
    };
    app.on_msg(Msg::Screen(s.clone()));
    let m = app.morph.as_ref().expect("the layout morphs").start;
    let mid = app.current_places(m + MORPH / 2);
    let mid_ride = mid.iter().find(|(i, _)| i.id == "ride").unwrap().1.area();
    let end_ride = area_of(&app, "ride").unwrap();
    assert!(ride < mid_ride && mid_ride < end_ride, "grows over time");
    assert!(app.next_frame(m + MORPH / 2).is_some());
    app.next_frame(m + MORPH);
    assert!(app.morph.is_none());
    // The shoe is bought and no longer needed: it leaves and the ride takes its place.
    s.rest.clear();
    s.leader.share = 100;
    app.on_msg(Msg::Screen(s));
    assert!(area_of(&app, "shoe").is_none());
    let m = app.morph.as_ref().unwrap().start;
    assert!(
        app.current_places(m + MORPH / 2)
            .iter()
            .any(|(i, _)| i.id == "shoe"),
        "shrinks away"
    );
    assert!(
        !app.current_places(m + MORPH)
            .iter()
            .any(|(i, _)| i.id == "shoe")
    );
    assert!(area_of(&app, "ride").unwrap() > end_ride);
}

#[test]
fn typing_then_enter_sends_the_words() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    for k in ["h", "i", "x", "Backspace"] {
        assert_eq!(app.on_event(Event::Key(k.into())), None);
    }
    assert_eq!(app.on_event(Event::Key("Enter".into())), Some("hi".into()));
    assert_eq!(
        app.on_event(Event::Key("Enter".into())),
        None,
        "nothing left to send"
    );
}

#[test]
fn tapping_ask_opens_the_keyboard_and_enter_closes_it() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    let ask = app.hits.iter().find(|h| h.input == ASK).unwrap().clone();
    assert_eq!(
        app.on_event(Event::Touch(ask.x + 2, ask.y + 2)),
        None,
        "nothing sent"
    );
    assert_eq!(app.keyboard.take(), Some(true));
    app.on_event(Event::Key("o".into()));
    assert_eq!(app.on_event(Event::Key("Enter".into())), Some("o".into()));
    assert_eq!(app.keyboard, Some(false));
}

#[test]
fn touching_an_item_sends_its_input_and_ripples() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    settle(&mut app);
    let ride = app
        .hits
        .iter()
        .find(|h| h.input == "touch:ride")
        .unwrap()
        .clone();
    let sent = app.on_event(Event::Touch(ride.x + 2, ride.y + 2));
    assert_eq!(sent.as_deref(), Some("touch:ride"));
    let t0 = Instant::now();
    let rippled = app.next_frame(t0).unwrap();
    assert_ne!(rippled, app.frame, "ripple drawn over the frame");
    assert!(
        app.next_frame(t0 + RIPPLE * 2).is_some(),
        "one clean frame after the ripple"
    );
    assert!(app.next_frame(t0 + RIPPLE * 3).is_none(), "then idle");
}

#[test]
fn a_new_leader_blurs_through_to_the_new_screen() {
    let mut app = App::new("laptop".into());
    app.on_msg(screen("shoe"));
    let t0 = Instant::now();
    app.next_frame(t0);
    app.on_msg(screen("reel"));
    let start = app.transition.as_ref().unwrap().start;
    let mid = app.next_frame(start + TRANSITION / 2).unwrap();
    assert_ne!(
        mid, app.frame,
        "mid-transition is soft, not the final frame"
    );
    assert_eq!(app.next_frame(start + TRANSITION).unwrap(), app.frame);
    assert!(app.transition.is_none());
}

#[test]
fn same_leader_redraws_without_a_transition() {
    let mut app = App::new("laptop".into());
    app.on_msg(screen("shoe"));
    app.on_msg(screen("shoe"));
    assert!(app.transition.is_none());
}

#[test]
fn simulator_refuses_cross_origin_input() {
    use std::io::{Read, Write};
    let sim = Sim::default();
    let at = sim.serve("127.0.0.1:0").unwrap();
    let post = |origin: &str| {
        let mut s = TcpStream::connect(&at).unwrap();
        write!(
            s,
            "POST /touch?x=1&y=2 HTTP/1.1\r\nHost: {at}\r\n{origin}\r\n"
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    assert!(post("Origin: http://evil.example\r\n").starts_with("HTTP/1.1 403"));
    // DNS rebinding: Host and Origin agree, but name another site.
    let mut s = TcpStream::connect(&at).unwrap();
    let port = at.rsplit(':').next().unwrap();
    write!(s, "GET /frame HTTP/1.1\r\nHost: evil.example:{port}\r\nOrigin: http://evil.example:{port}\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert!(out.starts_with("HTTP/1.1 403"), "{out}");
    assert_eq!(sim.poll(), None);
    assert!(post(&format!("Origin: http://{at}\r\n")).starts_with("HTTP/1.1 204"));
    assert_eq!(sim.poll(), Some(Event::Touch(1, 2)));
    assert_eq!(sim::decode_key("%E2%82%B9"), "₹");
}

mod fit {
    use crate::display::Fit;
    use fabric_render::canvas::Canvas;

    #[test]
    fn phone_screen_fills_a_portrait_panel_centred() {
        let f = Fit::new((390, 780), (1080, 2280));
        assert_eq!(f.size, (1080, 2160));
        assert_eq!(f.origin, (0, 60));
        assert_eq!(f.to_logical(0, 0), None, "top bar");
        assert_eq!(f.to_logical(0, 60), Some((0, 0)));
        assert_eq!(f.to_logical(1079, 2219), Some((389, 779)));
        assert_eq!(f.to_logical(540, 1140), Some((195, 390)));
    }

    #[test]
    fn tv_screen_on_a_4k_panel_and_watch_on_a_square() {
        assert_eq!(Fit::new((1280, 720), (3840, 2160)).size, (3840, 2160));
        let w = Fit::new((240, 240), (240, 240));
        assert_eq!((w.origin, w.size), ((0, 0), (240, 240)));
    }

    #[test]
    fn rows_scale_pixels_and_blank_the_bars() {
        let mut cv = Canvas::new(2, 2);
        cv.px = vec![1, 2, 3, 4];
        let f = Fit::new((2, 2), (4, 6));
        let mut rows = vec![];
        f.rows(&cv, |y, r| rows.push((y, r.to_vec())));
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].1, vec![0; 4], "bar above");
        assert_eq!(rows[1].1, vec![1, 1, 2, 2]);
        assert_eq!(rows[4].1, vec![3, 3, 4, 4]);
        assert_eq!(rows[5].1, vec![0; 4], "bar below");
    }
}

#[test]
fn countdowns_keep_running_between_hub_updates() {
    let mut app = App::new("phone".into());
    let Msg::Screen(mut s) = screen("shoe") else {
        unreachable!()
    };
    s.leader.deadline_in = Some(90);
    s.leader.window = 600;
    app.on_msg(Msg::Screen(s.clone()));
    let t0 = settle(&mut app);
    let first = app.frame.clone();
    assert!(
        app.next_frame(t0).is_none(),
        "nothing new within the second"
    );
    let later = app.next_frame(t0 + Duration::from_millis(1500)).unwrap();
    assert_ne!(first, later, "one second later the countdown moved");
    assert_eq!(aged(&s, 30).leader.deadline_in, Some(60));
    assert_eq!(aged(&s, 300).leader.deadline_in, Some(0), "stops at zero");
}

#[test]
fn screens_without_deadlines_stay_idle() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    let t0 = settle(&mut app);
    assert!(app.next_frame(t0 + Duration::from_secs(5)).is_none());
}

#[test]
fn items_moving_behind_the_leader_cross_fade() {
    let mut app = App::new("laptop".into());
    app.on_msg(screen("shoe"));
    let Msg::Screen(mut s) = screen("shoe") else {
        unreachable!()
    };
    s.held = 0;
    s.rest.push(Item {
        id: "arun".into(),
        title: "Arun: move the review?".into(),
        depth: 2,
        ..Item::default()
    });
    app.on_msg(Msg::Screen(s));
    let t = app.transition.as_ref().expect("a cross-fade");
    assert_eq!(t.length, SETTLE);
    let start = t.start;
    assert_eq!(app.next_frame(start + SETTLE).unwrap(), app.frame);
}

#[test]
fn host_and_code_split_even_without_the_space() {
    use crate::split_host_code as s;
    assert_eq!(s("10.0.2.2 ABCDE-FGHJK"), Some(("10.0.2.2", "ABCDE-FGHJK")));
    assert_eq!(s("10.0.2.2ABCDE-FGHJK"), Some(("10.0.2.2", "ABCDE-FGHJK")));
    assert_eq!(
        s("192.168.1.2abcdefghjk"),
        Some(("192.168.1.2", "abcdefghjk"))
    );
    assert_eq!(s("10.0.2.2"), None);
    assert_eq!(s("ABCDE-FGHJK"), None, "a code alone has no host");
}

#[test]
fn pictures_from_the_hub_are_kept_and_drawn() {
    let mut app = App::new("phone".into());
    let Msg::Screen(mut s) = screen("shoe") else {
        unreachable!()
    };
    s.leader.form = "product".into();
    s.leader.image = "dot".into();
    app.on_msg(Msg::Screen(s));
    settle(&mut app);
    let before = app.frame.clone();
    // A 1 x 1 opaque white QOI picture.
    let mut q = b"qoif".to_vec();
    q.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1, 4, 0, 0xfe, 255, 255, 255]);
    q.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    app.on_msg(Msg::Image {
        name: "dot".into(),
        data: q,
    });
    assert!(app.images.contains_key("dot"));
    assert_ne!(before, app.frame, "the picture is in the scene now");
    // A broken picture is ignored.
    app.on_msg(Msg::Image {
        name: "bad".into(),
        data: vec![1, 2, 3],
    });
    assert!(!app.images.contains_key("bad"));
}

#[test]
fn a_device_that_falls_behind_drops_costly_effects() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    assert!(app.effects());
    for _ in 0..SLOW_RUN {
        app.pace(SLOW_FRAME * 2);
    }
    assert!(!app.effects(), "glow and blur off while moving, same scene");
    settle(&mut app);
    assert!(app.hits.iter().any(|h| h.input == "touch:ride"));
    // Once still, the screen has its full light again: the same frame as a device that
    // never fell behind.
    let mut quick = App::new("phone".into());
    quick.on_msg(screen("shoe"));
    settle(&mut quick);
    app.redraw();
    quick.redraw();
    assert!(
        app.frame == quick.frame,
        "a settled screen keeps its light and depth"
    );
}

#[test]
fn a_new_stage_grows_from_its_place_and_nothing_else_fades() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
    settle(&mut app);
    let before = app.places.clone();
    app.on_msg(screen("reel"));
    assert!(
        app.transition.is_none(),
        "the whole screen never fades or blurs"
    );
    let m = app.morph.as_ref().expect("the activities move");
    let (_, from, _) = m.moves.iter().find(|(i, _, _)| i.id == "reel").unwrap();
    if let Some((_, was)) = before.iter().find(|(i, _)| i.id == "reel") {
        assert_eq!(from, was, "the reel grows from where it was");
    }
}

#[test]
fn a_sign_in_is_typed_as_dots_sealed_to_the_hub_and_kept_nowhere() {
    let hub = fabric_secure::Keypair::from_secret([5; 32]);
    let mut app = App::new("phone".into());
    app.set_hub(hub.public);
    let Msg::Screen(mut s) = screen("shoe") else {
        unreachable!()
    };
    s.leader = Item {
        id: "Splitwise/sign-in".into(),
        title: "Sign in to Splitwise".into(),
        form: "ask".into(),
        share: 70,
        ..Item::default()
    };
    app.on_msg(Msg::Screen(s));
    settle(&mut app);
    let ask = app
        .hits
        .iter()
        .find(|h| h.input == "touch:Splitwise/sign-in")
        .unwrap()
        .clone();
    // The touch still goes to the hub, so it knows the answer is coming.
    let sent = app.on_event(Event::Touch(ask.x + 2, ask.y + 2));
    assert_eq!(sent.as_deref(), Some("touch:Splitwise/sign-in"));
    assert_eq!(app.keyboard.take(), Some(true));
    for k in ["k", "e", "y", "x", "Backspace", "1"] {
        assert_eq!(
            app.on_event(Event::Key(k.into())),
            None,
            "never sent in the open"
        );
    }
    assert_eq!(app.bar(), "••••");
    assert!(app.typed.is_empty());
    assert_eq!(app.on_event(Event::Key("Enter".into())), None);
    let Some(Msg::Sealed { task, data }) = app.take_sealed() else {
        panic!("sealed sign-in expected");
    };
    assert_eq!(task, "Splitwise/sign-in");
    assert!(!data.windows(4).any(|w| w == b"key1"));
    assert_eq!(
        fabric_secure::seal::open(&hub, "Splitwise", &data).unwrap(),
        b"key1"
    );
    // Nothing is left on the device.
    assert!(app.sealing.is_none() && app.bar().is_empty());
}

#[test]
fn touching_elsewhere_wipes_a_half_typed_sign_in() {
    let mut app = App::new("phone".into());
    app.set_hub([5; 32]);
    app.sealing = Some(("Splitwise/sign-in".into(), b"half".to_vec()));
    app.on_event(Event::Touch(1, 1));
    assert!(app.sealing.is_none());
    assert_eq!(app.take_sealed(), None);
}
