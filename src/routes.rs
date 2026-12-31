mod access;
pub(crate) mod address;
mod details;
mod field_limits;
mod groups;
pub(crate) mod program_answer;
mod rate;
mod recurrence;
pub(crate) mod summary;
mod words;

use crate::check::refusals;
use crate::failure::Failure;
use crate::project::Project;

use address::addresses_of;
use groups::Groups;
use summary::Summary;

pub(crate) fn show(project: &Project) -> Result<String, Failure> {
    let summary = Summary::read(&program_answer::read(project)?)?;
    let mut groups = Groups::default();

    groups.add_addresses(&addresses_of(&summary.api));
    groups.add_refusals(&refusals::read(&project.root)?);
    groups.add_listeners(&summary.listeners);
    groups.add_schedules(&summary.schedules);

    if groups.are_empty() {
        return Ok("This project has no address yet. Write the first one in src/.\n".to_owned());
    }

    Ok(groups.to_string())
}
