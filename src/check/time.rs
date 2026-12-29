use php_ast::owned::{Arg, ExprKind};

const CLOCK_AND_CHANCE: [&str; 26] = [
    "array_rand",
    "date",
    "date_create",
    "date_create_immutable",
    "getdate",
    "gettimeofday",
    "gmdate",
    "gmmktime",
    "hrtime",
    "idate",
    "lcg_value",
    "localtime",
    "microtime",
    "mktime",
    "mt_rand",
    "mt_srand",
    "openssl_random_pseudo_bytes",
    "rand",
    "random_bytes",
    "random_int",
    "shuffle",
    "srand",
    "str_shuffle",
    "strtotime",
    "time",
    "uniqid",
];

pub(crate) fn is_clock_or_chance(function: &str) -> bool {
    CLOCK_AND_CHANCE.contains(&function.to_ascii_lowercase().as_str())
}

/// PHP completes a date with the current time, unless its text says everything.
pub(crate) fn is_current(class: &str, arguments: &[Arg]) -> bool {
    let is_date = ["DateTime", "DateTimeImmutable"]
        .iter()
        .any(|date| date.eq_ignore_ascii_case(class));

    is_date
        && match arguments
            .first()
            .and_then(Arg::value)
            .map(|value| &value.kind)
        {
            None | Some(ExprKind::Null) => true,
            Some(ExprKind::String(text)) => !is_absolute(&text.to_string_lossy()),
            Some(_) => false,
        }
}

fn is_absolute(date: &str) -> bool {
    date.starts_with('@')
        || date.split_once('-').is_some_and(|(year, _)| {
            year.len() == 4 && year.bytes().all(|byte| byte.is_ascii_digit())
        })
}
