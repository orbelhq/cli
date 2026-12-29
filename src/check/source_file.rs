use std::fmt::{self, Display};

use crate::check::violation::Violation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Domain,
    Application,
    Infrastructure,
    EntryPoints,
}

impl Layer {
    pub(crate) fn from_folder(folder: &str) -> Option<Self> {
        match folder {
            "Domain" => Some(Self::Domain),
            "Application" => Some(Self::Application),
            "Infrastructure" => Some(Self::Infrastructure),
            "EntryPoints" => Some(Self::EntryPoints),
            _ => None,
        }
    }
}

impl Display for Layer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Domain => "the domain",
            Self::Application => "the application",
            Self::Infrastructure => "the infrastructure",
            Self::EntryPoints => "the entry points",
        })
    }
}

pub(crate) struct SourceFile {
    pub(crate) path: String,
    pub(crate) domain: String,
    pub(crate) layer: Layer,
}

impl SourceFile {
    pub(crate) fn new(path: &str) -> Result<Self, Violation> {
        let parts: Vec<&str> = path.split('/').skip(1).collect();

        match parts.as_slice() {
            [_] => Err(Violation::new(
                "S9",
                "a file of src/ is in a domain",
                "Move it to the layer of a domain, like src/Orders/Domain/",
            )),
            ["Shared", rest @ ..] if !matches!(rest, ["Domain", _] | ["Domain", "Errors", _]) => {
                Err(Violation::new(
                    "S6",
                    "src/Shared/ holds only Domain/, for a value that several domains share",
                    "Move the file to the domain that needs it",
                ))
            }
            [domain, layer, rest @ ..] => Self::in_layer(path, domain, (layer, rest)),
            [] => Err(no_layer()),
        }
    }

    fn in_layer(
        path: &str,
        domain: &str,
        (layer, rest): (&str, &[&str]),
    ) -> Result<Self, Violation> {
        let layer = Layer::from_folder(layer).ok_or_else(no_layer)?;

        match (layer, rest) {
            (_, [_]) | (Layer::Domain, ["Errors" | "Events", _]) => Ok(Self {
                path: path.to_owned(),
                domain: domain.to_owned(),
                layer,
            }),
            _ => Err(Violation::new(
                "S5",
                "a layer has no folder, except Domain/Errors/ and Domain/Events/",
                "Move the file up, or give this part its own domain",
            )),
        }
    }

    /// The name that PSR-4 gives to the class of this file.
    pub(crate) fn expected_class(&self) -> String {
        let name = self
            .path
            .trim_start_matches("src/")
            .trim_end_matches(".php");

        format!("App\\{}", name.replace('/', "\\"))
    }

    /// Routes, listeners, schedules and channels are instructions, without a class.
    pub(crate) fn holds_instructions(&self) -> bool {
        self.layer == Layer::EntryPoints
            || self.path == "src/Notifications/Infrastructure/Channels.php"
    }

    pub(crate) fn is_queries(&self) -> bool {
        self.layer == Layer::Infrastructure && self.path.ends_with("Queries.php")
    }
}

fn no_layer() -> Violation {
    Violation::new(
        "S1",
        "a domain holds only Domain/, Application/, Infrastructure/ and EntryPoints/",
        "Move the file to one of them",
    )
}
