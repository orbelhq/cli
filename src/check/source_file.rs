use std::fmt::{self, Display};

use crate::check::violation::Violation;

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
            ["Security", rest @ ..] if !is_in_security(rest) => Err(Violation::new(
                "S1",
                "src/Security/ belongs to the kernel, and holds only Api/Authentication.php, \
                 Api/SignIn.php, Api/OutsideAccounts.php and Infrastructure/",
                "Move the file to a domain with its own name, like src/Accounts/",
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

    pub(crate) fn is_channels(&self) -> bool {
        self.path == "src/Notifications/Api/Channels.php"
    }

    pub(crate) fn is_queries(&self) -> bool {
        self.layer == Layer::Infrastructure && self.path.ends_with("Queries.php")
    }
}

fn no_layer() -> Violation {
    Violation::new(
        "S1",
        "a domain holds only Domain/, Application/, Infrastructure/ and Api/",
        "Move the file to one of them",
    )
}

fn is_in_security(rest: &[&str]) -> bool {
    matches!(
        rest,
        [
            "Api",
            "Authentication.php" | "OutsideAccounts.php" | "SignIn.php"
        ] | ["Infrastructure", _]
    )
}
