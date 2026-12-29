use php_ast::owned::{ExprKind, StringPart};

pub(crate) fn text_of(literal: &ExprKind) -> Option<String> {
    match literal {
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
pub(crate) fn class_name_in(text: &str) -> Option<String> {
    let name = text.trim_start_matches('\\').split("::").next()?;
    let is_name = name
        .chars()
        .all(|letter| letter.is_alphanumeric() || matches!(letter, '\\' | '_'));

    (is_name && (name.starts_with("App\\") || name.starts_with("Orbel\\"))).then(|| name.to_owned())
}

/// Its words in capitals and its names in small letters tell SQL from a sentence.
pub(crate) fn is_sql(text: &str) -> bool {
    let mut words = text
        .split(|letter: char| letter.is_whitespace() || letter == '(')
        .filter(|word| !word.is_empty());

    text.contains(char::is_lowercase)
        && match words.next() {
            Some("SELECT" | "DELETE") => words.any(|word| word == "FROM"),
            Some("INSERT" | "REPLACE") => words.any(|word| word == "INTO"),
            Some("UPDATE") => words.any(|word| word == "SET"),
            Some("WITH") => words.any(|word| word == "SELECT"),
            Some("FROM" | "TRUNCATE") => words.next().is_some_and(is_table),
            Some("CREATE" | "ALTER" | "DROP") => {
                words.any(|word| matches!(word, "TABLE" | "INDEX" | "VIEW"))
            }
            _ => false,
        }
}

fn is_table(word: &str) -> bool {
    word.trim_start_matches(['"', '`'])
        .starts_with(|letter: char| letter.is_ascii_lowercase())
        || word == "TABLE"
}
