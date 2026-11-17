use super::*;
use fabric_link::Item;

fn screen(leader: &str) -> Msg {
    Msg::Screen(Screen {
        leader: Item {
            id: leader.into(),
            title: leader.into(),
            light: 0xff9a5a,
            ..Item::default()
        },
        rest: vec![Item {
            id: "ride".into(),
            title: "Ride".into(),
            depth: 1,
            ..Item::default()
        }],
        held: 0,
        cause: String::new(),
    })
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
fn touching_an_item_sends_its_input_and_ripples() {
    let mut app = App::new("phone".into());
    app.on_msg(screen("shoe"));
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
    let mut app = App::new("phone".into());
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
    let mut app = App::new("phone".into());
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
    assert_eq!(sim.poll(), None);
    assert!(post(&format!("Origin: http://{at}\r\n")).starts_with("HTTP/1.1 204"));
    assert_eq!(sim.poll(), Some(Event::Touch(1, 2)));
    assert_eq!(sim::decode_key("%E2%82%B9"), "₹");
}
