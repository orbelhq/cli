use std::fmt::{self, Display};
use std::process::ExitCode;

#[derive(Debug)]
pub(crate) enum Failure {
    /// Well written, but it cannot be done.
    Refused(String),
    /// Not written as it should be.
    Misused(String),
}

impl Failure {
    pub(crate) fn refused(text: impl Into<String>) -> Self {
        Self::Refused(text.into())
    }

    pub(crate) fn during<E: Display>(what: impl Display) -> impl FnOnce(E) -> Self {
        move |error| Self::Refused(format!("{what}: {error}"))
    }

    pub(crate) fn code(&self) -> ExitCode {
        match self {
            Self::Refused(_) => ExitCode::from(1),
            Self::Misused(_) => ExitCode::from(2),
        }
    }
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(text) | Self::Misused(text) => formatter.write_str(text),
        }
    }
}
