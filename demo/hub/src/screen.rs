//! Turns composed screens into the JSON each device window renders.

use crate::compose::Screen;
use crate::json::esc;
use crate::moment::{Moment, Task};

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

fn task_json(t: &Task, now: u64) -> String {
    let left = t
        .deadline
        .map_or("null".into(), |d| d.saturating_sub(now).to_string());
    format!(
        "\"id\":{},\"title\":{},\"lines\":{},\"actions\":{},\"light\":{},\"deadline_in\":{left}",
        esc(t.id),
        esc(&t.title),
        list(t.lines.iter().map(|l| esc(l))),
        list(t.actions.iter().map(|a| esc(a))),
        esc(t.light),
    )
}

pub fn screen_json(s: &Screen, m: &Moment, now: u64) -> String {
    let find = |id: &str| {
        m.tasks
            .iter()
            .find(|t| t.id == id)
            .expect("composed task exists")
    };
    let rest = s.rest.iter().map(|p| {
        let on = p.leads_on.as_deref().map_or("null".into(), esc);
        format!(
            "{{{},\"depth\":{},\"leads_on\":{on}}}",
            task_json(find(p.task), now),
            p.depth
        )
    });
    format!(
        "{{\"leader\":{{{}}},\"rest\":{},\"held\":{},\"cause\":{}}}",
        task_json(find(s.leader), now),
        list(rest),
        s.held,
        esc(&m.cause)
    )
}
