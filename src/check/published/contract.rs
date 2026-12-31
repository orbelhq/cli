use std::collections::{BTreeMap, HashMap};

use super::comparison::{Comparison, Direction, Documents, refuses, requires};
use crate::routes::address::without_names;
use crate::routes::summary::document::{
    Answer, Content, Document, Operation, Parameter, Place, RequestBody, Schema,
};

const BODY: &str = "a body";

/// What a client sends to one address, and what it reads.
pub(super) struct Contract<'json> {
    path: &'json str,
    operation: &'json Operation,
}

/// By address.
pub(super) fn contracts_of(document: &Document) -> HashMap<String, Contract<'_>> {
    document
        .paths
        .iter()
        .flat_map(|(path, operations)| {
            operations.iter().map(move |(method, operation)| {
                (key_of(method, path), Contract { path, operation })
            })
        })
        .collect()
}

pub(super) fn key_of(method: &str, path: &str) -> String {
    format!("{} {}", method.to_uppercase(), without_names(path))
}

/// What breaks a client between two versions of one address.
pub(super) fn broken(
    documents: &Documents<'_>,
    before: &Contract<'_>,
    now: &Contract<'_>,
) -> Vec<String> {
    let mut request = Comparison::new(documents, Direction::Request);
    compare_parameters(&mut request, before, now);
    let bodies = [&before.operation.request_body, &now.operation.request_body];
    compare_bodies(&mut request, bodies.map(Option::as_ref));

    let mut answers = Comparison::new(documents, Direction::Answer);
    compare_answers(&mut answers, before.operation, now.operation);

    request.broken.into_iter().chain(answers.broken).collect()
}

fn compare_parameters<'json>(
    comparison: &mut Comparison<'json>,
    before: &Contract<'json>,
    now: &Contract<'json>,
) {
    let old = before.parameters();
    let new = now.parameters();

    for (name, before) in &old {
        let Some(now) = new.get(name) else {
            comparison.broken.push(refuses(name));
            continue;
        };

        if now.required && !before.required {
            comparison.broken.push(requires(name));
        }

        comparison.compare(name, &[&before.schema], &[&now.schema]);
    }

    let required = new
        .iter()
        .filter(|(name, parameter)| parameter.required && !old.contains_key(*name))
        .map(|(name, _)| requires(name));
    comparison.broken.extend(required);
}

fn compare_bodies<'json>(
    comparison: &mut Comparison<'json>,
    [before, now]: [Option<&'json RequestBody>; 2],
) {
    if now.is_some_and(|body| body.required) && !before.is_some_and(|body| body.required) {
        comparison.broken.push(requires(BODY));
    }

    match (before, now) {
        (None, _) => {}
        (Some(_), None) => comparison.broken.push(refuses(BODY)),
        (Some(before), Some(now)) => {
            let lost = before
                .content
                .keys()
                .filter(|format| !now.content.contains_key(*format))
                .map(|format| refuses(format));
            comparison.broken.extend(lost);
            comparison.compare("", &schemas(&before.content), &schemas(&now.content));
        }
    }
}

/// The refusals all have the same form, so only the answers of a success are compared. A client
/// that knows two of them can lose one, but never meets a new one.
fn compare_answers<'json>(
    comparison: &mut Comparison<'json>,
    before: &'json Operation,
    now: &'json Operation,
) {
    for (status, answer) in successes(now) {
        let Some(before) = before.responses.get(status) else {
            comparison
                .broken
                .push(format!("it can now answer {status}"));
            continue;
        };
        let formats = answer
            .content
            .keys()
            .filter(|format| !before.content.contains_key(*format))
            .map(|format| format!("its answer can now be {format}"));
        comparison.broken.extend(formats);

        comparison.compare("", &schemas(&before.content), &schemas(&answer.content));
    }
}

fn successes(operation: &Operation) -> impl Iterator<Item = (&String, &Answer)> {
    operation
        .responses
        .iter()
        .filter(|(status, _)| status.starts_with('2'))
}

fn schemas(content: &BTreeMap<String, Content>) -> Vec<&Schema> {
    content.values().map(|content| &content.schema).collect()
}

impl<'json> Contract<'json> {
    fn parameters(&self) -> BTreeMap<String, &'json Parameter> {
        self.operation
            .parameters
            .iter()
            .map(|parameter| {
                let name = match parameter.place {
                    Place::Path => position_of(&parameter.name, self.path),
                    Place::Query => parameter.name.clone(),
                    Place::Header => format!("the header {}", parameter.name),
                };

                (name, parameter)
            })
            .collect()
    }
}

/// The name of a part changes nothing for a client, but its place does.
fn position_of(name: &str, path: &str) -> String {
    let part = format!("{{{name}}}");
    let position = path
        .split('/')
        .filter(|one| one.starts_with('{'))
        .position(|one| one == part)
        .map_or(1, |position| position + 1);

    format!("value {position} of the address")
}
