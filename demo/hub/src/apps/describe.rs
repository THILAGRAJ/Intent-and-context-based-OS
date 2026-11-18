//! Fabric App Descriptions (FAD, ADR 0007), demo subset: the facts an app states about
//! itself. There is no layout here. Every description passes `validate` before use.

/// What kind of data a field holds; decides where it may go (Health never reaches a model).
// Every class of the spec is listed, though the demo apps use only some of them.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DataClass {
    Public,
    Personal,
    Work,
    Finance,
    Health,
}

/// What an action does in the world; decides whether it asks first (D8).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Effect {
    None,
    Send,
    Share,
    Delete,
    Money,
    /// Not known: treated as every effect at once, so it always asks first.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: &'static str,
    pub class: DataClass,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub name: &'static str,
    /// The Fabric capability it calls.
    pub capability: &'static str,
    pub effect: Effect,
}

#[derive(Clone, Debug)]
pub struct Description {
    pub app: &'static str,
    /// Where the data comes from, said plainly.
    pub source: &'static str,
    pub fields: Vec<Field>,
    /// Default importance, 0 to 9.
    pub importance: u32,
    /// How often its data changes, in seconds.
    pub refresh: u64,
    /// Fields that may never be hidden or reworded (prices, legal notices).
    pub must_show: Vec<&'static str>,
    pub actions: Vec<Action>,
    /// Written by AI from what an existing app exposes, rather than by its developer.
    pub ai_written: bool,
}

/// The effect a capability is known to have; a description can only make it stricter.
pub fn capability_effect(capability: &str) -> Effect {
    match capability {
        "pay" | "order" | "tip" => Effect::Money,
        "message" | "call" => Effect::Send,
        "share-trip" => Effect::Share,
        "unlock" => Effect::Money, // a door counts as high-stakes as money
        "show" | "play" | "navigate" => Effect::None,
        _ => Effect::Unknown,
    }
}

#[derive(Debug, PartialEq)]
pub enum Invalid {
    NoFields,
    BadImportance,
    MustShowUnknown(&'static str),
    DuplicateAction(&'static str),
}

/// Check a description and return it with every action's effect made as strict as the
/// capability requires.
pub fn validate(mut d: Description) -> Result<Description, Invalid> {
    if d.fields.is_empty() {
        return Err(Invalid::NoFields);
    }
    if d.importance > 9 {
        return Err(Invalid::BadImportance);
    }
    if let Some(m) = d
        .must_show
        .iter()
        .find(|m| !d.fields.iter().any(|f| f.name == **m))
    {
        return Err(Invalid::MustShowUnknown(m));
    }
    for (i, a) in d.actions.iter().enumerate() {
        if d.actions[..i].iter().any(|b| b.name == a.name) {
            return Err(Invalid::DuplicateAction(a.name));
        }
    }
    for a in &mut d.actions {
        let known = capability_effect(a.capability);
        if known > a.effect {
            a.effect = known;
        }
    }
    Ok(d)
}

/// Whether any of the app's data may be sent to a hosted model (ADR 0006).
pub fn model_may_see(d: &Description) -> bool {
    d.fields.iter().all(|f| f.class != DataClass::Health)
}
