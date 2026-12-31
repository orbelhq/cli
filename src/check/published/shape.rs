use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::{ptr, slice};

use crate::routes::summary::document::{Document, Kind, Property, Schema};

const NULL: &str = "null";
/// The core describes the bytes of a file by an empty schema.
const FILE: &str = "file";
const INTEGER: &str = "integer";

/// What a value can be, once its references and its choices are read. It is not deeper than that,
/// because a form can hold itself.
pub(super) struct Shape<'json> {
    pub(super) kinds: Kinds,
    pub(super) fields: BTreeMap<&'json str, Field<'json>>,
    pub(super) items: Vec<&'json Schema>,
}

#[derive(Default)]
pub(super) struct Field<'json> {
    pub(super) forms: Vec<&'json Schema>,
    /// In each form that the value can have.
    pub(super) is_required: bool,
}

impl<'json> Shape<'json> {
    pub(super) fn of(document: &'json Document, schemas: &[&'json Schema]) -> Self {
        let forms = forms_of(document, schemas);
        let mut fields: BTreeMap<&str, Field<'_>> = BTreeMap::new();

        for Property { name, schema } in forms.iter().flat_map(|form| &form.properties.0) {
            fields.entry(name).or_default().forms.push(schema);
        }

        for (name, field) in &mut fields {
            field.is_required = forms
                .iter()
                .filter(|form| !is_null(form))
                .all(|form| form.required.iter().any(|required| required == name));
        }

        Self {
            kinds: Kinds(forms.iter().flat_map(|form| kinds_of(form)).collect()),
            fields,
            items: forms
                .iter()
                .filter_map(|form| form.items.as_deref())
                .collect(),
        }
    }
}

fn forms_of<'json>(document: &'json Document, schemas: &[&'json Schema]) -> Vec<&'json Schema> {
    let mut forms = Vec::new();
    let mut seen = HashSet::new();
    let mut pending = schemas.to_vec();

    while let Some(schema) = pending.pop() {
        let schema = document.resolve(schema);

        if !seen.insert(ptr::from_ref(schema)) {
            continue;
        }
        if schema.any_of.is_empty() {
            forms.push(schema);
        }

        pending.extend(&schema.any_of);
    }

    forms
}

fn is_null(form: &Schema) -> bool {
    matches!(&form.kind, Some(Kind::One(kind)) if kind == NULL)
}

/// The words of `JSON Schema`, such as `string (uuid)`.
pub(super) struct Kinds(BTreeSet<String>);

impl Kinds {
    pub(super) fn are_within(&self, others: &Self) -> bool {
        others.0.is_empty() || !self.0.is_empty() && self.0.iter().all(|kind| others.accept(kind))
    }

    /// `string` accepts `string (uuid)`.
    fn accept(&self, kind: &str) -> bool {
        let without_format = kind.split(' ').next().unwrap_or(kind);

        self.0.contains(kind) || self.0.contains(without_format)
    }

    pub(super) fn describe(&self) -> String {
        let null = self.0.get(NULL).map(String::as_str);
        let kinds: Vec<&str> = self
            .0
            .iter()
            .map(String::as_str)
            .filter(|kind| *kind != NULL)
            .chain(null)
            .collect();

        kinds.join(" or ")
    }
}

/// The format of an integer only says its limits, which `orbel approve` shows.
fn kinds_of(schema: &Schema) -> Vec<String> {
    let kinds = match &schema.kind {
        None => return vec![FILE.to_owned()],
        Some(Kind::One(kind)) => slice::from_ref(kind),
        Some(Kind::Several(kinds)) => kinds,
    };

    kinds
        .iter()
        .map(|kind| match &schema.format {
            Some(format) if kind != NULL && kind != INTEGER => format!("{kind} ({format})"),
            _ => kind.clone(),
        })
        .collect()
}
