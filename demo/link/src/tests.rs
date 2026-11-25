use super::*;

fn screen() -> Screen {
    Screen {
        leader: Item {
            id: "shoe".into(),
            title: "Feather Run 3 ₹".into(),
            lines: vec!["212 g".into(), "10 min left".into()],
            actions: vec!["Buy".into()],
            light: 0xff9a5a,
            deadline_in: Some(600),
            window: 600,
            depth: 0,
            leads_on: String::new(),
            form: "product".into(),
            share: 62,
            role: 0,
            near: String::new(),
            note: "The shoe in this video.".into(),
            image: "shoe".into(),
            pieces: vec!["picture".into(), "title".into(), "actions".into()],
            heat: 40,
            app: "Ride".into(),
            route: vec![10, 900, 500, 500, 990, 20],
        },
        rest: vec![Item {
            id: "ride".into(),
            deadline_in: None,
            depth: 1,
            leads_on: "watch".into(),
            ..Item::default()
        }],
        held: 1,
        cause: "you touched the reel".into(),
    }
}

#[test]
fn every_message_round_trips() {
    for m in [
        Msg::Hello {
            kind: "phone".into(),
            width: 1080,
            height: 2280,
        },
        Msg::Welcome { id: 1 << 40 | 7 },
        Msg::Screen(screen()),
        Msg::Image {
            name: "shoe".into(),
            data: vec![1, 2, 3, 250],
        },
        Msg::Input {
            text: "read my update".into(),
        },
        Msg::Sealed {
            task: "Splitwise/sign-in".into(),
            data: vec![9; 60],
        },
        Msg::Call {
            id: 3,
            tool: "alarm.set".into(),
            args: vec![
                ("at".into(), "07:30".into()),
                ("label".into(), "Run".into()),
            ],
        },
        Msg::Answer {
            id: 3,
            status: 200,
            body: "{\"set\":\"07:30\"}".into(),
        },
    ] {
        let mut buf = vec![];
        send(&mut buf, &m).unwrap();
        assert_eq!(recv(&mut buf.as_slice()).unwrap(), m);
    }
}

#[test]
fn rejects_bad_frames() {
    assert!(recv(&mut &[0u8, 0, 0, 0][..]).is_err(), "empty frame");
    assert!(recv(&mut &[0xffu8, 0, 0, 0][..]).is_err(), "too large");
    assert!(Msg::decode(&[99]).is_err(), "unknown type");
    assert!(Msg::decode(&[INPUT, 0, 5, b'a']).is_err(), "truncated");
    assert!(Msg::decode(&[INPUT, 0, 1, b'a', 0]).is_err(), "trailing");
    assert!(Msg::decode(&[INPUT, 0, 1, 0xff]).is_err(), "bad utf-8");
}

#[test]
fn decoding_random_bytes_never_panics() {
    let good = Msg::Screen(screen()).encode();
    let mut seed = 7u64;
    for _ in 0..2000 {
        let mut b = good.clone();
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let i = (seed >> 33) as usize % b.len();
        b[i] ^= (seed >> 20) as u8 | 1;
        b.truncate(b.len() - (seed >> 50) as usize % 4);
        let _ = Msg::decode(&b);
    }
}

#[test]
fn long_strings_are_cut_on_a_char_boundary() {
    let text = "₹".repeat(30_000);
    let m = Msg::Input { text };
    match Msg::decode(&m.encode()).unwrap() {
        Msg::Input { text } => {
            assert!(text.len() <= u16::MAX as usize && text.chars().all(|c| c == '₹'))
        }
        _ => unreachable!(),
    }
}
