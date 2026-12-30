use php_ast::owned::{Expr, ExprKind, StringPart};
use php_ast::{AssignOp, BinaryOp};

/// In the place of what only the running code knows.
pub(crate) const UNKNOWN: char = '\u{fffc}';

pub(crate) fn text_of(literal: &ExprKind) -> Option<String> {
    match literal {
        ExprKind::String(text) => Some(text.to_string_lossy().into_owned()),
        ExprKind::Nowdoc(text) => Some(text.value.to_string()),
        ExprKind::Heredoc(text) => Some(join(&text.parts)),
        ExprKind::InterpolatedString(parts) => Some(join(parts)),
        _ => None,
    }
}

/// The pieces of `'FROM orders ' . $condition`, or of `$sql .= $condition`, from left to right.
pub(crate) fn pieces_of(expression: &Expr) -> Vec<&Expr> {
    let mut pieces = Vec::new();
    let mut pending = vec![expression];

    while let Some(expression) = pending.pop() {
        match &expression.kind {
            ExprKind::Binary(operation) if operation.op == BinaryOp::Concat => {
                pending.extend([&operation.right, &operation.left]);
            }
            ExprKind::Assign(operation) if operation.op == AssignOp::Concat => {
                pending.extend([&operation.value, &operation.target]);
            }
            ExprKind::Parenthesized(inside) => pending.push(inside),
            _ => pieces.push(expression),
        }
    }

    pieces
}

pub(crate) fn text_of_pieces(pieces: &[&Expr]) -> String {
    pieces
        .iter()
        .map(|piece| text_of(&piece.kind).unwrap_or_else(|| UNKNOWN.to_string()))
        .collect()
}

fn join(parts: &[StringPart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            StringPart::Literal(text) => text.to_string_lossy().into_owned(),
            _ => UNKNOWN.to_string(),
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

/// A part of a text that the code completes, or a text with such a part.
pub(crate) fn is_a_part_of_sql(text: &str) -> bool {
    let has_an_unknown_part = text.contains(UNKNOWN) || text.contains("%s");
    let has_a_word_of_sql = text
        .split(|letter: char| !letter.is_alphanumeric())
        .any(|word| matches!(word, "WHERE" | "AND" | "OR" | "JOIN" | "FROM"));

    has_a_word_of_sql && (has_an_unknown_part || !is_sql(text)) || holds_only_unknown_parts(text)
}

/// `$sql . $condition` can be SQL, but one value alone is not.
fn holds_only_unknown_parts(text: &str) -> bool {
    text.matches(UNKNOWN).count() > 1
        && text
            .chars()
            .all(|letter| letter == UNKNOWN || letter.is_whitespace())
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
