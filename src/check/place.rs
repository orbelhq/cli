use std::fmt::{self, Display};

use crate::check::refusal::Fault;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Domain,
    Application,
    Infrastructure,
    Api,
}

impl Layer {
    pub(crate) fn from_folder(folder: &str) -> Option<Self> {
        match folder {
            "Domain" => Some(Self::Domain),
            "Application" => Some(Self::Application),
            "Infrastructure" => Some(Self::Infrastructure),
            "Api" => Some(Self::Api),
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
            Self::Api => "the api",
        })
    }
}

pub(crate) struct Place {
    pub(crate) file: String,
    pub(crate) domain: String,
    pub(crate) layer: Layer,
}

impl Place {
    pub(crate) fn new(file: &str) -> Result<Self, Fault> {
        let parts: Vec<&str> = file.split('/').skip(1).collect();

        match parts.as_slice() {
            [_] => Err(Fault::new(
                "S9",
                "a file of src/ is in a domain",
                "Move it to the layer of a domain, like src/Orders/Domain/",
            )),
            ["Shared", rest @ ..] if !matches!(rest, ["Domain", _]) => Err(Fault::new(
                "S6",
                "src/Shared/ holds only Domain/",
                "Move the file to the domain that needs it",
            )),
            ["Security", rest @ ..] if !is_in_security(rest) => Err(Fault::new(
                "S1",
                "src/Security/ belongs to the kernel, and holds only Api/Authentication.php, Api/SignIn.php and Infrastructure/",
                "Move the file to a domain with its own name, like src/Accounts/",
            )),
            [domain, layer, rest @ ..] => Self::in_layer(file, domain, (layer, rest)),
            [] => Err(no_layer()),
        }
    }

    fn in_layer(file: &str, domain: &str, (layer, rest): (&str, &[&str])) -> Result<Self, Fault> {
        let layer = Layer::from_folder(layer).ok_or_else(no_layer)?;

        match (layer, rest) {
            (_, [_]) | (Layer::Domain, ["Errors" | "Events", _]) => Ok(Self {
                file: file.to_owned(),
                domain: domain.to_owned(),
                layer,
            }),
            _ => Err(Fault::new(
                "S5",
                "a layer has no folder, except Domain/Errors/ and Domain/Events/",
                "Move the file up, or give this part its own domain",
            )),
        }
    }

    /// The name that PSR-4 gives to the class of this file.
    pub(crate) fn class(&self) -> String {
        let path = self
            .file
            .trim_start_matches("src/")
            .trim_end_matches(".php");

        format!("App\\{}", path.replace('/', "\\"))
    }

    pub(crate) fn is_channels(&self) -> bool {
        self.file == "src/Notifications/Api/Channels.php"
    }

    pub(crate) fn is_queries(&self) -> bool {
        self.layer == Layer::Infrastructure && self.file.ends_with("Queries.php")
    }
}

fn no_layer() -> Fault {
    Fault::new(
        "S1",
        "a domain holds only Domain/, Application/, Infrastructure/ and Api/",
        "Move the file to one of them",
    )
}

fn is_in_security(rest: &[&str]) -> bool {
    matches!(
        rest,
        ["Api", "Authentication.php" | "SignIn.php"] | ["Infrastructure", _]
    )
}
