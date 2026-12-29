use std::fmt::{self, Display};

/// The order of the fields is the order of the list that a person reads.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Refusal {
    pub(crate) file: String,
    pub(crate) line: Option<u32>,
    pub(crate) fault: Fault,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Fault {
    pub(crate) what: String,
    pub(crate) how: String,
    /// PHP itself refuses some files: they break no rule of Orbel.
    pub(crate) rule: Option<&'static str>,
}

impl Fault {
    pub(crate) fn new(rule: &'static str, what: impl Into<String>, how: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            how: how.into(),
            rule: Some(rule),
        }
    }

    pub(crate) fn at(self, file: &str, line: Option<u32>) -> Refusal {
        Refusal {
            file: file.to_owned(),
            line,
            fault: self,
        }
    }
}

impl Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.file)?;
        if let Some(line) = self.line {
            write!(formatter, ":{line}")?;
        }
        write!(formatter, ": {}. {}.", self.fault.what, self.fault.how)?;

        self.fault
            .rule
            .map_or(Ok(()), |rule| write!(formatter, " ({rule})"))
    }
}
