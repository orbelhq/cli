use crate::check::php_code::{PhpCode, short_name};
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::Violation;

const SESSIONS: &str = "Orbel\\Security\\Sessions";
const MAX_LENGTH: usize = 30;

pub(crate) fn check_calls(file: &SourceFile, code: &PhpCode) -> Vec<(u32, Violation)> {
    let class = file.expected_class();
    let name = short_name(&class);

    if file.layer != Layer::Application {
        return Vec::new();
    }

    let Some(violation) = violation_of(name) else {
        return Vec::new();
    };

    code.calls_of(SESSIONS)
        .filter(|(_, call)| call.method.eq_ignore_ascii_case("start"))
        .map(|(line, _)| (line, violation.clone()))
        .collect()
}

fn violation_of(name: &str) -> Option<Violation> {
    if name == "SignIn" {
        return None;
    }

    let Some(way) = way_to_sign_in(name) else {
        return Some(badly_named(name));
    };

    if !has_permitted_letters(way) {
        return Some(wrong_letters(name));
    }

    let method = snake_case(way);

    (method.len() > MAX_LENGTH).then(|| too_long(&method))
}

fn way_to_sign_in(name: &str) -> Option<&str> {
    name.strip_prefix("SignInWith")
        .filter(|way| !way.is_empty() && !way.starts_with(char::is_lowercase))
}

fn has_permitted_letters(way: &str) -> bool {
    way.starts_with(|first: char| first.is_ascii_uppercase())
        && way.chars().all(|letter| letter.is_ascii_alphanumeric())
}

/// `PINCode` gives `pin_code`, as in the core.
fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    let mut letters = name.chars().peekable();
    let mut previous = None;

    while let Some(letter) = letters.next() {
        if previous.is_some_and(|previous| starts_a_word(previous, letter, letters.peek())) {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
        previous = Some(letter);
    }

    snake
}

fn starts_a_word(previous: char, letter: char, next: Option<&char>) -> bool {
    let ends_capitals = previous.is_ascii_uppercase() && next.is_some_and(char::is_ascii_lowercase);

    letter.is_ascii_uppercase()
        && (previous.is_ascii_lowercase() || previous.is_ascii_digit() || ends_capitals)
}

fn badly_named(name: &str) -> Violation {
    Violation::new(
        "J15",
        "an action that opens a session is named SignIn or SignInWith…, because the list of \
         sessions shows the way from this name",
        format!("Rename {name}, like SignInWithBadge"),
    )
}

fn wrong_letters(name: &str) -> Violation {
    Violation::new(
        "J15",
        "after SignInWith comes a capital letter, then only digits and letters without accents",
        format!("Rename {name}, like SignInWithBadge"),
    )
}

fn too_long(method: &str) -> Violation {
    Violation::new(
        "J15",
        format!(
            "the way to sign in has {MAX_LENGTH} characters at most, and {method} has {}",
            method.len()
        ),
        "Shorten the name of the action, like SignInWithBadge",
    )
}
