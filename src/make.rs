mod action;
mod aggregate;
mod changes;
mod domain;
mod domain_files;
mod event;
mod forbidden_names;
mod names;
mod query;
mod routes;
mod rule;
mod taken_names;
mod words;

use std::ffi::OsString;

use domain_files::DomainFiles;
use names::Names;

use crate::failure::Failure;
use crate::project::Project;

const USAGE: &str = "\
Write one of these lines:
orbel make domain Invoice
orbel make domain Person --plural People
orbel make action CancelInvoice --domain Invoices
orbel make query getInvoiceHistory --domain Invoices
orbel make event InvoiceCancelled --domain Invoices
orbel make rule \"A paid invoice cannot be cancelled.\" --domain Invoices \
--code invoice_already_paid";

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
        ["action", name, "--domain", domain] => {
            action::make(project, name, &DomainFiles::read(project, domain)?)
        }
        ["query", name, "--domain", domain] => {
            query::make(project, name, &DomainFiles::read(project, domain)?)
        }
        ["event", name, "--domain", domain] => {
            event::make(project, name, &DomainFiles::read(project, domain)?)
        }
        ["rule", sentence, "--domain", domain, "--code", code] => {
            let files = DomainFiles::read(project, domain)?;

            rule::make(project, rule::Rule { sentence, code }, &files)
        }
        _ => Err(Failure::WrongUsage(USAGE.to_owned())),
    }
}
