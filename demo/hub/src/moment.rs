//! The Moment model: every live task of the person, with what the composer needs to rank it.

/// One live task. Apps never send layout, only these facts (see ADR 0007).
#[derive(Clone, Debug)]
pub struct Task {
    pub id: &'static str,
    pub title: String,
    pub lines: Vec<String>,
    pub actions: Vec<&'static str>,
    /// Ambient light colour for this task.
    pub light: u32,
    /// Default importance, 0 to 9.
    pub importance: u32,
    /// Absolute deadline in seconds, if any.
    pub deadline: Option<u64>,
    /// Length of the deadline window in seconds (for a draining bar).
    pub window: u64,
    /// Device kinds this task can lead on; empty means any.
    pub fits: Vec<&'static str>,
    /// Held at the Gate until a natural break. A Now-level task is never held.
    pub held: bool,
    /// Now-level alert (family, fraud, leave-now): always leads, never held.
    pub now_level: bool,
    /// When the person last touched or asked for it.
    pub last_touch: Option<u64>,
    /// Words that let a spoken or typed input refer to this task.
    pub keywords: Vec<&'static str>,
    /// The app this task comes from; its description decides what each action does.
    pub app: &'static str,
}

impl Task {
    pub fn new(id: &'static str, title: &str, light: u32, importance: u32) -> Self {
        Task {
            id,
            title: title.into(),
            lines: vec![],
            actions: vec![],
            light,
            importance,
            deadline: None,
            window: 0,
            fits: vec![],
            held: false,
            now_level: false,
            last_touch: None,
            keywords: vec![],
            app: "",
        }
    }

    /// Shown now: not held, or Now-level (which breaks through the Gate).
    pub fn live(&self) -> bool {
        !self.held || self.now_level
    }

    /// Set a deadline `secs` from `now`, with that as its whole window.
    pub fn due_in(&mut self, now: u64, secs: u64) {
        self.deadline = Some(now + secs);
        self.window = secs;
    }

    pub fn fits(&self, kind: &str) -> bool {
        self.fits.is_empty() || self.fits.contains(&kind)
    }

    /// Rank for leading. Now-level beats a recent touch, which beats a near deadline,
    /// which beats importance.
    pub fn score(&self, now: u64) -> u64 {
        let mut s = u64::from(self.importance) * 100;
        // Within 30 minutes a deadline starts to climb; once it has passed the task steps aside.
        if let Some(d) = self.deadline.filter(|&d| d > now) {
            s += 900u64.saturating_sub((d - now) / 2);
        }
        if let Some(t) = self.last_touch {
            s += 5_000u64.saturating_sub(now.saturating_sub(t) * 10);
        }
        if self.now_level {
            s += 100_000;
        }
        s
    }
}

#[derive(Clone, Debug, Default)]
pub struct Moment {
    pub tasks: Vec<Task>,
    /// What caused the latest change, shown on screen ("you touched the reel").
    pub cause: String,
    /// The person is in a step that should not be interrupted until then (see `gate`).
    pub busy_until: Option<u64>,
    /// When the person last touched or said anything, even words no task matched.
    pub last_activity: Option<u64>,
    /// An action waiting for the person to confirm it (see `actions`).
    pub pending: Option<crate::actions::Pending>,
    /// Everything Fabric did for the person, newest last, with what undo needs.
    pub timeline: Vec<crate::actions::Entry>,
}

impl Moment {
    /// Find the task an input refers to: `touch:<id>`, or a keyword in the text.
    pub fn resolve(&self, input: &str) -> Option<usize> {
        if let Some(id) = input.strip_prefix("touch:") {
            return self.tasks.iter().position(|t| t.id == id);
        }
        let lower = input.to_lowercase();
        self.tasks
            .iter()
            .position(|t| t.keywords.iter().any(|k| lower.contains(k)))
    }

    /// Apply an input from a device: the referenced task becomes the person's focus.
    pub fn apply_input(&mut self, from: &str, input: &str, now: u64) -> bool {
        self.last_activity = Some(now);
        match self.resolve(input) {
            Some(i) => {
                let t = &mut self.tasks[i];
                t.last_touch = Some(now);
                t.held = false;
                let verb = if input.starts_with("touch:") {
                    "touched"
                } else {
                    "asked for"
                };
                self.cause = format!("you {verb} {} on your {from}", t.title.to_lowercase());
                true
            }
            None => false,
        }
    }
}

impl Moment {
    /// Live facts from an app connection. Returns false if the task is not in this moment.
    pub fn apply(&mut self, u: &crate::apps::Update, now: u64) -> bool {
        let Some(t) = self.tasks.iter_mut().find(|t| t.id == u.task) else {
            return false;
        };
        if let Some(title) = &u.title {
            t.title = title.clone();
        }
        if !u.lines.is_empty() {
            t.lines = u.lines.clone();
        }
        if let Some(secs) = u.due_in {
            t.deadline = Some(now + secs);
            // Keep the bar's full length from the first time a deadline was set.
            t.window = t.window.max(secs);
        }
        true
    }
}

/// The first moment of the cab ride scene (docs/design/scenes.md, scene 1), 14 minutes out.
pub fn cab_ride(now: u64) -> Moment {
    let mut shoe = Task::new("shoe", "Feather Run 3", 0xff9a5a, 6);
    shoe.lines = vec![
        "₹8,999 · 212 g, 40 g lighter than yours · 4.6★".into(),
        "10 min left to order for Friday".into(),
    ];
    shoe.actions = vec!["Buy"];
    shoe.due_in(now, 10 * 60);
    shoe.fits = vec!["phone", "laptop", "tablet"];
    shoe.keywords = vec!["shoe", "feather"];
    shoe.app = "Shop";

    let mut ride = Task::new("ride", "Ride to the office", 0x5aa9ff, 5);
    ride.lines = vec!["14 min · KA 01 AB 4321 · Ravi".into(), "Fare ₹312".into()];
    ride.actions = vec!["Share trip", "Call"];
    ride.due_in(now, 14 * 60);
    ride.keywords = vec!["ride", "cab", "driver"];
    ride.app = "Ride";

    let mut reel = Task::new("reel", "10K pacing", 0xffcf5a, 3);
    reel.lines = vec!["Reel paused at 0:25".into()];
    reel.actions = vec!["Play"];
    reel.fits = vec!["phone", "tablet", "tv", "laptop"];
    reel.keywords = vec!["reel", "video", "pacing"];
    reel.app = "Videos";

    let mut standup = Task::new("standup", "Standup at 10:00", 0x9b7bff, 4);
    standup.lines = vec!["Your three points are ready".into()];
    standup.actions = vec!["Read my update"];
    standup.due_in(now, 23 * 60);
    standup.fits = vec!["phone", "laptop"];
    standup.keywords = vec!["update", "standup"];
    standup.app = "Work";

    let mut arun = Task::new("arun", "Arun: move the review?", 0x9b7bff, 2);
    arun.lines = vec!["Suggested reply: Yes".into()];
    arun.actions = vec!["Yes", "Suggest a time"];
    arun.held = true;
    arun.keywords = vec!["arun", "review"];
    arun.app = "Messages";

    let mut music = Task::new("music", "Morning run mix", 0x5affc8, 1);
    music.lines = vec!["Playing in earbuds".into()];
    music.fits = vec!["watch", "phone"];
    music.keywords = vec!["music", "song"];
    music.app = "Music";

    let mut weather = Task::new("weather", "Weather at the office", 0x7fd4ff, 1);
    weather.lines = vec!["Checking…".into()];
    weather.keywords = vec!["weather", "rain"];
    weather.app = "Weather";

    Moment {
        tasks: vec![shoe, ride, reel, standup, arun, music, weather],
        cause: "14 min to the office".into(),
        // Choosing the shoes: Arun's question waits until that settles.
        busy_until: Some(now + 90),
        ..Moment::default()
    }
}

/// Evening at home (docs/design/scenes.md, scene 3): cooking with groceries on the way.
pub fn evening(now: u64) -> Moment {
    let mut dinner = Task::new("dinner", "Dinner", 0xffa04d, 6);
    dinner.lines = vec!["Finding tonight's recipe…".into()];
    dinner.actions = vec!["Start cooking"];
    dinner.fits = vec!["tablet", "phone", "laptop"];
    dinner.keywords = vec!["dinner", "recipe", "cook"];
    dinner.app = "Recipes";

    let mut groceries = Task::new("groceries", "Groceries on the way", 0x6fdc8c, 4);
    groceries.actions = vec!["Check the list", "Unlock door"];
    groceries.due_in(now, 12 * 60);
    groceries.keywords = vec!["groceries", "door", "delivery"];
    groceries.app = "Groceries";

    let mut aanya = Task::new("aanya", "Aanya: what's 3/4 + 1/8?", 0xff7ab8, 5);
    aanya.lines = vec!["Ready to explain when this step settles".into()];
    aanya.held = true;
    aanya.keywords = vec!["aanya", "homework", "fraction"];
    aanya.app = "Messages";

    let mut cricket = Task::new("cricket", "India 212/4 · 38 overs", 0x5aa9ff, 2);
    cricket.fits = vec!["tv", "phone"];
    cricket.keywords = vec!["cricket", "score"];
    cricket.app = "Sports";

    Moment {
        tasks: vec![dinner, groceries, aanya, cricket],
        cause: "cooking dinner".into(),
        busy_until: Some(now + 6 * 60),
        ..Moment::default()
    }
}
