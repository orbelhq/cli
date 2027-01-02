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
            ["Shared", rest @ ..] if !holds_a_shared_value(rest) => Err(Violation::new(
                "S6",
                "src/Shared/ holds only Domain/, for a value that several domains share",
                "Move the file to the domain that needs it",
            )),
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

        let misplaced = folder_named_like_a_layer(domain, rest)
            .or_else(|| misplaced_errors_or_events(domain, layer, rest));

        if let Some(violation) = misplaced {
            return Err(violation);
        }

        Ok(Self {
            path: path.to_owned(),
            domain: domain.to_owned(),
            layer,
        })
    }

    /// The name that PSR-4 gives to the class of this file.
    pub(crate) fn expected_class(&self) -> String {
        let name = self
            .path
            .trim_start_matches("src/")
            .trim_end_matches(".php");

        format!("App\\{}", name.replace('/', "\\"))
    }

    /// Routes, listeners, schedules, channels and bindings are instructions, without a class.
    pub(crate) fn holds_instructions(&self) -> bool {
        self.layer == Layer::EntryPoints
            || self.path.starts_with("src/Notifications/Infrastructure/")
                && self.path.ends_with("/Channels.php")
            || self.path == format!("src/{}/Infrastructure/Bindings.php", self.domain)
    }

    pub(crate) fn is_among_the_errors(&self) -> bool {
        self.path
            .starts_with(&format!("src/{}/Domain/Errors/", self.domain))
    }

    pub(crate) fn is_among_the_events(&self) -> bool {
        self.path
            .starts_with(&format!("src/{}/Domain/Events/", self.domain))
    }

    pub(crate) fn is_notification(&self) -> bool {
        self.layer == Layer::Application && self.path.ends_with("Notification.php")
    }

    pub(crate) fn is_repository(&self) -> bool {
        self.layer == Layer::Infrastructure && self.path.ends_with("Repository.php")
    }

    pub(crate) fn is_gateway(&self) -> bool {
        self.layer == Layer::Infrastructure && self.path.ends_with("Gateway.php")
    }

    pub(crate) fn is_queries(&self) -> bool {
        self.layer == Layer::Infrastructure && self.path.ends_with("Queries.php")
    }
}

fn folder_named_like_a_layer(domain: &str, rest: &[&str]) -> Option<Violation> {
    let folder = rest.iter().find(|folder| is_a_layer(folder))?;

    Some(Violation::new(
        "S5",
        "a folder inside a layer cannot have the name of a layer",
        format!("Move the file to src/{domain}/{folder}/, or rename the folder"),
    ))
}

fn misplaced_errors_or_events(domain: &str, layer: Layer, rest: &[&str]) -> Option<Violation> {
    let free_folders = match (layer, rest) {
        (Layer::Domain, ["Errors" | "Events", inside @ ..]) => inside,
        _ => rest,
    };
    let folder = free_folders
        .iter()
        .find(|folder| matches!(**folder, "Errors" | "Events"))?;

    Some(Violation::new(
        "S5",
        "Errors/ and Events/ stay directly in Domain/",
        format!("Move the file to src/{domain}/Domain/{folder}/, or rename the folder"),
    ))
}

fn holds_a_shared_value(rest: &[&str]) -> bool {
    matches!(rest, ["Domain", inside @ ..]
        if !inside.iter().any(|folder| *folder == "Events" || is_a_layer(folder)))
}

fn is_a_layer(folder: &str) -> bool {
    Layer::from_folder(folder).is_some()
}

fn no_layer() -> Violation {
    Violation::new(
        "S1",
        "a domain holds only Domain/, Application/, Infrastructure/ and EntryPoints/",
        "Move the file to one of them",
    )
}
