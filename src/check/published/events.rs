use std::collections::HashMap;

use crate::check::php_code::short_name;
use crate::check::violation::{Diagnostic, Violation};
use crate::routes::summary::{Event, EventField};

const HINT: &str = "Keep what was approved, and create an event with another name for the change";

/// An event that is gone is left to `migrate`, which knows if one still waits (F25).
pub(super) fn broken(approved: &[Event], now: &[Event]) -> Vec<Diagnostic> {
    let now: HashMap<&str, &Event> = now.iter().map(|event| (&*event.event, event)).collect();

    approved
        .iter()
        .filter_map(|before| Some((before, *now.get(&*before.event)?)))
        .flat_map(|(before, now)| broken_fields(before, now))
        .collect()
}

fn broken_fields(before: &Event, now: &Event) -> Vec<Diagnostic> {
    let fields: HashMap<&str, &EventField> = now
        .fields
        .iter()
        .map(|field| (&*field.name, field))
        .collect();

    before
        .fields
        .iter()
        .filter_map(|field| message(field, fields.get(&*field.name).copied()))
        .map(|message| Violation::new("V7", message, HINT).at(short_name(&before.event), None))
        .collect()
}

fn message(before: &EventField, now: Option<&EventField>) -> Option<String> {
    let name = &before.name;
    let Some(now) = now else {
        return Some(format!("its field {name} is gone"));
    };

    if (&before.kind, before.is_nullable) == (&now.kind, now.is_nullable) {
        return None;
    }

    Some(format!(
        "its field {name} was {}, and is now {}",
        kind(before),
        kind(now)
    ))
}

fn kind(field: &EventField) -> String {
    let null = if field.is_nullable { " or null" } else { "" };

    format!("{}{null}", field.kind)
}
