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
    /// The shape of the thing (trip, product, media, agenda, audio, message, info), which
    /// the screen uses to give it a fitting place. Empty when the app does not say.
    pub form: &'static str,
    /// When its job was done (an action ran); it then shrinks and steps aside.
    pub done_at: Option<u64>,
    /// Things this activity is about (a product id, a place), so Fabric can link it to
    /// other activities that mention them.
    pub about: Vec<&'static str>,
    /// Things this activity features or refers to (a video featuring a product).
    pub mentions: Vec<&'static str>,
    /// The app's picture for it ("" if none): a product shot, a video frame, a face.
    pub image: &'static str,
    /// The app's pieces, most important first (see `scene::pieces`); empty means the
    /// usual ones for its form.
    pub pieces: Vec<&'static str>,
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
            form: "",
            done_at: None,
            about: vec![],
            mentions: vec![],
            image: "",
            pieces: vec![],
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
        // A finished activity has done its job: it steps back whatever else is true.
        if self.done_at.is_some() {
            return u64::from(self.importance);
        }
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
    /// The AI composer's latest validated suggestion (see `ai`), if any.
    pub suggestion: Option<crate::ai::Suggestion>,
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
    /// An app announces a task. An interruption arriving while the person is in the middle
    /// of something waits at the Gate; a Now-level one never waits.
    pub fn notify(&mut self, mut t: Task, interrupts: bool, now: u64) {
        t.held = interrupts && !t.now_level && !crate::gate::at_break(self, now);
        self.cause = if t.held {
            format!("{} is waiting for a break", t.title)
        } else {
            format!("{} came in", t.title)
        };
        if t.now_level {
            t.last_touch = Some(now);
        }
        self.tasks.push(t);
    }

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
