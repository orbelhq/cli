use std::collections::HashSet;
use std::ptr;

use super::shape::{Field, Kinds, Shape};
use crate::routes::summary::document::{Document, Schema};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// What a client already sends must still be accepted.
    Request,
    /// What a client already reads must still be there.
    Answer,
}

pub(super) struct Documents<'json> {
    pub(super) before: &'json Document,
    pub(super) now: &'json Document,
}

type Pair = [Vec<*const Schema>; 2];

pub(super) struct Comparison<'json> {
    documents: &'json Documents<'json>,
    direction: Direction,
    /// A form can hold itself. Only a field with several forms would cost more than their number,
    /// and the core writes one form, or `null`.
    compared: HashSet<Pair>,
    pub(super) broken: Vec<String>,
}

impl<'json> Comparison<'json> {
    pub(super) fn new(documents: &'json Documents<'json>, direction: Direction) -> Self {
        Self {
            documents,
            direction,
            compared: HashSet::new(),
            broken: Vec::new(),
        }
    }

    /// The place is empty for the whole body.
    pub(super) fn compare(&mut self, place: &str, before: &[&'json Schema], now: &[&'json Schema]) {
        if !self.compared.insert([addresses(before), addresses(now)]) {
            return;
        }

        let old = Shape::of(self.documents.before, before);
        let new = Shape::of(self.documents.now, now);
        let is_kept = match self.direction {
            Direction::Request => old.kinds.are_within(&new.kinds),
            Direction::Answer => new.kinds.are_within(&old.kinds),
        };

        if !is_kept {
            self.broken.push(self.change(place, &old.kinds, &new.kinds));
            return;
        }

        self.compare_fields(place, &old, &new);

        if !old.items.is_empty() && !new.items.is_empty() {
            self.compare(&format!("{place}[]"), &old.items, &new.items);
        }
    }

    fn compare_fields(&mut self, place: &str, old: &Shape<'json>, new: &Shape<'json>) {
        let absent = Field::default();

        for (name, before) in &old.fields {
            let place = place_in(place, name);
            let now = new.fields.get(name);
            self.broken
                .extend(self.presence(&place, before, now.unwrap_or(&absent)));

            if let Some(now) = now {
                self.compare(&place, &before.forms, &now.forms);
            }
        }

        if self.direction == Direction::Request {
            let required = new
                .fields
                .iter()
                .filter(|(name, field)| field.is_required && !old.fields.contains_key(*name))
                .map(|(name, _)| requires(&place_in(place, name)));
            self.broken.extend(required);
        }
    }

    fn presence(&self, place: &str, before: &Field<'_>, now: &Field<'_>) -> Option<String> {
        let is_gone = now.forms.is_empty();

        match self.direction {
            Direction::Request if is_gone => Some(refuses(place)),
            Direction::Request => (now.is_required && !before.is_required).then(|| requires(place)),
            Direction::Answer if !before.is_required || now.is_required => None,
            Direction::Answer if is_gone => Some(format!("its answer no longer has {place}")),
            Direction::Answer => Some(format!("its answer does not always have {place} anymore")),
        }
    }

    fn change(&self, place: &str, old: &Kinds, new: &Kinds) -> String {
        let what = match self.direction {
            Direction::Request if place.is_empty() => "its request".to_owned(),
            Direction::Request => format!("in its request, {place}"),
            Direction::Answer if place.is_empty() => "its answer".to_owned(),
            Direction::Answer => format!("in its answer, {place}"),
        };

        format!(
            "{what} was {}, and is now {}",
            old.describe(),
            new.describe()
        )
    }
}

pub(super) fn requires(place: &str) -> String {
    format!("it now requires {place}")
}

pub(super) fn refuses(place: &str) -> String {
    format!("it no longer accepts {place}")
}

fn place_in(place: &str, name: &str) -> String {
    if place.is_empty() {
        return name.to_owned();
    }

    format!("{place}.{name}")
}

fn addresses(schemas: &[&Schema]) -> Vec<*const Schema> {
    schemas
        .iter()
        .map(|schema| ptr::from_ref(*schema))
        .collect()
}
