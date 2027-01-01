use std::fmt::{self, Display};

use serde_json::Value;

/// What the official list says of one vulnerability.
pub(super) struct Advisory {
    pub(super) id: String,
    pub(super) package: String,
    title: String,
    link: Option<String>,
}

/// The answer of Composer, for the packages of one lock file.
pub(super) struct KnownList {
    pub(super) advisories: Vec<Advisory>,
    /// The project asks Composer to say nothing of these ones.
    pub(super) ignored: usize,
}

impl KnownList {
    /// Nothing comes back when Composer failed, or could not ask each repository.
    pub(super) fn read(answer: &str) -> Option<Self> {
        let answer: Value = serde_json::from_str(answer).ok()?;
        let values = |name| answer.get(name).map_or(Some(Vec::new()), values_of);

        answer.get("advisories")?;
        if !values("unreachable-repositories")?.is_empty() {
            return None;
        }

        Some(Self {
            advisories: by_package(values("advisories")?)?
                .into_iter()
                .map(Advisory::read)
                .collect::<Option<_>>()?,
            ignored: by_package(values("ignored-advisories")?)?.len(),
        })
    }
}

fn by_package(packages: Vec<&Value>) -> Option<Vec<&Value>> {
    let lists: Vec<_> = packages.into_iter().map(values_of).collect::<Option<_>>()?;

    Some(lists.concat())
}

impl Advisory {
    fn read(advisory: &Value) -> Option<Self> {
        let text = |name| advisory.get(name).and_then(Value::as_str).map(on_one_line);

        Some(Self {
            id: text("advisoryId")?,
            package: text("packageName")?,
            title: text("title")?,
            link: text("link"),
        })
    }
}

/// PHP writes the same list as an array or as an object, and an object has numbers for names.
fn values_of(list: &Value) -> Option<Vec<&Value>> {
    match list {
        Value::Array(values) => Some(values.iter().collect()),
        Value::Object(values) => Some(values.values().collect()),
        _ => None,
    }
}

/// Anybody can publish an advisory, and a terminal obeys some characters.
fn on_one_line(text: &str) -> String {
    text.chars()
        .map(|character| {
            if is_invisible(character) {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// Some of them also change the direction of the text.
fn is_invisible(character: char) -> bool {
    character.is_control()
        || matches!(
            u32::from(character),
            0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f
        )
}

impl Display for Advisory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.title)?;

        self.link
            .as_ref()
            .map_or(Ok(()), |link| write!(formatter, " ({link})"))
    }
}
