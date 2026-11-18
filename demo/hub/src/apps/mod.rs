//! App connections (stage D7): live data for tasks in the Moment from existing services,
//! each described by an app description (`describe`). Weather (Open-Meteo), drive time
//! (OSRM) and recipes (TheMealDB) are real public services; the ride and the grocery
//! delivery are mocks, because no free real services exist for them.
//!
//! Requests go over HTTPS through `curl` (audited TLS) until Fabric's own transport exists.
//! Only coarse place coordinates (two decimals, about 1 km) leave the hub, and only to the
//! public services named here.

pub mod describe;
pub mod json;

use describe::{Action, DataClass, Description, Effect, Field};
use json::Json;

/// Gets a URL's body. Real requests in the hub; recorded answers in tests.
pub trait Fetch {
    fn get(&self, url: &str) -> Result<String, String>;
}

pub struct Curl;

impl Fetch for Curl {
    fn get(&self, url: &str) -> Result<String, String> {
        let out = std::process::Command::new("curl")
            .args([
                "-sfL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "8",
                "--max-filesize",
            ])
            .arg("1000000")
            .arg(url)
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        if !out.status.success() {
            return Err(format!("{url}: curl exit {}", out.status));
        }
        String::from_utf8(out.stdout).map_err(|_| "not UTF-8".into())
    }
}

/// A place, to two decimals so a request reveals the area, not the address.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
}

impl Place {
    pub fn parse(s: &str) -> Option<Place> {
        let (a, b) = s.split_once(',')?;
        let (lat, lon) = (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?);
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
            .then_some(Place { lat, lon })
    }

    fn coarse(v: f64) -> String {
        format!("{:.2}", v)
    }
}

/// New facts for one task in the Moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub task: &'static str,
    pub title: Option<String>,
    pub lines: Vec<String>,
    /// Seconds from now to the task's deadline, if this update sets one.
    pub due_in: Option<u64>,
}

pub trait Connector: Send {
    fn description(&self) -> Description;
    fn update(&mut self, f: &dyn Fetch) -> Result<Update, String>;
}

fn field(name: &'static str, class: DataClass) -> Field {
    Field { name, class }
}

fn action(name: &'static str, capability: &'static str, effect: Effect) -> Action {
    Action {
        name,
        capability,
        effect,
    }
}

fn answer(body: &str) -> Result<Json, String> {
    Json::parse(body).ok_or_else(|| "unreadable answer".into())
}

/// Weather where the person is heading (Open-Meteo, no key needed).
pub struct Weather {
    pub at: Place,
}

pub fn weather_words(code: u32) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Partly cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "Weather",
    }
}

impl Connector for Weather {
    fn description(&self) -> Description {
        Description {
            app: "Weather",
            source: "Open-Meteo",
            fields: vec![
                field("temperature", DataClass::Public),
                field("conditions", DataClass::Public),
                field("rain chance", DataClass::Public),
            ],
            importance: 1,
            refresh: 900,
            must_show: vec![],
            actions: vec![],
            ai_written: true,
        }
    }

    fn update(&mut self, f: &dyn Fetch) -> Result<Update, String> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
             &current=temperature_2m,weather_code&hourly=precipitation_probability\
             &forecast_hours=3&timezone=auto",
            Place::coarse(self.at.lat),
            Place::coarse(self.at.lon)
        );
        let j = answer(&f.get(&url)?)?;
        let cur = j.get("current").ok_or("no current weather")?;
        let temp = cur
            .get("temperature_2m")
            .and_then(Json::num)
            .ok_or("no temperature")?;
        // A missing or odd code says just "Weather", never a guess such as "Clear".
        let words = cur
            .get("weather_code")
            .and_then(Json::num)
            .filter(|c| *c >= 0.0 && c.fract() == 0.0)
            .map_or("Weather", |c| weather_words(c as u32));
        let rain = (0..3)
            .filter_map(|i| {
                j.get("hourly")?
                    .get("precipitation_probability")?
                    .at(i)?
                    .num()
            })
            .fold(0.0f64, f64::max);
        Ok(Update {
            task: "weather",
            title: Some(format!("{} at the office, {}°C", words, temp.round())),
            lines: vec![format!(
                "{}% chance of rain in the next 3 hours",
                rain.round()
            )],
            due_in: None,
        })
    }
}

/// The ride: a mock ride service for the driver and fare, with the drive time from OSRM.
pub struct Ride {
    pub from: Place,
    pub to: Place,
}

impl Connector for Ride {
    fn description(&self) -> Description {
        Description {
            app: "Ride",
            source: "mock ride service, drive time from OSRM",
            fields: vec![
                field("driver", DataClass::Personal),
                field("plate", DataClass::Personal),
                field("arrival", DataClass::Personal),
                field("fare", DataClass::Finance),
            ],
            importance: 5,
            refresh: 60,
            must_show: vec!["fare"],
            actions: vec![
                action("Share trip", "share-trip", Effect::Share),
                action("Call", "call", Effect::Send),
                action("Tip", "tip", Effect::None), // the capability makes this Money
            ],
            ai_written: false,
        }
    }

    fn update(&mut self, f: &dyn Fetch) -> Result<Update, String> {
        let url = format!(
            "https://router.project-osrm.org/route/v1/driving/{},{};{},{}?overview=false",
            Place::coarse(self.from.lon),
            Place::coarse(self.from.lat),
            Place::coarse(self.to.lon),
            Place::coarse(self.to.lat)
        );
        let j = answer(&f.get(&url)?)?;
        let route = j.get("routes").and_then(|r| r.at(0)).ok_or("no route")?;
        let secs = route
            .get("duration")
            .and_then(Json::num)
            .ok_or("no duration")?;
        let km = route.get("distance").and_then(Json::num).unwrap_or(0.0) / 1000.0;
        // The mock service: fare from distance, the same driver every time.
        let fare = 60.0 + km * 22.0;
        let mins = (secs / 60.0).ceil().max(1.0);
        Ok(Update {
            task: "ride",
            title: None,
            lines: vec![
                format!("{mins} min · KA 01 AB 4321 · Ravi"),
                format!("Fare ₹{:.0} · {km:.1} km", fare.round()),
            ],
            due_in: Some(secs.max(0.0) as u64),
        })
    }
}

/// Tonight's dinner idea and its steps (TheMealDB).
pub struct Recipe {
    pub dish: String,
}

/// A recipe's instructions as numbered steps.
pub fn steps(instructions: &str) -> Vec<String> {
    instructions
        .split(['\n', '\r'])
        .flat_map(|l| l.split(". "))
        .map(|s| s.trim().trim_end_matches('.').trim())
        .filter(|s| s.len() > 3 && !s.to_lowercase().starts_with("step"))
        .map(String::from)
        .collect()
}

impl Connector for Recipe {
    fn description(&self) -> Description {
        Description {
            app: "Recipes",
            source: "TheMealDB",
            fields: vec![
                field("dish", DataClass::Public),
                field("steps", DataClass::Public),
            ],
            importance: 3,
            refresh: 3600,
            must_show: vec![],
            actions: vec![action("Start cooking", "show", Effect::None)],
            ai_written: true,
        }
    }

    fn update(&mut self, f: &dyn Fetch) -> Result<Update, String> {
        let dish: String = self
            .dish
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
            .collect();
        let url = format!(
            "https://www.themealdb.com/api/json/v1/1/search.php?s={}",
            dish.replace(' ', "%20")
        );
        let j = answer(&f.get(&url)?)?;
        let meal = j.get("meals").and_then(|m| m.at(0)).ok_or("no such dish")?;
        let name = meal.get("strMeal").and_then(Json::str).ok_or("no name")?;
        let all = steps(
            meal.get("strInstructions")
                .and_then(Json::str)
                .unwrap_or(""),
        );
        let first = all.first().cloned().unwrap_or_default();
        Ok(Update {
            task: "dinner",
            title: Some(name.to_string()),
            lines: vec![format!("{} steps · first: {first}", all.len())],
            due_in: None,
        })
    }
}

/// Grocery delivery: a mock service whose rider gets closer each time it is asked.
pub struct Groceries {
    pub minutes_away: u64,
}

impl Connector for Groceries {
    fn description(&self) -> Description {
        Description {
            app: "Groceries",
            source: "mock grocery-delivery service",
            fields: vec![
                field("items", DataClass::Personal),
                field("arrival", DataClass::Personal),
                field("swaps", DataClass::Personal),
                field("total", DataClass::Finance),
            ],
            importance: 3,
            refresh: 60,
            must_show: vec!["swaps", "total"],
            actions: vec![
                action("Check the list", "show", Effect::None),
                action("Unlock door", "unlock", Effect::None), // the capability decides
            ],
            ai_written: false,
        }
    }

    fn update(&mut self, _: &dyn Fetch) -> Result<Update, String> {
        let m = self.minutes_away;
        self.minutes_away = m.saturating_sub(1);
        Ok(Update {
            task: "groceries",
            title: Some(if m == 0 {
                "Groceries at the door".into()
            } else {
                format!("Groceries in {m} min")
            }),
            lines: vec![
                "14 items · ₹1,240".into(),
                "Milk swapped for Amul, same price".into(),
            ],
            due_in: Some(m * 60),
        })
    }
}

/// Apps without live data in the demo, described so their actions can be checked.
fn mock_apps() -> Vec<Description> {
    let app = |app, source, fields, must_show, actions| Description {
        app,
        source,
        fields,
        importance: 3,
        refresh: 3600,
        must_show,
        actions,
        ai_written: true,
    };
    vec![
        app(
            "Shop",
            "mock shop",
            vec![
                field("item", DataClass::Public),
                field("price", DataClass::Finance),
            ],
            vec!["price"],
            vec![action("Buy", "order", Effect::Money)],
        ),
        app(
            "Messages",
            "mock messages",
            vec![field("message", DataClass::Personal)],
            vec![],
            vec![
                action("Yes", "message", Effect::Send),
                action("Suggest a time", "message", Effect::Send),
            ],
        ),
        app(
            "Videos",
            "mock videos",
            vec![field("video", DataClass::Public)],
            vec![],
            vec![action("Play", "play", Effect::None)],
        ),
        app(
            "Work",
            "mock calendar",
            vec![field("meeting", DataClass::Work)],
            vec![],
            vec![action("Read my update", "show", Effect::None)],
        ),
        app(
            "Music",
            "mock music",
            vec![field("song", DataClass::Public)],
            vec![],
            vec![],
        ),
        app(
            "Sports",
            "mock scores",
            vec![field("score", DataClass::Public)],
            vec![],
            vec![],
        ),
    ]
}

/// Every app description the hub knows, validated; one that fails is left out (and its
/// actions then count as unknown, so they always ask first).
pub fn catalog() -> Vec<Description> {
    let nowhere = Place { lat: 0.0, lon: 0.0 };
    standard(nowhere, nowhere)
        .iter()
        .map(|c| c.description())
        .chain(mock_apps())
        .filter_map(|d| describe::validate(d).ok())
        .collect()
}

/// What an app reports after it carried out an action (the demo's apps are mocks).
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub title: String,
    pub lines: Vec<String>,
}

pub fn carry_out(app: &str, action: &str, title: &str, lines: &[String]) -> Outcome {
    let first = lines.first().cloned().unwrap_or_default();
    let (title, lines) = match (app, action) {
        ("Shop", "Buy") => (
            format!("Ordered: {title}"),
            vec!["Arrives Friday, 6 to 8 pm".into(), first],
        ),
        ("Messages", reply) => (format!("Replied \"{reply}\""), vec![title.to_string()]),
        ("Ride", "Tip") => ("Tipped your driver ₹30".into(), vec![title.to_string()]),
        ("Ride", "Share trip") => ("Trip shared".into(), vec![title.to_string()]),
        ("Ride", "Call") => ("Calling your driver".into(), vec![title.to_string()]),
        ("Groceries", "Unlock door") => (
            "Door unlocked for the rider".into(),
            vec![title.to_string()],
        ),
        _ => (format!("Done: {action}"), lines.to_vec()),
    };
    Outcome { title, lines }
}

/// The connectors a hub runs, with places from FABRIC_FROM and FABRIC_TO ("lat,lon").
pub fn standard(from: Place, to: Place) -> Vec<Box<dyn Connector>> {
    vec![
        Box::new(Weather { at: to }),
        Box::new(Ride { from, to }),
        Box::new(Recipe {
            dish: "Butter Chicken".into(),
        }),
        Box::new(Groceries { minutes_away: 12 }),
    ]
}

#[cfg(test)]
mod tests;
