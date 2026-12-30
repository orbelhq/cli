use std::collections::HashSet;
use std::fmt::{self, Display};

use crate::check::source_file::Layer;

/// The order of the fields is the order of the report.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Diagnostic {
    pub(crate) path: String,
    pub(crate) line: Option<u32>,
    pub(crate) violation: Violation,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Violation {
    message: String,
    hint: String,
    /// A syntax error breaks PHP, and no rule of Orbel.
    rule: Option<&'static str>,
    /// What the person copies, on the lines after the message.
    text_to_copy: Option<&'static str>,
}

impl Violation {
    pub(crate) fn new(
        rule: &'static str,
        message: impl Into<String>,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            message: message.into(),
            hint: hint.into(),
            rule: Some(rule),
            text_to_copy: None,
        }
    }

    pub(crate) fn syntax_error(error: &str) -> Self {
        Self {
            message: format!("PHP cannot read this file: {}", error.trim_end_matches('.')),
            hint: "Correct it first".to_owned(),
            rule: None,
            text_to_copy: None,
        }
    }

    pub(crate) fn forbidden_dependency(layer: Layer, name: &str) -> Self {
        let hint = match layer {
            Layer::Domain => {
                "It knows only PHP and the domain words of the kernel: receive the value as a \
                 parameter"
            }
            Layer::Application => {
                "Ask through an interface of Application/, and write its class in Infrastructure/"
            }
            Layer::Infrastructure => "Move what both need to Application/",
            Layer::EntryPoints => "Call an action or a read of Application/",
        };

        Self::new("S3", format!("{layer} cannot use {name}"), hint)
    }

    pub(crate) fn other_domain(domain: &str, name: &str) -> Self {
        Self::new(
            "S4",
            format!("a domain does not use the inside of another one, {name}"),
            format!(
                "Ask through a Gateway of {domain}, read its table to show it, or listen to its \
                 event by its name in a text, like 'OrderPlaced'"
            ),
        )
    }

    pub(crate) fn not_a_guard(name: &str) -> Self {
        Self::new(
            "J53",
            format!("->guard() takes a guard, and {name} is not one"),
            "Give it a class of Application/ that implements Orbel\\Security\\Guard",
        )
    }

    pub(crate) fn writer_in_a_read(name: &str) -> Self {
        Self::new(
            "D2",
            format!("a read does not go through {name}"),
            "Read the table with Orbel\\Persistence\\Reads, and answer a view",
        )
    }

    pub(crate) fn current_time(layer: Layer, name: &str) -> Self {
        Self::new(
            "C7",
            format!("{layer} does not read the time with {name}"),
            "The time is in $caller->now: the action gives it to the entity",
        )
    }

    pub(crate) fn randomness(layer: Layer, name: &str) -> Self {
        Self::new(
            "C7",
            format!("{layer} does not use chance with {name}"),
            "Receive the value as a parameter. Only a new identifier uses chance, and the action \
             creates it",
        )
    }

    pub(crate) fn followed_by(self, text: &'static str) -> Self {
        Self {
            text_to_copy: Some(text.trim_end()),
            ..self
        }
    }

    pub(crate) fn at(self, path: &str, line: Option<u32>) -> Diagnostic {
        Diagnostic {
            path: path.to_owned(),
            line,
            violation: self,
        }
    }
}

/// The first line where a file breaks a rule is enough.
pub(crate) fn first_of_each(
    path: &str,
    violations: impl Iterator<Item = (u32, Violation)>,
) -> Vec<Diagnostic> {
    let mut reported = HashSet::new();

    violations
        .filter(|(_, violation)| reported.insert(violation.clone()))
        .map(|(line, violation)| violation.at(path, Some(line)))
        .collect()
}

impl Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Violation {
            message,
            hint,
            rule,
            text_to_copy,
        } = &self.violation;

        formatter.write_str(&self.path)?;
        if let Some(line) = self.line {
            write!(formatter, ":{line}")?;
        }
        write!(formatter, ": {message}. {hint}.")?;

        if let Some(rule) = rule {
            write!(formatter, " ({rule})")?;
        }

        text_to_copy.map_or(Ok(()), |text| write!(formatter, "\n{text}"))
    }
}
