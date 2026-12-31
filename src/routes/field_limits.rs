mod range;

use std::collections::HashMap;

use range::Range;

use super::summary::{Choice, Document, Operation, Parameter, Place, Property, Route, Schema};
use super::words;

/// What the core accepts in a text and in a list that say nothing else.
const USUAL_TEXT: i64 = 10_000;
const USUAL_LIST: i64 = 1_000;
const USUAL_PAGE: i64 = 100;

const SCHEMAS: &str = "#/components/schemas/";

/// The limits of what each address receives.
pub(super) struct FieldLimits<'json> {
    operations: HashMap<Address, Documented<'json>>,
    schemas: &'json HashMap<String, Schema>,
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
        let parts: Vec<&str> = path
            .split('/')
            .map(|part| if part.starts_with('{') { "{}" } else { part })
            .collect();

        Self {
            method: method.to_lowercase(),
            path: parts.join("/"),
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
            schemas: &document.components.schemas,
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

                self.of_field(name, &parameter.schema)
            });
        let body = operation
            .request_body
            .iter()
            .flat_map(|body| body.content.values())
            .flat_map(|content| self.of_properties("", &content.schema));

        parameters.chain(body).collect()
    }

    fn of_properties(&self, prefix: &str, schema: &Schema) -> Vec<String> {
        self.resolve(schema)
            .properties
            .0
            .iter()
            .flat_map(|Property { name, schema }| self.of_field(&format!("{prefix}{name}"), schema))
            .collect()
    }

    fn of_field(&self, name: &str, schema: &Schema) -> Vec<String> {
        let schema = self.resolve(schema);
        let item = schema.items.as_deref().map(|item| self.resolve(item));
        let of_each = item.and_then(of_value).map(|limit| format!("each {limit}"));
        let limits: Vec<String> = of_value(schema).into_iter().chain(of_each).collect();
        let own = (!limits.is_empty()).then(|| format!("{name}: {}", limits.join(", ")));
        let inside = self.of_properties(&format!("{name}."), item.unwrap_or(schema));

        own.into_iter().chain(inside).collect()
    }

    fn resolve<'schema>(&'schema self, schema: &'schema Schema) -> &'schema Schema {
        schema
            .reference
            .as_deref()
            .and_then(|reference| reference.strip_prefix(SCHEMAS))
            .and_then(|name| self.schemas.get(name))
            .unwrap_or(schema)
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
