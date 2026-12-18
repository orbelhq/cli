//! What the CLI prints: plain text by default, one JSON object with `--json`.

use std::fmt::Write;

pub struct Output {
    pub json: bool,
}

impl Output {
    pub fn new(args: &[String]) -> Self {
        Self {
            json: args.iter().any(|arg| arg == "--json"),
        }
    }

    /// Prints the error, as `{"error": "..."}` with `--json`, and returns the exit code.
    pub fn error(&self, message: &str, code: u8) -> u8 {
        if self.json {
            println!("{{\"error\":{}}}", quote(message));
        } else {
            eprintln!("Error: {message}");
        }

        code
    }
}

pub fn commands_text(version: &str, commands: &[(&str, &str)]) -> String {
    let width = commands.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    let mut text = format!("Orbel CLI {version}\n\nUsage: orbel <command> [options]\n\n");

    for (name, description) in commands {
        let _ = writeln!(text, "  {name:width$}   {description}");
    }

    text.push_str("\nInside a project, every other command runs the project's ./orbel: check, routes, up...");

    text
}

pub fn commands_json(version: &str, commands: &[(&str, &str)]) -> String {
    let items: Vec<String> = commands
        .iter()
        .map(|(name, description)| format!("{{\"name\":{},\"description\":{}}}", quote(name), quote(description)))
        .collect();

    format!("{{\"version\":{},\"commands\":[{}]}}", quote(version), items.join(","))
}

/// The text as a JSON string, quotes included.
pub fn quote(text: &str) -> String {
    let mut quoted = String::from('"');

    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            character if character.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(character));
            }
            character => quoted.push(character),
        }
    }

    quoted.push('"');

    quoted
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quote_escapes_quotes_backslashes_and_control_characters() {
        assert_eq!(quote("a \"b\" \\ c\n\t"), "\"a \\\"b\\\" \\\\ c\\n\\u0009\"");
    }
}
