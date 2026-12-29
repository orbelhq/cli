use php_ast::owned::{ExprKind, StringPart};

pub(crate) fn written(expression: &ExprKind) -> Option<String> {
    match expression {
        ExprKind::String(text) => Some(text.to_string_lossy().into_owned()),
        ExprKind::Nowdoc(text) => Some(text.value.to_string()),
        ExprKind::Heredoc(text) => Some(join(&text.parts)),
        ExprKind::InterpolatedString(parts) => Some(join(parts)),
        _ => None,
    }
}

fn join(parts: &[StringPart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            StringPart::Literal(text) => text.to_string_lossy().into_owned(),
            _ => "?".to_owned(),
        })
        .collect()
}

/// PHP accepts the name of a class in a text, so a text cannot hide one.
pub(crate) fn class_in(text: &str) -> Option<String> {
    let name = text.trim_start_matches('\\').split("::").next()?;
    let is_name = name
        .chars()
        .all(|letter| letter.is_alphanumeric() || matches!(letter, '\\' | '_'));

    (is_name && (name.starts_with("App\\") || name.starts_with("Orbel\\"))).then(|| name.to_owned())
}

/// SQL is recognized by its words in capitals, so that a sentence is not taken for it.
pub(crate) fn is_sql(text: &str) -> bool {
    let mut words = text.split_whitespace();

    match words.next() {
        Some("SELECT" | "DELETE") => words.any(|word| word == "FROM"),
        Some("INSERT" | "REPLACE") => words.next() == Some("INTO"),
        Some("UPDATE") => words.any(|word| word == "SET"),
        Some("WITH") => words.any(|word| word == "SELECT"),
        Some("FROM") => words.any(|word| word == "WHERE"),
        Some("CREATE" | "ALTER" | "DROP" | "TRUNCATE") => words.any(|word| word == "TABLE"),
        _ => false,
    }
}
