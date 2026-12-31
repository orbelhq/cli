use crate::check::php_code::short_name;
use crate::routes::rate::count;
use crate::routes::summary::Route;

const USUAL_TIMEOUT: u64 = 30;
const USUAL_BODY: u64 = MEGABYTE;
const MEGABYTE: u64 = 1024 * KILOBYTE;
const KILOBYTE: u64 = 1024;

/// What an address limits, beside its fields.
pub(super) fn of(route: &Route) -> Vec<String> {
    let files = route
        .files
        .iter()
        .map(|file| format!("{}: up to {} MB", file.field, file.max_megabytes));
    let sign_in = route
        .sign_in_field
        .iter()
        .map(|field| format!("wrong tries are limited for each {field}"));
    let webhooks = route
        .webhook_actions
        .iter()
        .map(|(kind, action)| format!("{kind}: {}", short_name(action)));

    files
        .chain(body_size(route))
        .chain(sign_in)
        .chain(feature(route))
        .chain(route.limits.iter().map(ToString::to_string))
        .chain(timeout(route))
        .chain(webhooks)
        .collect()
}

fn body_size(route: &Route) -> Option<String> {
    let bytes = route.max_body_bytes.filter(|bytes| *bytes != USUAL_BODY)?;
    let size = if bytes.is_multiple_of(MEGABYTE) {
        format!("{} MB", bytes / MEGABYTE)
    } else {
        format!("{} KB", bytes / KILOBYTE)
    };

    Some(format!("whole request: up to {size}"))
}

fn feature(route: &Route) -> Option<String> {
    let feature = route.feature.as_ref()?;

    Some(match &route.otherwise {
        Some(action) => format!(
            "{} answers while the feature {feature} is off",
            short_name(action)
        ),
        None => format!("only while the feature {feature} is on"),
    })
}

fn timeout(route: &Route) -> Option<String> {
    let seconds = route.timeout_seconds;

    (seconds != USUAL_TIMEOUT).then(|| format!("stops after {}", count(seconds, "second")))
}
