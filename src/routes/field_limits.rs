mod range;

use std::collections::HashMap;

use range::Range;

use super::address::without_names;
use super::summary::Route;
use super::summary::document::{Choice, Document, Operation, Parameter, Place, Property, Schema};
use super::words;

/// What the core accepts in a text and in a list that say nothing else.
const USUAL_TEXT: i64 = 10_000;
const USUAL_LIST: i64 = 1_000;
const USUAL_PAGE: i64 = 100;

/// The limits of what each address receives.
pub(super) struct FieldLimits<'json> {
    operations: HashMap<Address, Documented<'json>>,
    document: &'json Document,
}

struct Documented<'json> {
    path: &'json str,
    operation: &'json Operation,
}

#[derive(PartialEq, Eq, Hash)]
struct Address {
    method: String,
    path: String,
}

impl Address {
    fn new(method: &str, path: &str) -> Self {
        Self {
            method: method.to_lowercase(),
            path: without_names(path),
        }
    }
}

impl<'json> FieldLimits<'json> {
    pub(super) fn new(document: &'json Document) -> Self {
        let operations = document
            .paths
            .iter()
            .flat_map(|(path, methods)| {
                methods.iter().map(move |(method, operation)| {
                    (Address::new(method, path), Documented { path, operation })
                })
            })
            .collect();

        Self {
            operations,
            document,
        }
    }

    /// One line for each field that has a limit.
    pub(super) fn of(&self, route: &Route) -> Vec<String> {
        let address = Address::new(&route.method, &route.path);

        self.operations
            .get(&address)
            .map(|documented| self.of_operation(route, documented))
            .unwrap_or_default()
    }

    fn of_operation(&self, route: &Route, documented: &Documented<'_>) -> Vec<String> {
        let Documented { path, operation } = documented;
        let gives_a_page = operation
            .parameters
            .iter()
            .any(|parameter| parameter.name == "cursor");
        let parameters = operation
            .parameters
            .iter()
            .filter(|parameter| !(gives_a_page && is_the_usual_page_size(parameter)))
            .flat_map(|parameter| {
                let name = match parameter.place {
                    Place::Path => name_in_the_code(&parameter.name, path, &route.path),
                    Place::Query | Place::Header => &parameter.name,
                };

                self.of_field(&Inside::default(), name, &parameter.schema)
            });
        let body = operation
            .request_body
            .iter()
            .flat_map(|body| body.content.values())
            .flat_map(|content| {
                self.of_properties(&Inside::of_body(&content.schema), &content.schema)
            });

        parameters.chain(body).collect()
    }

    fn of_properties(&self, inside: &Inside<'_>, schema: &Schema) -> Vec<String> {
        self.document
            .resolve(schema)
            .properties
            .0
            .iter()
            .flat_map(|Property { name, schema }| self.of_field(inside, name, schema))
            .collect()
    }

    fn of_field(&self, inside: &Inside<'_>, name: &str, schema: &Schema) -> Vec<String> {
        let item = self.document.resolve(schema).items.as_deref();
        let form = item.unwrap_or(schema).reference.as_deref();
        let name = format!("{}{name}", inside.prefix);
        let schema = self.document.resolve(schema);
        let item = item.map(|item| self.document.resolve(item));
        let of_each = item.and_then(of_value).map(|limit| format!("each {limit}"));
        let limits: Vec<String> = of_value(schema).into_iter().chain(of_each).collect();
        let own = (!limits.is_empty()).then(|| format!("{name}: {}", limits.join(", ")));
        let deeper = inside
            .deeper(&name, form)
            .map(|inside| self.of_properties(&inside, item.unwrap_or(schema)));

        own.into_iter()
            .chain(deeper.into_iter().flatten())
            .collect()
    }
}

/// Where a field stands.
#[derive(Default)]
struct Inside<'json> {
    prefix: String,
    /// The forms that lead there, because a form can hold itself.
    forms: Vec<&'json str>,
}

impl<'json> Inside<'json> {
    fn of_body(schema: &'json Schema) -> Self {
        Self {
            prefix: String::new(),
            forms: schema.reference.as_deref().into_iter().collect(),
        }
    }

    /// None for a form that is already open.
    fn deeper(&self, name: &str, form: Option<&'json str>) -> Option<Self> {
        if form.is_some_and(|form| self.forms.contains(&form)) {
            return None;
        }

        Some(Self {
            prefix: format!("{name}."),
            forms: self.forms.iter().copied().chain(form).collect(),
        })
    }
}

/// The document gives to `/orders/{id}/ship` the name of `/orders/{orderId}`, written before.
fn name_in_the_code<'route>(name: &'route str, document: &str, code: &'route str) -> &'route str {
    let part = format!("{{{name}}}");

    document
        .split('/')
        .zip(code.split('/'))
        .find(|(written, _)| *written == part)
        .map_or(name, |(_, own)| own.trim_matches(['{', '}']))
}

fn of_value(schema: &Schema) -> Option<String> {
    let text = Range::new(schema.min_length, schema.max_length);
    let list = Range::new(schema.min_items, schema.max_items);
    let number = Range::new(schema.minimum, schema.maximum);

    if !schema.choices.is_empty() {
        let choices: Vec<String> = schema.choices.iter().map(Choice::to_string).collect();

        return Some(words::join(&choices, "or"));
    }

    text.unless(USUAL_TEXT)
        .and_then(|range| range.of("character"))
        .or_else(|| list.unless(USUAL_LIST)?.of("item"))
        .or_else(|| number.written())
}

fn is_the_usual_page_size(parameter: &Parameter) -> bool {
    parameter.name == "limit"
        && parameter.schema.minimum == Some(1)
        && parameter.schema.maximum == Some(USUAL_PAGE)
}
