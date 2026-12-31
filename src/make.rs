mod domain;
mod forbidden_names;
mod names;
mod taken_names;
mod words;

use std::ffi::OsString;

use names::Names;

use crate::failure::Failure;
use crate::project::Project;

const USAGE: &str = "\
Write one of these lines:
orbel make domain Invoice
orbel make domain Person --plural People";

pub(crate) fn make(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let names = match arguments {
        [what, name] if what == "domain" => Names::of_one(&name.to_string_lossy()),
        [what, name, option, plural] if what == "domain" && option == "--plural" => {
            Names::with_plural(&name.to_string_lossy(), &plural.to_string_lossy())
        }
        _ => Err(Failure::WrongUsage(USAGE.to_owned())),
    };

    domain::make(project, &names?)
}
