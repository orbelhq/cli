mod approval;
mod changes;
mod fingerprint;

use std::ffi::OsString;

use crate::check;
use crate::failure::Failure;
use crate::print;
use crate::project::Project;
use crate::terminal;

use approval::Approval;
use fingerprint::Fingerprint;

pub(crate) fn approve(project: &Project, rest: &[OsString]) -> Result<(), Failure> {
    let is_agreed = match rest {
        [] => false,
        [option] if option == "--yes" => true,
        _ => {
            return Err(Failure::WrongUsage(
                "Write: orbel approve, or orbel approve --yes".to_owned(),
            ));
        }
    };

    let code = Fingerprint::of(&project.root)?;
    print(&check::check(project)?)?;
    let last = Approval::last(project)?;
    let now = Approval::of(project, &code)?;

    if last.as_ref() == Some(&now) {
        return print("Everything is already approved.\n");
    }

    print(&changes::describe(last.as_ref(), &now)?)?;

    if !is_agreed {
        ask()?;
    }

    if Fingerprint::of(&project.root)? != code || Approval::last(project)? != last {
        return Err(Failure::refused(
            "The project changed in the meantime, so nothing is approved. Try again.",
        ));
    }

    now.write(project)?;
    print("approved.json is written. Commit it with the code before you publish.\n")
}

fn ask() -> Result<(), Failure> {
    match terminal::ask("\nWrite yes to approve: ")?.as_deref() {
        Some("yes") => Ok(()),
        Some(_) => Err(Failure::refused("Nothing is approved.")),
        None => Err(Failure::refused(
            "Nothing is approved. When a person accepts this list, run: orbel approve --yes",
        )),
    }
}
