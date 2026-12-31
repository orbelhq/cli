mod addresses;
mod comparison;
mod contract;
mod events;
mod migrations;
mod shape;

use std::path::Path;

use time::OffsetDateTime;

use super::violation::Diagnostic;
use crate::failure::Failure;
use crate::project::approval::Approval;

pub(super) struct Compatibility {
    pub(super) broken: Vec<Diagnostic>,
    pub(super) reminders: Vec<Diagnostic>,
}

pub(super) fn compare(
    root: &Path,
    last: &Approval,
    now: &Approval,
) -> Result<Compatibility, Failure> {
    let today = OffsetDateTime::now_utc().date().to_string();
    let (approved, api) = (last.api()?, now.api()?);
    let broken = addresses::broken(&approved, &api, &today)
        .into_iter()
        .chain(events::broken(&approved.events, &api.events))
        .chain(migrations::broken(
            root,
            &last.migrations()?,
            &now.migrations()?,
        ))
        .collect();

    Ok(Compatibility {
        broken,
        reminders: addresses::ended(&api, &today),
    })
}
