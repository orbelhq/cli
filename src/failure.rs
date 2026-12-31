use std::fmt::{self, Display};
use std::process::ExitCode;

#[derive(Debug)]
pub(crate) enum Failure {
    /// Well written, but it cannot be done.
    Refused(String),
    /// Not written as it should be.
    WrongUsage(String),
}

impl Failure {
    pub(crate) fn refused(text: impl Into<String>) -> Self {
        Self::Refused(text.into())
    }

    pub(crate) fn during<E: Display>(what: impl Display) -> impl FnOnce(E) -> Self {
        move |error| Self::Refused(format!("{what}: {error}"))
    }

    pub(crate) fn and(self, second: Result<(), Self>) -> Self {
        match second {
            Ok(()) => self,
            Err(second) => Self::refused(format!("{self}\n{second}")),
        }
    }

    pub(crate) fn code(&self) -> ExitCode {
        match self {
            Self::Refused(_) => ExitCode::from(1),
            Self::WrongUsage(_) => ExitCode::from(2),
        }
    }
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(text) | Self::WrongUsage(text) => formatter.write_str(text),
        }
    }
}
