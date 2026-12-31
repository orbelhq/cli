use std::collections::HashMap;

use super::comparison::Documents;
use super::contract::{broken as broken_messages, contracts_of, key_of};
use crate::check::violation::{Diagnostic, Violation};
use crate::routes::summary::{Api, Route};

/// What breaks a client of an address that was approved. The project does not write the ones of
/// Orbel and of a package, so it cannot promise them.
pub(super) fn broken(approved: &Api, now: &Api, today: &str) -> Vec<Diagnostic> {
    let documents = Documents {
        before: &approved.openapi,
        now: &now.openapi,
    };
    let old = contracts_of(documents.before);
    let new = contracts_of(documents.now);
    let routes: HashMap<String, &Route> = without_webhooks(now)
        .map(|route| (key_of(&route.method, &route.path), route))
        .collect();

    without_webhooks(approved)
        .filter(|route| route.domain.is_some() && !is_hidden(route))
        .flat_map(|before| {
            let key = key_of(&before.method, &before.path);
            let violations = match routes.get(&key) {
                None => gone(before, today).into_iter().collect(),
                Some(now) if is_hidden(now) => vec![hidden()],
                Some(_) => old
                    .get(&key)
                    .zip(new.get(&key))
                    .map(|(old, new)| broken_messages(&documents, old, new))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|message| changed(message, &before.path))
                    .collect(),
            };

            violations
                .into_iter()
                .map(|violation| violation.at(&name_of(before), None))
        })
        .collect()
}

/// A webhook has one known sender, and `orbel approve` shows when it closes.
fn without_webhooks(api: &Api) -> impl Iterator<Item = &Route> {
    api.routes
        .iter()
        .filter(|route| route.webhook_actions.is_empty())
}

/// The day alone never closes an address, so a person does it.
pub(super) fn ended(now: &Api, today: &str) -> Vec<Diagnostic> {
    now.routes
        .iter()
        .filter_map(|route| {
            let until = &route.deprecation.as_ref()?.until;
            let violation = Violation::new(
                "H15",
                format!("this address ended on {until}"),
                "Remove its route",
            );

            (until.as_str() <= today).then(|| violation.at(&name_of(route), None))
        })
        .collect()
}

/// Nobody counts on an address that a feature still hides.
fn is_hidden(route: &Route) -> bool {
    route.feature.is_some() && route.otherwise.is_none()
}

fn hidden() -> Violation {
    Violation::new(
        "E13",
        "this address was approved, and a feature now hides it",
        "Add otherwise to ->feature(…), with the action that answers while the feature is off",
    )
}

fn changed(message: String, path: &str) -> Violation {
    let hint = format!(
        "Keep what was approved, and write the change in {}",
        next_version(path)
    );

    Violation::new("H12", message, hint)
}

fn gone(route: &Route, today: &str) -> Option<Violation> {
    let Some(deprecation) = &route.deprecation else {
        return Some(Violation::new(
            "H12",
            "this address was approved, and nobody can call it anymore",
            "Bring it back, announce its end with ->deprecated(since: …, until: …, guide: …), and \
             remove it after that day",
        ));
    };
    let until = &deprecation.until;

    (until.as_str() > today).then(|| {
        Violation::new(
            "H14",
            format!("this address is promised until {until}, and nobody can call it anymore"),
            "Bring it back until that day",
        )
    })
}

/// `/v2/orders` for `/v1/orders`.
fn next_version(path: &str) -> String {
    let parts = path
        .strip_prefix("/v")
        .and_then(|path| path.split_once('/'))
        .and_then(|(version, rest)| Some((version.parse::<u32>().ok()?, rest)));

    match parts {
        Some((version, rest)) => format!("/v{}/{rest}", version + 1),
        None => format!("/v2{path}"),
    }
}

fn name_of(route: &Route) -> String {
    format!("{} {}", route.method, route.path)
}
