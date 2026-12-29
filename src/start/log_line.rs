use std::iter;

use serde_json::{Map, Value};

const MAIN_FIELDS: [&str; 3] = ["timestamp", "level", "message"];
const STACK_TRACE_FIELD: &str = "exception.stacktrace";

pub(super) fn readable(line: &str) -> String {
    let fields = match serde_json::from_str(line) {
        Ok(Value::Object(fields)) if MAIN_FIELDS.iter().all(|name| fields.contains_key(*name)) => {
            fields
        }
        _ => return format!("{line}\n"),
    };

    let main_values = MAIN_FIELDS
        .iter()
        .map(|name| fields.get(*name).map(displayed_value).unwrap_or_default());
    let others = fields
        .iter()
        .filter(|(name, _)| !MAIN_FIELDS.contains(&name.as_str()) && *name != STACK_TRACE_FIELD)
        .map(|(name, value)| {
            format!(
                "{}={}",
                escape_control_characters(name),
                displayed_value(value)
            )
        });
    let line = main_values.chain(others).collect::<Vec<_>>().join(" ");
    let stack_trace = stack_trace(&fields)
        .lines()
        .map(|line| format!("    {}", escape_control_characters(line)));

    iter::once(line)
        .chain(stack_trace)
        .flat_map(|line| [line, "\n".to_owned()])
        .collect()
}

fn stack_trace(fields: &Map<String, Value>) -> &str {
    fields
        .get(STACK_TRACE_FIELD)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn displayed_value(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), escape_control_characters)
}

/// A value may come from a client: it must not forge a line or control the terminal.
fn escape_control_characters(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            let escaped = character.is_control().then(|| character.escape_default());
            let kept = escaped.is_none().then_some(character);

            escaped.into_iter().flatten().chain(kept)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_same_fields_without_json() {
        let line = concat!(
            r#"{"timestamp":"2026-12-27T23:39:18.317Z","level":"info","message":"HTTP request","#,
            r#""http.route":"/v1/orders","duration_ms":12.4}"#
        );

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
        let line = concat!(
            r#"{"timestamp":"t","level":"info","message":"m","#,
            r#""url.path":"/a\n2026 error \u001b[2J"}"#
        );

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
