use std::fmt::{self, Display};
use std::process::ExitCode;

/// Why a command stops, in a sentence that says what to do.
#[derive(Debug)]
pub(crate) enum Failure {
    /// The command is well written, and cannot be done.
    Refused(String),
    /// The command is not written as it should be.
    Misused(String),
}

impl Failure {
    pub(crate) fn refused(text: impl Into<String>) -> Self {
        Self::Refused(text.into())
    }

    /// Adds what was being done to an error that does not say it.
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
