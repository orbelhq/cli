mod action;
mod domain;
mod domain_files;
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
orbel make domain Person --plural People
orbel make action CancelInvoice --domain Invoices";

pub(crate) fn make(project: &Project, arguments: &[OsString]) -> Result<String, Failure> {
    let arguments: Vec<_> = arguments
        .iter()
        .map(|argument| argument.to_string_lossy())
        .collect();
    let arguments: Vec<_> = arguments.iter().map(AsRef::as_ref).collect();

    match arguments.as_slice() {
        ["domain", name] => domain::make(project, &Names::of_one(name)?),
        ["domain", name, "--plural", plural] => {
            domain::make(project, &Names::with_plural(name, plural)?)
        }
        ["action", name, "--domain", domain] => action::make(project, name, domain),
        _ => Err(Failure::WrongUsage(USAGE.to_owned())),
    }
}
