mod changes;

use std::ffi::OsString;

use crate::check;
use crate::failure::Failure;
use crate::print;
use crate::project::Project;
use crate::project::approval::Approval;
use crate::project::approval::fingerprint::Fingerprint;
use crate::terminal;

pub(crate) fn approve(project: &Project, rest: &[OsString]) -> Result<(), Failure> {
    let is_agreed = says_yes(rest)?;
    print(&check::format(project)?)?;
    let code = Fingerprint::of(&project.root)?;
    check::before_an_approval(project)?;
    let last = Approval::last(project)?;
    let now = Approval::of(project, &code)?;

    if let Some(last) = &last {
        print(&check::published(project, last, &now)?)?;
    }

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

fn says_yes(options: &[OsString]) -> Result<bool, Failure> {
    match options {
        [] => Ok(false),
        [option] if option == "--yes" => Ok(true),
        _ => Err(Failure::WrongUsage(
            "Write: orbel approve, or orbel approve --yes".to_owned(),
        )),
    }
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
