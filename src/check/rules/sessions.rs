use crate::check::php_code::{PhpCode, short_name};
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::Violation;

const SESSIONS: &str = "Orbel\\Security\\Sessions";

pub(crate) fn check_calls(file: &SourceFile, code: &PhpCode) -> Vec<(u32, Violation)> {
    let class = file.expected_class();
    let name = short_name(&class);

    if file.layer != Layer::Application || names_a_way_to_sign_in(name) {
        return Vec::new();
    }

    code.calls_of(SESSIONS)
        .filter(|(_, call)| call.method.eq_ignore_ascii_case("start"))
        .map(|(line, _)| (line, badly_named(name)))
        .collect()
}

fn names_a_way_to_sign_in(name: &str) -> bool {
    let has_a_way = name
        .strip_prefix("SignInWith")
        .is_some_and(|way| !way.is_empty() && !way.starts_with(char::is_lowercase));

    name == "SignIn" || has_a_way
}

fn badly_named(name: &str) -> Violation {
    Violation::new(
        "J15",
        "an action that opens a session is named SignIn or SignInWith…, because the list of \
         sessions shows the way from this name",
        format!("Rename {name}, like SignInWithBadge"),
    )
}
