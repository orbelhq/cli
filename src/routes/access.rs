use crate::routes::address::ClassName;
use crate::routes::summary::{Access, Route};
use crate::routes::words;

const API_KEYS: &str = "Orbel\\Security\\ApiKeys\\ApiKeys";
const SIGNED_REQUESTS: &str = "Orbel\\Security\\ApiKeys\\SignedRequests";

/// Who can call an address.
pub(super) fn describe(route: &Route, class_name: ClassName) -> String {
    let guards: Vec<String> = route
        .guards
        .iter()
        .map(|guard| class_name(guard).to_owned())
        .collect();
    let guards = (!guards.is_empty()).then(|| words::join(&guards, "and"));
    let is_said_by_the_guards =
        guards.is_some() && route.access == Access::SignedIn && route.accepts.is_empty();
    let callers =
        (!is_said_by_the_guards && !route.recent_login).then(|| callers(route, class_name));
    let recent_login = route
        .recent_login
        .then(|| "signed in less than 10 minutes ago".to_owned());
    let without_mfa = route
        .without_mfa
        .then(|| "without a second sign-in step".to_owned());
    let parts: Vec<String> = [guards, callers, recent_login, without_mfa]
        .into_iter()
        .flatten()
        .collect();

    parts.join(", ")
}

/// Before the guards, which judge the programs too.
fn callers(route: &Route, class_name: ClassName) -> String {
    let first = match route.access {
        Access::Public => "public",
        Access::SignedIn => "signed in",
        Access::Signature => "signed by the sender",
    };
    let separator = if route.guards.is_empty() { ", " } else { " " };
    let programs = route
        .accepts
        .iter()
        .map(|program| format!("{separator}or with {}", proof_of(program, class_name)));

    std::iter::once(first.to_owned()).chain(programs).collect()
}

fn proof_of(program: &str, class_name: ClassName) -> &str {
    match program {
        API_KEYS => "an API key",
        SIGNED_REQUESTS => "a signed request",
        _ => class_name(program),
    }
}
