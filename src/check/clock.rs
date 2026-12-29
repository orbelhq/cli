use php_ast::owned::{Arg, ExprKind};

const RANDOM_FUNCTIONS: [&str; 11] = [
    "array_rand",
    "lcg_value",
    "mt_rand",
    "mt_srand",
    "openssl_random_pseudo_bytes",
    "rand",
    "random_bytes",
    "random_int",
    "shuffle",
    "srand",
    "str_shuffle",
];

pub(crate) fn is_random(function: &str) -> bool {
    RANDOM_FUNCTIONS.contains(&function.to_ascii_lowercase().as_str())
}

pub(crate) fn always_reads_the_clock(function: &str) -> bool {
    matches!(
        function.to_ascii_lowercase().as_str(),
        "gettimeofday" | "hrtime" | "microtime" | "time" | "uniqid"
    )
}

/// The other functions read the clock only to replace what they do not receive.
pub(crate) fn reads_the_clock(function: &str, arguments: &[Arg]) -> bool {
    match function.to_ascii_lowercase().as_str() {
        "getdate" | "localtime" => arguments.is_empty(),
        "date" | "gmdate" | "idate" => arguments.len() < 2,
        "gmmktime" | "mktime" => arguments.len() < 6,
        "strtotime" => arguments.len() < 2 && is_relative_date(arguments),
        "date_create" | "date_create_immutable" => is_relative_date(arguments),
        name => always_reads_the_clock(name),
    }
}

pub(crate) fn creates_the_current_date(class: &str, arguments: &[Arg]) -> bool {
    let is_date = ["DateTime", "DateTimeImmutable"]
        .iter()
        .any(|date| date.eq_ignore_ascii_case(class));

    is_date && is_relative_date(arguments)
}

fn is_relative_date(arguments: &[Arg]) -> bool {
    let date = arguments
        .iter()
        .find(|argument| {
            argument
                .name
                .as_ref()
                .is_none_or(|name| name.text.as_ref() as &str == "datetime")
        })
        .and_then(Arg::value);

    match date.map(|date| &date.kind) {
        None | Some(ExprKind::Null) => true,
        Some(ExprKind::String(text)) => !has_a_year(&text.to_string_lossy()),
        Some(_) => false,
    }
}

/// PHP reads four digits alone as an hour, and a text that begins with a sign as a delay from now.
fn has_a_year(date: &str) -> bool {
    date.starts_with('@')
        || (date.len() > 4
            && !date.starts_with(['+', '-'])
            && date
                .split(|letter: char| !letter.is_ascii_digit())
                .any(|digits| digits.len() >= 4))
}
