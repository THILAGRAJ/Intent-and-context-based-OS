use super::describe::{DataClass, Effect, Invalid, model_may_see, validate};
use super::json::Json;
use super::*;
use std::cell::RefCell;

/// Answers recorded from the real services, keyed by host.
struct Recorded {
    asked: RefCell<Vec<String>>,
}

impl Fetch for Recorded {
    fn get(&self, url: &str) -> Result<String, String> {
        self.asked.borrow_mut().push(url.into());
        let body = if url.contains("open-meteo") {
            r#"{"latitude":12.94,"longitude":77.62,"current_units":{"temperature_2m":"°C"},
               "current":{"time":"2026-11-18T09:15","temperature_2m":24.4,"weather_code":61},
               "hourly":{"precipitation_probability":[20,55,40]}}"#
        } else if url.contains("project-osrm") {
            r#"{"code":"Ok","routes":[{"legs":[{"summary":"","weight":712.3,"duration":701.9,
               "steps":[],"distance":6120.5}],"weight_name":"routability","weight":712.3,
               "duration":701.9,"distance":6120.5}],"waypoints":[]}"#
        } else if url.contains("themealdb") {
            r#"{"meals":[{"idMeal":"52795","strMeal":"Chicken Handi","strCategory":"Chicken",
               "strInstructions":"Take a large pot or wok.\r\nHeat oil and add the onions. Fry until golden.\r\nStir in the cream, simmer 6 min."}]}"#
        } else {
            return Err("unknown host".into());
        };
        Ok(body.into())
    }
}

fn recorded() -> Recorded {
    Recorded {
        asked: RefCell::new(vec![]),
    }
}

const FROM: Place = Place {
    lat: 12.9716,
    lon: 77.6412,
};
const TO: Place = Place {
    lat: 12.9352,
    lon: 77.6245,
};

#[test]
fn json_reads_what_the_services_send() {
    let j =
        Json::parse(r#"{"a":[1,-2.5e1,"x\u00e9\ud83d\ude00\n"],"b":{"c":null,"d":true}}"#).unwrap();
    assert_eq!(j.get("a").unwrap().at(1).unwrap().num(), Some(-25.0));
    assert_eq!(j.get("a").unwrap().at(2).unwrap().str(), Some("xé😀\n"));
    assert_eq!(j.get("b").unwrap().get("c"), Some(&Json::Null));
    for bad in [
        "",
        "{",
        "[1,]",
        r#"{"a" 1}"#,
        "nul",
        "\"\\ud800\"",
        "1 2",
        "\"a\nb\"",
    ] {
        assert_eq!(Json::parse(bad), None, "{bad:?}");
    }
    let deep = "[".repeat(10_000);
    assert_eq!(
        Json::parse(&deep),
        None,
        "deep nesting is refused, not a crash"
    );
}

#[test]
fn weather_from_open_meteo() {
    let f = recorded();
    let u = Weather { at: TO }.update(&f).unwrap();
    assert_eq!(u.title.as_deref(), Some("Rain at the office, 24°C"));
    assert_eq!(u.lines, ["55% chance of rain in the next 3 hours"]);
    let url = &f.asked.borrow()[0];
    assert!(
        url.contains("latitude=12.94&longitude=77.62"),
        "coarse: {url}"
    );
    assert!(!url.contains("12.9352"), "exact place never leaves the hub");
}

#[test]
fn ride_time_from_osrm_and_fare_from_the_mock() {
    let f = recorded();
    let u = Ride { from: FROM, to: TO }.update(&f).unwrap();
    assert_eq!(u.due_in, Some(701));
    assert_eq!(u.lines[0], "12 min · KA 01 AB 4321 · Ravi");
    assert_eq!(u.lines[1], "Fare ₹195 · 6.1 km");
    assert!(f.asked.borrow()[0].contains("driving/77.64,12.97;77.62,12.94"));
}

#[test]
fn recipe_steps_from_themealdb() {
    let f = recorded();
    let mut r = Recipe {
        dish: "Chicken Handi; rm -rf /".into(),
    };
    let u = r.update(&f).unwrap();
    assert_eq!(u.title.as_deref(), Some("Chicken Handi"));
    assert_eq!(u.lines, ["4 steps · first: Take a large pot or wok"]);
    let url = &f.asked.borrow()[0];
    assert!(url.ends_with("s=Chicken%20Handi%20rm%20rf%20"), "{url}");
}

#[test]
fn groceries_come_closer_and_arrive() {
    let mut g = Groceries { minutes_away: 1 };
    let f = recorded();
    assert_eq!(g.update(&f).unwrap().due_in, Some(60));
    let at_door = g.update(&f).unwrap();
    assert_eq!(at_door.title.as_deref(), Some("Groceries at the door"));
    assert!(
        at_door.lines.iter().any(|l| l.contains("swapped")),
        "swaps must show"
    );
}

#[test]
fn a_failed_request_is_an_error_not_a_crash() {
    struct Down;
    impl Fetch for Down {
        fn get(&self, _: &str) -> Result<String, String> {
            Err("offline".into())
        }
    }
    for mut c in standard(FROM, TO) {
        if c.description().app != "Groceries" {
            assert!(c.update(&Down).is_err());
        }
    }
    struct Junk;
    impl Fetch for Junk {
        fn get(&self, _: &str) -> Result<String, String> {
            Ok("<html>busy</html>".into())
        }
    }
    assert!(Weather { at: TO }.update(&Junk).is_err());
}

#[test]
fn every_description_is_valid_and_effects_only_get_stricter() {
    for c in standard(FROM, TO) {
        let d = validate(c.description()).unwrap();
        assert!(
            model_may_see(&d),
            "{}: no Health data in the demo apps",
            d.app
        );
        let effect = |name: &str| d.actions.iter().find(|a| a.name == name).map(|a| a.effect);
        match d.app {
            "Ride" => {
                assert_eq!(effect("Tip"), Some(Effect::Money), "tip costs money");
                assert_eq!(effect("Share trip"), Some(Effect::Share));
            }
            "Groceries" => assert_eq!(effect("Unlock door"), Some(Effect::Money)),
            _ => {}
        }
    }
    let mut bad = Ride { from: FROM, to: TO }.description();
    bad.must_show.push("licence");
    assert_eq!(
        validate(bad).unwrap_err(),
        Invalid::MustShowUnknown("licence")
    );
    let mut odd = Weather { at: TO }.description();
    odd.actions.push(describe::Action {
        name: "Do it",
        capability: "something-new",
        effect: Effect::None,
    });
    let odd = validate(odd).unwrap();
    assert_eq!(odd.actions[0].effect, Effect::Unknown, "unknown asks first");
    let mut health = Weather { at: TO }.description();
    health.fields[0].class = DataClass::Health;
    assert!(!model_may_see(&health));
}

#[test]
fn places_parse_and_are_checked() {
    assert_eq!(
        Place::parse(" 12.97, 77.64"),
        Some(Place {
            lat: 12.97,
            lon: 77.64
        })
    );
    assert_eq!(Place::parse("91,0"), None);
    assert_eq!(Place::parse("twelve,77"), None);
}

#[test]
fn updates_land_on_the_moment() {
    let now = 1_000_000;
    let mut m = crate::replay::opening("cab-ride", now);
    let u = Ride { from: FROM, to: TO }.update(&recorded()).unwrap();
    assert!(m.apply(&u, now));
    let ride = m.tasks.iter().find(|t| t.id == "ride").unwrap();
    assert_eq!(ride.deadline, Some(now + 701));
    assert_eq!(ride.window, 14 * 60, "the bar keeps its full length");
    let dinner = Recipe { dish: "x".into() }.update(&recorded()).unwrap();
    assert!(!m.apply(&dinner, now), "no dinner in the cab ride");
    let mut evening = crate::replay::opening("evening", now);
    assert!(evening.apply(&dinner, now));
}

#[test]
fn missing_weather_code_says_weather_not_clear() {
    struct NoCode;
    impl Fetch for NoCode {
        fn get(&self, _: &str) -> Result<String, String> {
            Ok(r#"{"current":{"temperature_2m":21.0}}"#.into())
        }
    }
    let u = Weather { at: TO }.update(&NoCode).unwrap();
    assert_eq!(u.title.as_deref(), Some("Weather at the office, 21°C"));
}
