use std::collections::BTreeSet;
use std::iter;

use crate::check::php_code::short_name;
use crate::routes::field_limits::FieldLimits;
use crate::routes::summary::{Api, Route};
use crate::routes::{access, details};

/// How a text names a class.
pub(super) type ClassName = fn(&str) -> &str;

/// What a person reads about one address.
pub(crate) struct Address {
    pub(crate) domain: Option<String>,
    /// `POST /v1/orders`.
    pub(crate) name: String,
    pub(crate) access: Fact,
    pub(crate) limits: Vec<Fact>,
    /// No part of what a person approves: it gives no new right.
    pub(super) tool: Option<String>,
    /// The full names behind the short ones.
    pub(crate) classes: BTreeSet<String>,
}

/// Two classes can have the same short name, so only the exact text, with the full names, tells
/// two facts apart.
pub(crate) struct Fact {
    pub(crate) text: String,
    pub(crate) exact: String,
}

pub(crate) fn addresses_of(api: &Api) -> Vec<Address> {
    let fields = FieldLimits::new(&api.openapi);

    api.routes
        .iter()
        .map(|route| Address {
            domain: route.domain.clone(),
            name: format!("{} {}", route.method, route.path),
            access: Fact {
                text: access::describe(route, short_name),
                exact: access::describe(route, full_name),
            },
            limits: fields
                .of(route)
                .into_iter()
                .map(Fact::without_class)
                .chain(facts_of(route))
                .collect(),
            tool: route.tool.clone(),
            classes: route.classes().cloned().collect(),
        })
        .collect()
}

impl Fact {
    fn without_class(text: String) -> Self {
        Self {
            exact: text.clone(),
            text,
        }
    }
}

fn facts_of(route: &Route) -> impl Iterator<Item = Fact> {
    let texts = details::of(route, short_name);
    let exact_texts = details::of(route, full_name);

    iter::zip(texts, exact_texts).map(|(text, exact)| Fact { text, exact })
}

fn full_name(class: &str) -> &str {
    class
}

/// The name of a part changes nothing for a caller: `/orders/{id}` is `/orders/{orderId}`.
pub(crate) fn without_names(path: &str) -> String {
    let parts: Vec<&str> = path
        .split('/')
        .map(|part| if part.starts_with('{') { "{}" } else { part })
        .collect();

    parts.join("/")
}

impl Address {
    /// What makes it the same address for a caller.
    pub(crate) fn place(&self) -> String {
        without_names(&self.name)
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        let Self { name, access, .. } = self;
        let limits = self
            .limits
            .iter()
            .map(|limit| format!("  - {}", limit.text));

        iter::once(format!("- {name}: {}", access.text))
            .chain(limits)
            .collect()
    }
}
