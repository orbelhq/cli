use std::fmt::{self, Display};

#[derive(Default)]
pub(super) struct Report {
    pub(super) added: usize,
    pub(super) updated: usize,
    pub(super) deleted: usize,
    pub(super) kept: Vec<String>,
}

impl Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            added,
            updated,
            deleted,
            kept,
        } = self;

        if added + updated + deleted == 0 {
            writeln!(formatter, "The files for AI tools: nothing to change.")?;
        } else {
            writeln!(
                formatter,
                "The files for AI tools: {added} added, {updated} updated, {deleted} deleted."
            )?;
        }

        kept.iter()
            .try_for_each(|reason| writeln!(formatter, "Not touched: {reason}"))
    }
}
