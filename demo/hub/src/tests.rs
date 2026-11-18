mod composer {
    use crate::compose::{Device, Screen, compose};
    use crate::moment::{Moment, cab_ride};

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

    #[test]
    fn cab_ride_phone_and_watch() {
        let m = cab_ride(NOW);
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
        let mut m = cab_ride(NOW);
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
        let mut m = cab_ride(NOW);
        m.tasks[5].now_level = true;
        let d = devs(&["phone", "tv", "watch"]);
        let s = compose(&m, &d, NOW);
        check_invariants(&m, &d, &s);
        assert!(s.iter().all(|s| s.leader == "music"));
    }

    #[test]
    fn an_expired_deadline_steps_aside() {
        let m = cab_ride(NOW);
        let d = devs(&["phone"]);
        let later = NOW + 11 * 60;
        let s = compose(&m, &d, later);
        assert_ne!(s[0].leader, "shoe", "the order window closed a minute ago");
        assert_eq!(s[0].leader, "ride", "arrival is 3 minutes away");
    }

    #[test]
    fn a_held_now_level_task_still_breaks_through() {
        let mut m = cab_ride(NOW);
        let arun = m.tasks.iter_mut().find(|t| t.id == "arun").unwrap();
        arun.now_level = true;
        let s = compose(&m, &devs(&["phone", "watch"]), NOW);
        assert!(s.iter().all(|s| s.leader == "arun"));
        assert_eq!(s[0].held, 0);
    }

    #[test]
    fn link_screen_carries_deadline_window_and_pointers() {
        let m = cab_ride(NOW);
        let s = compose(&m, &devs(&["phone", "tv"]), NOW);
        let phone = crate::hub::to_link(&s[0], &m, NOW + 60);
        assert_eq!(phone.leader.id, "shoe");
        assert_eq!(phone.leader.deadline_in, Some(540));
        assert_eq!(phone.leader.window, 600);
        assert!(phone.rest.iter().any(|i| i.leads_on == "tv"));
        assert_eq!(phone.held, 1);
    }

    #[test]
    fn same_inputs_same_screens() {
        let m = cab_ride(NOW);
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
            let mut m = cab_ride(NOW);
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
    use crate::moment::cab_ride;

    const NOW: u64 = 1_000_000;

    #[test]
    fn arun_waits_while_the_shoes_are_being_chosen() {
        let mut m = cab_ride(NOW);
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
        let mut m = cab_ride(NOW);
        m.busy_until = None;
        m.apply_input("phone", "touch:reel", NOW + 100);
        assert!(!at_break(&m, NOW + 100 + QUIET - 1));
        assert!(at_break(&m, NOW + 100 + QUIET));
    }

    #[test]
    fn words_that_match_no_task_still_count_as_activity() {
        let mut m = cab_ride(NOW);
        m.busy_until = None;
        assert!(!m.apply_input("phone", "hmm, let me think", NOW + 100));
        assert!(!at_break(&m, NOW + 100 + QUIET - 1));
    }

    #[test]
    fn a_deadline_about_to_fall_due_keeps_the_gate_shut() {
        let mut m = cab_ride(NOW);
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
    use crate::actions::{ASK_SECS, CONFIRM, Decision, UNDO, UNDO_SECS, act, decide, expire};
    use crate::apps::{catalog, describe::Effect};
    use crate::moment::{Moment, cab_ride, evening};

    const NOW: u64 = 1_000_000;

    fn task<'a>(m: &'a Moment, id: &str) -> Option<&'a crate::moment::Task> {
        m.tasks.iter().find(|t| t.id == id)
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
        let (c, mut m) = (catalog(), cab_ride(NOW));
        assert!(act(&mut m, &c, "phone", "act:shoe:Buy", NOW));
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
        assert!(!act(&mut m, &c, "tv", "act:confirm:Confirm", NOW + 1));
        assert!(act(&mut m, &c, "phone", "act:confirm:Confirm", NOW + 2));
        let shoe = task(&m, "shoe").unwrap();
        assert_eq!(shoe.title, "Ordered: Feather Run 3");
        assert_eq!(shoe.actions, [UNDO]);
        assert!(task(&m, CONFIRM).is_none());
        assert_eq!(m.timeline.len(), 1);
        assert_eq!(m.timeline[0].effect, Effect::Money);
    }

    #[test]
    fn cancel_and_expiry_do_nothing() {
        let (c, mut m) = (catalog(), cab_ride(NOW));
        act(&mut m, &c, "phone", "act:arun:Yes", NOW);
        assert!(act(&mut m, &c, "phone", "act:confirm:Cancel", NOW + 1));
        assert!(m.timeline.is_empty() && m.pending.is_none());
        act(&mut m, &c, "phone", "act:shoe:Buy", NOW + 2);
        expire(&mut m, NOW + 2 + ASK_SECS + 1);
        assert!(task(&m, CONFIRM).is_none() && m.pending.is_none());
        assert!(!act(&mut m, &c, "phone", "act:confirm:Confirm", NOW + 100));
        assert!(m.timeline.is_empty(), "a late yes buys nothing");
    }

    #[test]
    fn actions_without_effect_run_at_once_and_undo_restores() {
        let (c, mut m) = (catalog(), cab_ride(NOW));
        assert!(act(&mut m, &c, "tv", "act:reel:Play", NOW));
        assert!(task(&m, CONFIRM).is_none(), "playing needs no question");
        assert_eq!(task(&m, "reel").unwrap().title, "Done: Play");
        assert!(act(&mut m, &c, "tv", "act:reel:Undo", NOW + 10));
        let reel = task(&m, "reel").unwrap();
        assert_eq!(reel.title, "10K pacing");
        assert_eq!(reel.actions, ["Play"]);
        assert!(m.timeline[0].undone);
        assert!(
            !act(&mut m, &c, "tv", "act:reel:Undo", NOW + 11),
            "undo once"
        );
    }

    #[test]
    fn undo_stops_after_five_minutes() {
        let (c, mut m) = (catalog(), evening(NOW));
        act(&mut m, &c, "tablet", "act:groceries:Unlock door", NOW);
        act(&mut m, &c, "tablet", "act:confirm:Confirm", NOW + 1);
        assert_eq!(
            task(&m, "groceries").unwrap().title,
            "Door unlocked for the rider"
        );
        expire(&mut m, NOW + 2 + UNDO_SECS);
        assert!(task(&m, "groceries").unwrap().actions.is_empty());
        assert!(!act(
            &mut m,
            &c,
            "tablet",
            "act:groceries:Undo",
            NOW + 2 + UNDO_SECS
        ));
    }

    #[test]
    fn screens_cannot_invent_actions_or_tasks() {
        let (c, mut m) = (catalog(), cab_ride(NOW));
        assert!(!act(&mut m, &c, "phone", "act:shoe:Delete everything", NOW));
        assert!(!act(&mut m, &c, "phone", "act:nothing:Buy", NOW));
        assert!(
            !act(&mut m, &c, "phone", "act:confirm:Confirm", NOW),
            "nothing to confirm"
        );
        assert!(!act(&mut m, &c, "phone", "shoe:Buy", NOW));
        assert!(m.timeline.is_empty());
    }

    #[test]
    fn an_action_no_description_knows_asks_first() {
        let (c, mut m) = (catalog(), cab_ride(NOW));
        let shoe = m.tasks.iter_mut().find(|t| t.id == "shoe").unwrap();
        shoe.actions.push("Gift it");
        act(&mut m, &c, "phone", "act:shoe:Gift it", NOW);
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
        let (c, mut m) = (catalog(), cab_ride(NOW));
        act(&mut m, &c, "phone", "act:shoe:Buy", NOW);
        let devs = [("phone", 1), ("tv", 2)].map(|(k, id)| Device { id, kind: k.into() });
        let s = compose(&m, &devs, NOW + 1);
        assert_eq!(s[0].leader, CONFIRM, "the question leads on the phone");
        assert!(s[1].leader != CONFIRM && s[1].rest.iter().all(|p| p.task != CONFIRM));
    }
}
