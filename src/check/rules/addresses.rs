use crate::check::php_code::Route;
use crate::check::violation::Violation;

const MAX_LEVELS: usize = 2;

/// The last name of a `POST` says what it does: `/v1/orders/{orderId}/ship`.
pub(super) fn check(route: &Route) -> Option<Violation> {
    let parts = parts(route);
    let (version, resources) = version_and_resources(&parts);
    let levels = levels(route, resources);
    let too_many = levels
        .len()
        .checked_sub(MAX_LEVELS)
        .filter(|more| *more > 0)?;
    let shorter = resources.get(*levels.get(too_many)?..)?.join("/");

    Some(Violation::new(
        "H2",
        format!(
            "an address has two levels at most, and {} has {}",
            route.path,
            in_words(levels.len())
        ),
        format!("Keep the last two, like {version}/{shorter}"),
    ))
}

pub(crate) fn has_too_many_levels(route: &Route) -> bool {
    let parts = parts(route);
    let (_, resources) = version_and_resources(&parts);

    levels(route, resources).len() > MAX_LEVELS
}

fn parts(route: &Route) -> Vec<&str> {
    let parts = route.path.split('/');

    parts.filter(|part| !part.is_empty()).collect()
}

fn version_and_resources<'parts>(parts: &'parts [&str]) -> (String, &'parts [&'parts str]) {
    match parts {
        [version, resources @ ..] if is_version(version) => (format!("/{version}"), resources),
        resources => (String::new(), resources),
    }
}

/// The positions of the names.
fn levels(route: &Route, resources: &[&str]) -> Vec<usize> {
    let mut levels: Vec<usize> = resources
        .iter()
        .enumerate()
        .filter(|(_, part)| !is_an_identifier(part))
        .map(|(position, _)| position)
        .collect();

    if route.method == "post"
        && levels
            .last()
            .is_some_and(|last| last + 1 == resources.len())
    {
        levels.pop();
    }

    levels
}

/// `/v1/sessions/current` is the one of the caller.
fn is_an_identifier(part: &str) -> bool {
    part.starts_with('{') || part == "current"
}

fn is_version(part: &str) -> bool {
    part.strip_prefix('v')
        .is_some_and(|number| number.parse::<u32>().is_ok())
}

fn in_words(levels: usize) -> &'static str {
    match levels {
        3 => "three",
        4 => "four",
        _ => "five or more",
    }
}
