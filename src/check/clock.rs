use php_ast::owned::{Arg, ArgKind, Expr, ExprKind};

use crate::check::literals;

pub(crate) fn always_reads_the_clock(function: &str) -> bool {
    matches!(
        function.to_ascii_lowercase().as_str(),
        "gettimeofday" | "hrtime" | "microtime" | "time" | "uniqid"
    )
}

/// The other functions read the clock only to replace what they do not receive.
pub(crate) fn reads_the_clock(function: &str, arguments: &[Arg]) -> bool {
    let is_missing = |count: usize| arguments.len() < count && !has_a_spread(arguments);

    match function.to_ascii_lowercase().as_str() {
        "getdate" | "localtime" | "unixtojd" => is_missing(1),
        "date" | "gmdate" | "idate" => is_missing(2),
        "gmmktime" | "mktime" => is_missing(6),
        "strtotime" => is_missing(2) && is_relative_date(arguments),
        "date_create" | "date_create_immutable" => is_relative_date(arguments),
        "date_create_from_format" | "date_create_immutable_from_format" => {
            leaves_the_time_to_the_clock(arguments)
        }
        name => always_reads_the_clock(name),
    }
}

pub(crate) fn is_date(class: &str) -> bool {
    ["DateTime", "DateTimeImmutable"]
        .iter()
        .any(|date| date.eq_ignore_ascii_case(class))
}

pub(crate) fn is_relative_date(arguments: &[Arg]) -> bool {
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
        Some(_) => date
            .and_then(first_text)
            .is_some_and(|text| text.starts_with(['+', '-'])),
    }
}

/// `createFromFormat()` takes from the clock each part of the date that its format does not name, but not
/// the hour once the format names a part of it.
pub(crate) fn leaves_the_time_to_the_clock(arguments: &[Arg]) -> bool {
    let format = arguments.first().and_then(Arg::value).and_then(first_text);
    let Some(format) = format else {
        return false;
    };
    let has_any = |letters: &[char]| format.contains(letters);
    let is_complete = has_any(&['Y', 'y', 'X', 'x'])
        && (has_any(&['z']) || has_any(&['m', 'n', 'M', 'F']) && has_any(&['d', 'j']))
        && has_any(&['H', 'G', 'h', 'g', 'i', 's', 'u', 'v']);

    !is_complete && !has_any(&['!', '|', 'U'])
}

fn has_a_spread(arguments: &[Arg]) -> bool {
    arguments
        .iter()
        .any(|argument| matches!(argument.kind, ArgKind::Spread(_)))
}

/// `'+' . $days . ' days'` begins with a text, whatever follows it.
fn first_text(expression: &Expr) -> Option<String> {
    match &expression.kind {
        ExprKind::Binary(operation) => first_text(&operation.left),
        literal => literals::text_of(literal),
    }
}

/// PHP reads four digits alone as an hour, and a number after a sign as a delay from now.
fn has_a_year(date: &str) -> bool {
    date.starts_with('@') || (date.len() > 4 && date.split_whitespace().any(names_a_year))
}

fn names_a_year(word: &str) -> bool {
    !word.starts_with(['+', '-'])
        && word
            .split(|letter: char| !letter.is_ascii_digit())
            .any(|digits| matches!(digits.len(), 4 | 8 | 14))
}
