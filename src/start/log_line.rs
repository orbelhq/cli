use std::iter;

use serde_json::{Map, Value};

const FIRST: [&str; 3] = ["timestamp", "level", "message"];
const STACK: &str = "exception.stacktrace";

/// Writes a line of log for a person, with the same fields. Any other text stays as it is.
pub(super) fn readable(line: &str) -> String {
    let fields = match serde_json::from_str(line) {
        Ok(Value::Object(fields)) if FIRST.iter().all(|name| fields.contains_key(*name)) => fields,
        _ => return format!("{line}\n"),
    };

    let first = FIRST
        .iter()
        .map(|name| fields.get(*name).map(plain).unwrap_or_default());
    let others = fields
        .iter()
        .filter(|(name, _)| !FIRST.contains(&name.as_str()) && *name != STACK)
        .map(|(name, value)| format!("{}={}", harmless(name), plain(value)));
    let line = first.chain(others).collect::<Vec<_>>().join(" ");
    let stack = stack(&fields)
        .lines()
        .map(|line| format!("    {}", harmless(line)));

    iter::once(line)
        .chain(stack)
        .flat_map(|line| [line, "\n".to_owned()])
        .collect()
}

fn stack(fields: &Map<String, Value>) -> &str {
    fields
        .get(STACK)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn plain(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), harmless)
}

/// A value may come from a client: it cannot start a line, nor give an order to the terminal.
fn harmless(text: &str) -> String {
    text.chars()
        .flat_map(|one| {
            let escaped = one.is_control().then(|| one.escape_default());
            let kept = escaped.is_none().then_some(one);

            escaped.into_iter().flatten().chain(kept)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_same_fields_without_json() {
        let line = r#"{"timestamp":"2026-12-27T23:39:18.317Z","level":"info","message":"HTTP request","http.route":"/v1/orders","duration_ms":12.4}"#;

        assert_eq!(
            readable(line),
            "2026-12-27T23:39:18.317Z info HTTP request duration_ms=12.4 http.route=/v1/orders\n"
        );
    }

    #[test]
    fn puts_the_stack_under_the_line() {
        let line =
            r#"{"timestamp":"t","level":"error","message":"m","exception.stacktrace":"one\ntwo"}"#;

        assert_eq!(readable(line), "t error m\n    one\n    two\n");
    }

    #[test]
    fn a_value_cannot_make_a_line_nor_move_the_cursor() {
        let line = r#"{"timestamp":"t","level":"info","message":"m","url.path":"/a\n2026 error \u001b[2J"}"#;

        assert_eq!(
            readable(line),
            "t info m url.path=/a\\n2026 error \\u{1b}[2J\n"
        );
    }

    #[test]
    fn keeps_what_is_not_a_line_of_log() {
        for line in ["Your code is 123", r#"{"any":"json"}"#, "12", ""] {
            assert_eq!(readable(line), format!("{line}\n"));
        }
    }
}
