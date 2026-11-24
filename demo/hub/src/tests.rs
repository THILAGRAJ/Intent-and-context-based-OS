mod composer {
    use crate::compose::{Device, Screen, compose};
    use crate::moment::Moment;
    use crate::replay::opening;

    const NOW: u64 = 1_000_000;

    fn devs(kinds: &[&str]) -> Vec<Device> {
        kinds
            .iter()
            .enumerate()
            .map(|(i, k)| Device {
                id: i as u64 + 1,
                kind: k.to_string(),
            })
            .collect()
    }

    /// The rules every composition must keep, whatever the inputs.
    fn check_invariants(m: &Moment, d: &[Device], screens: &[Screen]) {
        assert_eq!(screens.len(), d.len(), "one screen per device");
        for t in &m.tasks {
            let shown = screens
                .iter()
                .any(|s| s.leader == t.id || s.rest.iter().any(|p| p.task == t.id));
            assert_eq!(shown, t.live(), "task {} placement", t.id);
        }
        for s in screens {
            assert!(s.rest.iter().all(|p| p.task != s.leader), "leader repeated");
            let held: usize = m.tasks.iter().filter(|t| !t.live()).count();
            assert!(s.held == 0 || s.held == held);
        }
    }

    /// One moment of a played scene: when, each device's leader, what was held, and why.
    struct Frame {
        at: u64,
        leaders: Vec<&'static str>,
        held: Vec<&'static str>,
        cause: String,
    }

    /// Play a whole recorded scene through the engine the way the hub does: recorded
    /// events at their second, a gate and expiry tick every 5 s, and every device composed
    /// after each step, with the composer's rules checked every time.
    fn play(name: &str, kinds: &[&str], until: u64) -> Vec<Frame> {
        let events = crate::replay::scene(name).unwrap();
        let (d, mut m, mut out) = (devs(kinds), Moment::default(), vec![]);
        for at in 0..=until {
            let now = NOW + at;
            for e in events.iter().filter(|e| e.at == at) {
                if let Some((from, text)) = crate::replay::apply(&mut m, e, now) {
                    m.apply_input(&from, &text, now);
                }
            }
            if at % 5 == 0 {
                crate::gate::release(&mut m, now);
                crate::actions::expire(&mut m, now);
            }
            let s = compose(&m, &d, now);
            check_invariants(&m, &d, &s);
            out.push(Frame {
                at,
                leaders: s.iter().map(|s| s.leader).collect(),
                held: m.tasks.iter().filter(|t| !t.live()).map(|t| t.id).collect(),
                cause: m.cause.clone(),
            });
        }
        out
    }

    fn at(frames: &[Frame], t: u64) -> &Frame {
        &frames[t as usize]
    }

    #[test]
    fn the_cab_ride_plays_out_live() {
        let f = play("cab-ride", &["phone", "watch", "tv"], 900);
        // Arun's question waits while the person chooses shoes, then comes in at a break.
        let first_in = f.iter().find(|f| f.held.is_empty()).unwrap().at;
        assert!((45..=120).contains(&first_in), "released at {first_in}");
        assert!(f[..first_in as usize].iter().all(|f| f.held == ["arun"]));
        assert!(at(&f, first_in).cause.contains("natural break"));
        // The shoe leads the phone until its order window closes, then the ride does.
        assert!(f[..590].iter().all(|f| f.leaders[0] == "shoe"));
        assert_eq!(at(&f, 720).leaders[0], "ride", "the cab is arriving");
        // Once the ride is due, the next thing in the day leads.
        assert_eq!(at(&f, 900).leaders[0], "standup");
        // The watch never shows what cannot fit on it.
        assert!(
            f.iter()
                .all(|f| !["shoe", "standup"].contains(&f.leaders[1]))
        );
    }

    #[test]
    fn the_evening_plays_out_live() {
        let f = play("evening", &["tablet", "phone", "tv"], 900);
        assert_eq!(at(&f, 0).leaders[0], "dinner", "cooking leads the tablet");
        // Aanya's homework question waits for the cooking step to end.
        assert!(f[30..360].iter().all(|f| f.held.contains(&"aanya")));
        assert!(f[360..].iter().all(|f| f.held.is_empty()));
        // Mom's call breaks through the Gate on every device until it ends.
        assert!(
            f[200..330]
                .iter()
                .all(|f| f.leaders.iter().all(|l| *l == "mom"))
        );
        assert!(f[330..].iter().all(|f| !f.leaders.contains(&"mom")));
        assert!(at(&f, 330).cause.contains("ended"));
        // The delivery at the door leads the tablet, then steps aside when its time passes.
        assert_eq!(at(&f, 730).leaders[0], "groceries");
        assert_eq!(at(&f, 730).cause, "groceries at the door");
        assert_ne!(at(&f, 900).leaders[0], "groceries");
    }

    #[test]
    fn the_same_inputs_give_the_same_screens() {
        let (a, b) = (
            play("evening", &["tablet", "tv"], 400),
            play("evening", &["tablet", "tv"], 400),
        );
        assert!(
            a.iter()
                .zip(&b)
                .all(|(a, b)| a.leaders == b.leaders && a.cause == b.cause)
        );
    }

    #[test]
    fn cab_ride_phone_and_watch() {
        let m = opening("cab-ride", NOW);
        let d = devs(&["watch", "phone"]);
        let s = compose(&m, &d, NOW);
        check_invariants(&m, &d, &s);
        let phone = s.iter().find(|s| s.device == 2).unwrap();
        assert_eq!(
            phone.leader, "shoe",
            "the order deadline leads on the phone"
        );
        assert_eq!(phone.held, 1, "Arun's request waits");
        let watch = s.iter().find(|s| s.device == 1).unwrap();
        assert_ne!(watch.leader, "shoe", "the shoe cannot lead on a watch");
    }

    #[test]
    fn touch_and_ask_change_the_leader_with_a_cause() {
        let mut m = opening("cab-ride", NOW);
        let d = devs(&["phone"]);
        assert!(m.apply_input("phone", "touch:reel", NOW + 180));
        assert_eq!(compose(&m, &d, NOW + 180)[0].leader, "reel");
        assert!(m.cause.contains("touched"));
        assert!(m.apply_input("phone", "Read my update", NOW + 360));
        assert_eq!(compose(&m, &d, NOW + 360)[0].leader, "standup");
        assert!(!m.apply_input("phone", "hello", NOW + 400));
    }

    #[test]
    fn now_level_leads_everywhere() {
        let mut m = opening("cab-ride", NOW);
        m.tasks
            .iter_mut()
            .find(|t| t.id == "music")
            .unwrap()
            .now_level = true;
        let d = devs(&["phone", "tv", "watch"]);
        let s = compose(&m, &d, NOW);
        check_invariants(&m, &d, &s);
        assert!(s.iter().all(|s| s.leader == "music"));
    }

    #[test]
    fn an_expired_deadline_steps_aside() {
        let m = opening("cab-ride", NOW);
        let d = devs(&["phone"]);
        let later = NOW + 11 * 60;
        let s = compose(&m, &d, later);
        assert_ne!(s[0].leader, "shoe", "the order window closed a minute ago");
        assert_eq!(s[0].leader, "ride", "arrival is 3 minutes away");
    }

    #[test]
    fn a_held_now_level_task_still_breaks_through() {
        let mut m = opening("cab-ride", NOW);
        let arun = m.tasks.iter_mut().find(|t| t.id == "arun").unwrap();
        arun.now_level = true;
        let s = compose(&m, &devs(&["phone", "watch"]), NOW);
        assert!(s.iter().all(|s| s.leader == "arun"));
        assert_eq!(s[0].held, 0);
    }

    #[test]
    fn link_screen_carries_deadline_window_and_pointers() {
        let m = opening("cab-ride", NOW);
        let s = compose(&m, &devs(&["phone", "tv"]), NOW);
        let phone = crate::hub::to_link(&s[0], "phone", &m, NOW + 60);
        assert_eq!(phone.leader.id, "shoe");
        assert_eq!(phone.leader.deadline_in, Some(540));
        assert_eq!(phone.leader.window, 600);
        assert!(phone.rest.iter().any(|i| i.leads_on == "tv"));
        assert_eq!(phone.held, 1);
    }

    #[test]
    fn same_inputs_same_screens() {
        let m = opening("cab-ride", NOW);
        let d = devs(&["tv", "phone", "watch", "laptop"]);
        assert_eq!(compose(&m, &d, NOW), compose(&m, &d, NOW));
    }

    #[test]
    fn invariants_hold_over_random_moments() {
        let kinds = ["phone", "watch", "tv", "tablet", "laptop"];
        let mut seed = 0x2545_f491_u64;
        let mut next = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        for _ in 0..500 {
            let mut m = opening("cab-ride", NOW);
            for t in &mut m.tasks {
                t.importance = next(10) as u32;
                t.held = next(5) == 0;
                t.now_level = next(25) == 0;
                t.deadline = (next(2) == 0).then(|| NOW + next(3_000));
                t.last_touch = (next(4) == 0).then(|| NOW - next(600));
            }
            let n = 1 + next(4) as usize;
            let picked: Vec<&str> = (0..n).map(|_| kinds[next(5) as usize]).collect();
            let d = devs(&picked);
            let s = compose(&m, &d, NOW);
            if m.tasks.iter().all(|t| !t.live()) {
                assert!(s.is_empty());
            } else {
                check_invariants(&m, &d, &s);
            }
        }
    }
}

mod gate {
    use crate::gate::{QUIET, SETTLING, at_break, release};
    use crate::replay::opening;

    const NOW: u64 = 1_000_000;

    #[test]
    fn arun_waits_while_the_shoes_are_being_chosen() {
        let mut m = opening("cab-ride", NOW);
        assert_eq!(release(&mut m, NOW + 30), 0, "still choosing");
        let arun = m.tasks.iter().find(|t| t.id == "arun").unwrap();
        assert!(arun.held);
        assert_eq!(release(&mut m, NOW + 91), 1, "the step settled");
        assert!(m.tasks.iter().all(|t| !t.held));
        assert!(m.cause.contains("natural break"), "{}", m.cause);
        assert_eq!(release(&mut m, NOW + 92), 0, "nothing left to release");
    }

    #[test]
    fn touching_or_asking_keeps_the_gate_shut() {
        let mut m = opening("cab-ride", NOW);
        m.busy_until = None;
        m.apply_input("phone", "touch:reel", NOW + 100);
        assert!(!at_break(&m, NOW + 100 + QUIET - 1));
        assert!(at_break(&m, NOW + 100 + QUIET));
    }

    #[test]
    fn words_that_match_no_task_still_count_as_activity() {
        let mut m = opening("cab-ride", NOW);
        m.busy_until = None;
        assert!(!m.apply_input("phone", "hmm, let me think", NOW + 100));
        assert!(!at_break(&m, NOW + 100 + QUIET - 1));
    }

    #[test]
    fn a_deadline_about_to_fall_due_keeps_the_gate_shut() {
        let mut m = opening("cab-ride", NOW);
        m.busy_until = None;
        let shoe_due = NOW + 10 * 60;
        assert!(!at_break(&m, shoe_due - SETTLING));
        assert!(at_break(&m, shoe_due - SETTLING - 1));
        // Once the deadline has passed it no longer holds anything back.
        let ride_due = NOW + 14 * 60;
        assert!(at_break(&m, shoe_due + 1));
        assert!(!at_break(&m, ride_due - 1));
    }
}

mod actions {
    use crate::actions::{
        ASK_SECS, Asker, CONFIRM, Decision, UNDO, UNDO_SECS, act, decide, expire,
    };
    use crate::apps::{catalog, describe::Effect};
    use crate::hub::KINDS;
    use crate::moment::Moment;
    use crate::replay::opening;

    /// The one device of each kind in these tests.
    fn ask(kind: &'static str) -> Asker {
        Asker {
            kind,
            id: KINDS.iter().position(|k| *k == kind).unwrap() as u64 + 1,
        }
    }

    const NOW: u64 = 1_000_000;

    fn task<'a>(m: &'a Moment, id: &str) -> Option<&'a crate::moment::Task> {
        m.tasks.iter().find(|t| t.id == id)
    }

    fn task_mut<'a>(m: &'a mut Moment, id: &str) -> &'a mut crate::moment::Task {
        m.tasks.iter_mut().find(|t| t.id == id).unwrap()
    }

    #[test]
    fn only_actions_with_no_effect_run_without_asking() {
        for e in [
            Effect::Send,
            Effect::Share,
            Effect::Delete,
            Effect::Money,
            Effect::Unknown,
        ] {
            assert_eq!(decide(e), Decision::AskFirst, "{e:?}");
        }
        assert_eq!(decide(Effect::None), Decision::Run);
    }

    #[test]
    fn buying_asks_first_on_the_phone_and_shows_the_price() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        assert!(act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW));
        let q = task(&m, CONFIRM).expect("a question");
        assert_eq!(q.fits, ["phone"], "asked only where it was pressed");
        assert!(
            q.lines.iter().any(|l| l.contains("₹8,999")),
            "the price is shown"
        );
        assert!(q.lines.iter().any(|l| l.contains("spends money")));
        assert!(
            task(&m, "shoe").unwrap().title == "Feather Run 3",
            "nothing bought yet"
        );
        // The TV cannot say yes for the phone.
        assert!(!act(&mut m, &c, ask("tv"), "act:confirm:Confirm", NOW + 1));
        assert!(act(
            &mut m,
            &c,
            ask("phone"),
            "act:confirm:Confirm",
            NOW + 2
        ));
        let shoe = task(&m, "shoe").unwrap();
        assert_eq!(shoe.title, "Ordered: Feather Run 3");
        assert_eq!(shoe.actions, [UNDO]);
        assert!(task(&m, CONFIRM).is_none());
        assert_eq!(m.timeline.len(), 1);
        assert_eq!(m.timeline[0].effect, Effect::Money);
    }

    #[test]
    fn cancel_and_expiry_do_nothing() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:arun:Yes", NOW);
        assert!(act(&mut m, &c, ask("phone"), "act:confirm:Cancel", NOW + 1));
        assert!(m.timeline.is_empty() && m.pending.is_none());
        act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW + 2);
        expire(&mut m, NOW + 2 + ASK_SECS + 1);
        assert!(task(&m, CONFIRM).is_none() && m.pending.is_none());
        assert!(!act(
            &mut m,
            &c,
            ask("phone"),
            "act:confirm:Confirm",
            NOW + 100
        ));
        assert!(m.timeline.is_empty(), "a late yes buys nothing");
    }

    #[test]
    fn a_closed_offer_is_no_longer_offered_but_other_deadlines_pass() {
        let (_c, mut m) = (catalog(), opening("morning", NOW));
        let due = task(&m, "shoe").unwrap().deadline.unwrap();
        expire(&mut m, due - 1);
        assert_eq!(task(&m, "shoe").unwrap().actions, ["Buy"]);
        expire(&mut m, due);
        let shoe = task(&m, "shoe").unwrap();
        assert!(shoe.actions.is_empty(), "no Buy after ordering closed");
        assert!(shoe.deadline.is_none() && shoe.lines[0] == "Ordering closed");
        // A ride past its arrival time and a meeting at its start stay, as they were.
        let late = NOW + 10_000;
        for id in ["ride", "standup"] {
            task_mut(&mut m, id).deadline = Some(late - 1);
        }
        expire(&mut m, late);
        for id in ["ride", "standup"] {
            let t = task(&m, id).unwrap_or_else(|| panic!("{id} stays"));
            assert!(!t.actions.is_empty(), "{id} keeps its actions");
        }
    }

    #[test]
    fn actions_without_effect_run_at_once_and_offer_no_undo() {
        // Playing or reading changes nothing, so there is nothing to undo.
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        assert!(act(&mut m, &c, ask("tv"), "act:reel:Play", NOW));
        assert!(task(&m, CONFIRM).is_none(), "playing needs no question");
        let reel = task(&m, "reel").unwrap();
        assert_eq!(reel.title, "Done: Play");
        assert!(reel.actions.is_empty(), "no Undo: {:?}", reel.actions);
        assert!(!act(&mut m, &c, ask("tv"), "act:reel:Undo", NOW + 10));
    }

    #[test]
    fn undo_stops_after_five_minutes() {
        let (c, mut m) = (catalog(), opening("evening", NOW));
        let at_door = crate::replay::scene("evening").unwrap();
        crate::replay::apply(&mut m, at_door.iter().find(|e| e.at == 720).unwrap(), NOW);
        act(&mut m, &c, ask("tablet"), "act:groceries:Unlock door", NOW);
        act(&mut m, &c, ask("tablet"), "act:confirm:Confirm", NOW + 1);
        assert_eq!(
            task(&m, "groceries").unwrap().title,
            "Door unlocked for the rider"
        );
        expire(&mut m, NOW + 2 + UNDO_SECS);
        assert!(
            task(&m, "groceries").is_none(),
            "once undo is over, the finished activity is gone"
        );
        assert!(!act(
            &mut m,
            &c,
            ask("tablet"),
            "act:groceries:Undo",
            NOW + 2 + UNDO_SECS
        ));
    }

    #[test]
    fn undo_stays_on_screen_while_it_can_be_used() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW);
        act(&mut m, &c, ask("phone"), "act:confirm:Confirm", NOW + 1);
        for later in [2, crate::space::DONE_SHOWN + 5, UNDO_SECS] {
            let t = NOW + 1 + later;
            expire(&mut m, t);
            let s = crate::compose::compose(
                &m,
                &[crate::compose::Device {
                    id: 1,
                    kind: "phone".into(),
                }],
                t,
            );
            let phone = crate::hub::to_link(&s[0], "phone", &m, t);
            let shoe = std::iter::once(&phone.leader)
                .chain(&phone.rest)
                .find(|i| i.id == "shoe")
                .unwrap_or_else(|| panic!("the bought shoe is on the screen {later}s later"));
            assert!(shoe.share > 0, "{later}s later it still has space");
            assert!(shoe.actions.iter().any(|a| a == UNDO), "{later}s later");
        }
        expire(&mut m, NOW + 2 + UNDO_SECS);
        assert!(task(&m, "shoe").is_none(), "then it leaves");
    }

    #[test]
    fn screens_cannot_invent_actions_or_tasks() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        assert!(!act(
            &mut m,
            &c,
            ask("phone"),
            "act:shoe:Delete everything",
            NOW
        ));
        assert!(!act(&mut m, &c, ask("phone"), "act:nothing:Buy", NOW));
        assert!(
            !act(&mut m, &c, ask("phone"), "act:confirm:Confirm", NOW),
            "nothing to confirm"
        );
        assert!(!act(&mut m, &c, ask("phone"), "shoe:Buy", NOW));
        assert!(m.timeline.is_empty());
    }

    #[test]
    fn an_action_no_description_knows_asks_first() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        let shoe = m.tasks.iter_mut().find(|t| t.id == "shoe").unwrap();
        shoe.actions.push("Gift it");
        act(&mut m, &c, ask("phone"), "act:shoe:Gift it", NOW);
        assert_eq!(m.pending.as_ref().unwrap().effect, Effect::Unknown);
        assert!(
            task(&m, CONFIRM)
                .unwrap()
                .lines
                .iter()
                .any(|l| l.contains("can't tell"))
        );
    }

    #[test]
    fn the_composer_shows_the_question_only_where_it_was_asked() {
        use crate::compose::{Device, compose};
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW);
        let devs = [("phone", 1), ("tv", 2)].map(|(k, id)| Device { id, kind: k.into() });
        let s = compose(&m, &devs, NOW + 1);
        assert_eq!(s[0].leader, CONFIRM, "the question leads on the phone");
        assert!(s[1].leader != CONFIRM && s[1].rest.iter().all(|p| p.task != CONFIRM));
    }

    #[test]
    fn a_second_phone_cannot_answer_for_the_first() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW);
        let other = Asker {
            kind: "phone",
            id: 99,
        };
        assert!(!act(&mut m, &c, other, "act:confirm:Confirm", NOW + 1));
        assert!(m.pending.is_some(), "the question still stands");
    }

    #[test]
    fn a_yes_counts_only_for_the_facts_it_saw() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:shoe:Buy", NOW);
        // The shop changes the price while the question is up.
        m.tasks.iter_mut().find(|t| t.id == "shoe").unwrap().lines[0] = "₹9,499".into();
        assert!(act(
            &mut m,
            &c,
            ask("phone"),
            "act:confirm:Confirm",
            NOW + 1
        ));
        assert!(
            m.timeline.is_empty(),
            "nothing bought at a price never shown"
        );
        let q = task(&m, CONFIRM).expect("asked again");
        assert!(q.lines.iter().any(|l| l.contains("₹9,499")));
        assert!(act(
            &mut m,
            &c,
            ask("phone"),
            "act:confirm:Confirm",
            NOW + 2
        ));
        assert_eq!(m.timeline.len(), 1);
    }

    #[test]
    fn a_sent_message_offers_no_undo() {
        let (c, mut m) = (catalog(), opening("cab-ride", NOW));
        act(&mut m, &c, ask("phone"), "act:arun:Yes", NOW);
        assert_eq!(m.pending.as_ref().unwrap().effect, Effect::Send);
        act(&mut m, &c, ask("phone"), "act:confirm:Confirm", NOW + 1);
        assert!(task(&m, "arun").unwrap().actions.is_empty());
        assert!(!act(&mut m, &c, ask("phone"), "act:arun:Undo", NOW + 2));
    }
}

mod ai {
    #[test]
    fn only_this_machine_counts_as_local() {
        use crate::ai::is_local;
        assert!(is_local("http://localhost:11434"));
        assert!(is_local("http://127.0.0.1:11434/x"));
        assert!(is_local("http://localhost"));
        assert!(!is_local("http://localhost.example.com"));
        assert!(!is_local("http://127.0.0.1.example.com:80"));
        assert!(!is_local("https://localhost"), "https needs no exception");
        assert!(!is_local("http://example.com/localhost"));
    }

    use crate::ai::{KEEP_SECS, Ollama, leader_for, prompt, validate};
    use crate::compose::{Device, compose};
    use crate::replay::opening;

    const NOW: u64 = 1_000_000;

    fn kinds(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_model_sees_titles_and_timing_but_no_facts() {
        let m = opening("cab-ride", NOW);
        let p = prompt(&m, &kinds(&["phone", "tv"]), NOW);
        assert!(
            p.contains("id shoe: Feather Run 3") && p.contains("due in 10 min"),
            "{p}"
        );
        assert!(
            !p.contains("₹") && !p.contains("KA 01"),
            "no prices or plates: {p}"
        );
        assert!(
            !p.contains("arun"),
            "held tasks stay private until they come in"
        );
    }

    #[test]
    fn only_suggestions_the_rules_allow_are_kept() {
        let m = opening("cab-ride", NOW);
        let answer = r#"{"leaders": {"phone": "reel", "watch": "shoe", "tv": "arun",
            "toaster": "ride", "laptop": "nothing"}, "why": "rest\u0007 before the run"}"#;
        let s = validate(answer, &m, &kinds(&["phone", "tv", "watch", "laptop"]), NOW).unwrap();
        assert_eq!(s.leaders, [("phone".to_string(), "reel")]);
        assert_eq!(s.why, "rest before the run", "control characters dropped");
        assert!(validate("not json", &m, &kinds(&["phone"]), NOW).is_none());
        assert!(
            validate(
                r#"{"leaders":{"watch":"shoe"}}"#,
                &m,
                &kinds(&["watch"]),
                NOW
            )
            .is_none()
        );
    }

    #[test]
    fn a_suggestion_leads_until_the_person_or_time_says_otherwise() {
        let mut m = opening("cab-ride", NOW);
        let d = [Device {
            id: 1,
            kind: "phone".into(),
        }];
        let lead = |m: &crate::moment::Moment, t| compose(m, &d, t)[0].leader;
        assert_eq!(lead(&m, NOW), "shoe", "the rules alone");
        m.suggestion = validate(
            r#"{"leaders":{"phone":"reel"}}"#,
            &m,
            &kinds(&["phone"]),
            NOW,
        );
        assert_eq!(lead(&m, NOW + 1), "reel", "the suggestion leads");
        assert_eq!(lead(&m, NOW + KEEP_SECS + 1), "shoe", "and expires");
        m.apply_input("phone", "touch:ride", NOW + 2);
        assert_eq!(
            lead(&m, NOW + 3),
            "ride",
            "the person's touch beats the model"
        );
        assert!(leader_for(&m, "phone", NOW + 3).is_none());
    }

    #[test]
    fn a_now_level_task_beats_any_suggestion() {
        let mut m = opening("evening", NOW);
        m.suggestion = validate(r#"{"leaders":{"tv":"cricket"}}"#, &m, &kinds(&["tv"]), NOW);
        assert!(m.suggestion.is_some());
        m.tasks
            .iter_mut()
            .find(|t| t.id == "dinner")
            .unwrap()
            .now_level = true;
        m.tasks.iter_mut().find(|t| t.id == "dinner").unwrap().fits = vec![];
        let d = [Device {
            id: 1,
            kind: "tv".into(),
        }];
        assert_eq!(compose(&m, &d, NOW + 1)[0].leader, "dinner");
    }

    #[test]
    fn the_key_and_body_go_to_curl_quoted_on_stdin() {
        let o = Ollama {
            url: "https://models.example".into(),
            model: "llama3.2".into(),
            key: Some("s3cr\"t".into()),
            every: 30,
        };
        let c = o.curl_config(r#"{"a":"b\n"}"#);
        assert!(
            c.contains("url = \"https://models.example/api/chat\""),
            "{c}"
        );
        assert!(
            c.contains("header = \"Authorization: Bearer s3cr\\\"t\""),
            "{c}"
        );
        assert!(c.contains(r#"data-binary = "{\"a\":\"b\\n\"}""#), "{c}");
    }
}

mod pairing {
    #[test]
    fn pairing_sits_beside_the_link() {
        assert_eq!(crate::pairing::address("0.0.0.0:7879"), "0.0.0.0:7878");
        assert_eq!(crate::pairing::address("127.0.0.1:9000"), "127.0.0.1:7878");
    }
}

mod space {
    use crate::moment::Task;
    use crate::space::{DONE_SHOWN, shares};

    fn task(id: &'static str, importance: u32) -> Task {
        Task::new(id, id, 0, importance)
    }

    #[test]
    fn shares_fill_the_screen_and_follow_urgency() {
        let now = 1_000;
        let (a, b, mut c) = (task("a", 6), task("b", 3), task("c", 3));
        let s = shares(&[&a, &b, &c], "phone", now);
        assert_eq!(s.iter().map(|&x| x as u32).sum::<u32>(), 100);
        assert!(s[0] > s[1], "the leader gets the most");
        // A deadline closing in makes an activity bigger.
        c.deadline = Some(now + 30);
        let s2 = shares(&[&a, &b, &c], "phone", now);
        assert!(s2[2] > s[2]);
    }

    #[test]
    fn only_what_fits_is_shown() {
        let ts: Vec<Task> = (0..9)
            .map(|i| {
                task(
                    ["a", "b", "c", "d", "e", "f", "g", "h", "i"][i],
                    9 - i as u32,
                )
            })
            .collect();
        let refs: Vec<&Task> = ts.iter().collect();
        let s = shares(&refs, "phone", 0);
        assert_eq!(
            s.iter().filter(|&&x| x > 0).count(),
            4,
            "a person follows four"
        );
        assert_eq!(
            &s[4..],
            &[0, 0, 0, 0, 0],
            "the least important wait off screen"
        );
        assert_eq!(
            shares(&refs, "watch", 0).iter().filter(|&&x| x > 0).count(),
            1
        );
    }

    #[test]
    fn finished_activities_shrink_then_step_aside() {
        let now = 1_000;
        let (a, mut done) = (task("a", 3), task("done", 9));
        done.done_at = Some(now);
        let s = shares(&[&a, &done], "phone", now + 1);
        assert!(s[1] > 0 && s[1] < s[0], "still shown, small");
        let s = shares(&[&a, &done], "phone", now + DONE_SHOWN);
        assert_eq!(s, vec![100, 0], "gone; the others take its space");
        // While it can still be undone it keeps a thin strip, even on a full screen.
        done.actions = vec![crate::actions::UNDO];
        let others: Vec<Task> = ["b", "c", "d", "e", "f"]
            .iter()
            .map(|id| task(id, 5))
            .collect();
        let mut all: Vec<&Task> = vec![&a];
        all.extend(&others);
        all.push(&done);
        let s = shares(&all, "phone", now + DONE_SHOWN);
        assert!(s[6] > 0 && s[6] < 10, "{s:?}");
        assert_eq!(s.iter().filter(|&&x| x > 0).count(), 4);
        assert!(s[0] > 0, "the leader stays too");
    }
}

mod scene {
    use crate::moment::Task;
    use crate::scene::parts;
    use crate::weave::notes;
    use fabric_link::Role;

    const NOW: u64 = 10_000;

    fn task(id: &'static str, form: &'static str) -> Task {
        let mut t = Task::new(id, id, 0, 3);
        t.form = form;
        t
    }

    fn roles(ts: &[&Task], shares: &[u8]) -> Vec<Option<Role>> {
        parts(ts, shares)
            .into_iter()
            .map(|p| p.map(|p| p.role))
            .collect()
    }

    #[test]
    fn the_leader_leads_and_each_other_holds_a_level() {
        let (lead, big, small, music) = (
            task("ride", "trip"),
            task("standup", "agenda"),
            task("weather", "info"),
            task("music", "audio"),
        );
        let hidden = task("feed", "social");
        let r = roles(&[&lead, &big, &small, &music, &hidden], &[50, 30, 8, 12, 0]);
        assert_eq!(
            r,
            vec![
                Some(Role::Lead),
                Some(Role::Large),
                Some(Role::Small),
                Some(Role::Ambient),
                None
            ]
        );
        let mut ask = task(crate::actions::CONFIRM, "");
        ask.actions = vec!["Confirm", "Cancel"];
        assert_eq!(
            roles(&[&lead, &ask], &[90, 7])[1],
            Some(Role::Large),
            "an answer owed stays clear"
        );
    }

    #[test]
    fn smaller_means_fewer_pieces_and_time_only_with_a_real_deadline() {
        use crate::scene::{Part, pieces};
        let mut ride = task("ride", "trip");
        ride.image = "driver";
        ride.lines = vec!["KA 01".into()];
        ride.actions = vec!["Call"];
        ride.due_in(NOW, 240);
        let at = |role| Part { role, near: None };
        let lead = pieces(&ride, &at(Role::Lead), NOW);
        let large = pieces(&ride, &at(Role::Large), NOW);
        let small = pieces(&ride, &at(Role::Small), NOW);
        assert!(
            lead.len() > large.len() && large.len() > small.len(),
            "{lead:?} {large:?} {small:?}"
        );
        assert_eq!(
            small,
            vec!["time", "title", "map"],
            "a small ride is its arrival time and where the car is"
        );
        // No deadline, no time piece: nothing invents a clock.
        let mut post = task("feed", "social");
        post.pieces = vec!["time", "title", "facts"];
        post.lines = vec!["Neha ran 10K".into()];
        assert!(!pieces(&post, &at(Role::Large), NOW).contains(&"time"));
    }

    #[test]
    fn urgency_rises_in_place_from_general_facts() {
        use crate::scene::heat;
        let m = crate::moment::Moment::default();
        let lead = task("reel", "media");
        let mut ride = task("ride", "trip");
        ride.due_in(NOW, 600);
        let far = heat(&ride, &m, &lead, NOW);
        let near = heat(&ride, &m, &lead, NOW + 540);
        assert!(near > far && far > 0, "{far} {near}");
        let plain = task("feed", "social");
        assert_eq!(heat(&plain, &m, &lead, NOW), 0, "nothing urgent, no heat");
        let mut alert = task("family", "message");
        alert.now_level = true;
        assert_eq!(heat(&alert, &m, &lead, NOW), 100);
    }

    #[test]
    fn the_screen_changes_in_clear_steps_and_the_person_wins_at_once() {
        use crate::calm::{Calm, DWELL, GLIDE, Slot};
        let mut m = crate::moment::Moment {
            tasks: vec![task("a", ""), task("b", ""), task("c", "")],
            ..Default::default()
        };
        let slot = |id, role, share| Slot { id, role, share };
        let shape = |v: &[Slot]| v.iter().map(|s| (s.id, s.role)).collect::<Vec<_>>();
        let first = vec![slot("a", Role::Lead, 60), slot("b", Role::Small, 40)];
        let swapped = vec![slot("b", Role::Lead, 60), slot("a", Role::Small, 40)];
        let mut calm = Calm::default();
        assert_eq!(calm.settle(first.clone(), &m, NOW), first);
        // Sizes follow priority, a little each second, without anything changing place.
        let creep = vec![slot("a", Role::Lead, 58), slot("b", Role::Small, 42)];
        assert_eq!(calm.settle(creep.clone(), &m, NOW + 1), creep);
        let jump = vec![slot("a", Role::Lead, 30), slot("b", Role::Small, 70)];
        let glided = calm.settle(jump, &m, NOW + 2);
        assert_eq!(glided[0].share, 58 - GLIDE);
        assert_eq!(glided[1].share, 42 + GLIDE);
        // A new arrangement waits until it has held.
        assert_eq!(
            shape(&calm.settle(swapped.clone(), &m, NOW + 3)),
            shape(&first)
        );
        let wait = calm.settle(swapped.clone(), &m, NOW + 3 + DWELL - 1);
        assert_eq!(shape(&wait), shape(&first));
        assert_eq!(calm.settle(swapped.clone(), &m, NOW + 3 + DWELL), swapped);
        // Flipping back and forth never changes the arrangement.
        for k in 0..20 {
            let want = if k % 2 == 0 {
                first.clone()
            } else {
                swapped.clone()
            };
            assert_eq!(
                shape(&calm.settle(want, &m, NOW + 100 + k)),
                shape(&swapped)
            );
        }
        // The person touching something changes it at once.
        m.last_activity = Some(NOW + 200);
        let touched = vec![slot("c", Role::Lead, 70), slot("b", Role::Small, 30)];
        assert_eq!(calm.settle(touched.clone(), &m, NOW + 200), touched);
    }

    #[test]
    fn activities_keep_their_places_and_only_the_change_moves() {
        use crate::calm::{Calm, Slot};
        let mut m = crate::moment::Moment {
            tasks: ["a", "b", "c", "d", "e"].map(|id| task(id, "")).to_vec(),
            ..Default::default()
        };
        let s = |id| Slot {
            id,
            role: Role::Small,
            share: 20,
        };
        let lead = |id| Slot {
            id,
            role: Role::Lead,
            share: 40,
        };
        let ids = |v: Vec<Slot>| v.into_iter().map(|s| s.id).collect::<Vec<_>>();
        let mut calm = Calm::default();
        let mut at = |want: Vec<Slot>, t: u64, calm: &mut Calm| {
            m.last_activity = Some(t); // each step at once, as after a touch
            ids(calm.settle(want, &m, t))
        };
        assert_eq!(
            at(vec![lead("a"), s("b"), s("c"), s("d")], NOW, &mut calm),
            ["a", "b", "c", "d"]
        );
        // A rank change among the others moves nobody.
        assert_eq!(
            at(vec![lead("a"), s("d"), s("c"), s("b")], NOW + 1, &mut calm),
            ["a", "b", "c", "d"]
        );
        // A newcomer takes the place of the one it replaces.
        assert_eq!(
            at(vec![lead("a"), s("b"), s("e"), s("d")], NOW + 2, &mut calm),
            ["a", "b", "e", "d"]
        );
        // A new leader and the old one swap places; the rest hold still.
        assert_eq!(
            at(vec![lead("d"), s("a"), s("b"), s("e")], NOW + 3, &mut calm),
            ["d", "b", "e", "a"]
        );
    }

    #[test]
    fn what_the_person_uses_keeps_the_lead_until_an_alert() {
        use crate::compose::{Device, compose};
        let d = [Device {
            id: 1,
            kind: "phone".into(),
        }];
        let mut m = crate::replay::opening("morning", NOW);
        m.apply_input("phone", "touch:reel", NOW);
        // Minutes later the ride is close, but the reel the person is watching stays.
        assert_eq!(compose(&m, &d, NOW + 120)[0].leader, "reel");
        let ride = m.tasks.iter_mut().find(|t| t.id == "ride").unwrap();
        ride.now_level = true;
        assert_eq!(
            compose(&m, &d, NOW + 121)[0].leader,
            "ride",
            "arrival breaks in"
        );
    }

    #[test]
    fn what_the_stage_features_joins_it_with_a_line_saying_so() {
        let mut reel = task("reel", "media");
        reel.mentions = vec!["feather-run-3"];
        let mut shoe = task("shoe", "product");
        shoe.about = vec!["feather-run-3"];
        shoe.keywords = vec!["shoe"];
        let p = parts(&[&reel, &shoe], &[70, 30]);
        assert_eq!(p[1].as_ref().unwrap().near, Some("reel"));
        let n = notes(&[&reel, &shoe], NOW);
        assert_eq!(n["shoe"], "The shoe in this video.");
        // Once bought, it no longer joins the video.
        shoe.done_at = Some(NOW);
        assert_eq!(
            parts(&[&reel, &shoe], &[70, 30])[1].as_ref().unwrap().near,
            None
        );
        assert!(!notes(&[&reel, &shoe], NOW).contains_key("shoe"));
    }

    #[test]
    fn lines_follow_the_moment() {
        let mut reel = task("reel", "media");
        reel.title = "10K pacing".into();
        reel.last_touch = Some(NOW - 10);
        let music = task("music", "audio");
        let n = notes(&[&reel, &music], NOW);
        assert_eq!(n["music"], "Lowered while 10K pacing plays");
        // When something else leads, the video waits and the music is left alone.
        let mut ride = task("ride", "trip");
        ride.due_in(NOW, 600);
        let mut standup = task("standup", "agenda");
        standup.due_in(NOW, 1080);
        let n = notes(&[&ride, &reel, &music, &standup], NOW);
        assert_eq!(n["reel"], "Paused where you left it, kept for later");
        assert!(!n.contains_key("music"));
        assert_eq!(n["standup"], "You arrive 8 min before it starts");
    }

    #[test]
    fn every_scene_moment_has_one_stage_and_sends_its_pictures_once() {
        use crate::compose::{Device, compose};
        let d = [Device {
            id: 1,
            kind: "phone".into(),
        }];
        let m = crate::replay::opening("morning", NOW);
        let s = compose(&m, &d, NOW);
        let screen = crate::hub::to_link(&s[0], "phone", &m, NOW);
        let all: Vec<_> = std::iter::once(&screen.leader)
            .chain(&screen.rest)
            .collect();
        let stages = all
            .iter()
            .filter(|i| i.share > 0 && Role::of(i.role) == Role::Lead)
            .count();
        assert_eq!(stages, 1);
        for i in all.iter().filter(|i| !i.image.is_empty()) {
            let data = crate::images::get(&i.image).expect("a bundled picture");
            assert!(
                fabric_render::image::decode(data).is_some(),
                "{} decodes",
                i.image
            );
        }
    }
}
