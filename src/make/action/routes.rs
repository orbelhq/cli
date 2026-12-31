use std::cmp::Reverse;

use super::gesture::Gesture;
use crate::check::parser;
use crate::check::php_code::{PhpCode, ReferenceKind, Route, short_name};
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::domain_files::DomainFiles;
use crate::make::words;
use crate::project::php_file::PhpFile;

/// The new address of an action, in the only file of routes of its domain (E1).
pub(super) struct NewRoute<'domain> {
    file: &'domain PhpFile,
    pub(super) path: String,
}

impl<'domain> NewRoute<'domain> {
    pub(super) fn of(gesture: &Gesture, domain: &'domain DomainFiles) -> Result<Self, Failure> {
        let file = only_file(domain)?;
        file.refuse_an_error()?;
        let code = parser::parse(&file.text);
        let aggregate = short_name(&gesture.aggregate);
        let parent = address_of_one(aggregate, &code).ok_or_else(|| {
            Failure::refused(format!(
                "{} has no address like /v1/{}/{{{}Id}}, so nothing was written.",
                file.path,
                words::address(aggregate),
                words::variable(aggregate)
            ))
        })?;
        let path = format!("{parent}/{}", gesture.address());

        if has_post(&code, &path) {
            return Err(Failure::refused(format!(
                "{} already has POST {path}, so nothing was written. Give another name.",
                file.path
            )));
        }

        Ok(Self { file, path })
    }

    pub(super) fn file_path(&self) -> &str {
        &self.file.path
    }

    pub(super) fn line(&self, action: &str) -> String {
        format!("Route::post('{}', {action}::class);", self.path)
    }

    pub(super) fn write(&self, class: &str) -> Result<PhpFile, Failure> {
        let action = short_name(class);
        let line = self.line(action);

        if self.file.uses_the_name(action) {
            return Err(Failure::refused(format!(
                "{} already uses another class named {action}, so nothing was written. Give \
                 another name.",
                self.file.path
            )));
        }

        self.file
            .with_import(class)
            .and_then(|file| file.with_last_line(&line))
            .ok_or_else(|| {
                Failure::refused(format!(
                    "orbel cannot add an address to {}, so nothing was written. The file needs a \
                     use line, and an end without return, exit or ?>.",
                    self.file.path
                ))
            })
    }
}

/// `/v2/invoices/{invoiceId}` comes before `/v1/invoices/{invoiceId}`, and both come before the
/// longer `/v1/admin/invoices/{invoiceId}`.
fn address_of_one<'code>(aggregate: &str, code: &'code PhpCode) -> Option<&'code str> {
    let end = format!("/{{{}Id}}", words::variable(aggregate));

    routes(code)
        .map(|route| route.path.as_str())
        .filter(|path| path.ends_with(&end) && path.matches('{').count() == 1)
        .max_by_key(|path| (Reverse(path.matches('/').count()), *path))
}

fn has_post(code: &PhpCode, path: &str) -> bool {
    routes(code).any(|route| route.method.eq_ignore_ascii_case("post") && route.path == path)
}

fn routes(code: &PhpCode) -> impl Iterator<Item = &Route> {
    code.references
        .iter()
        .filter_map(|reference| match &reference.kind {
            ReferenceKind::Route(route) => Some(route),
            _ => None,
        })
}

fn only_file(domain: &DomainFiles) -> Result<&PhpFile, Failure> {
    let files: Vec<_> = domain
        .in_layer(Layer::EntryPoints)
        .filter(|file| file.path.ends_with("Routes.php"))
        .collect();

    match files.as_slice() {
        [file] => Ok(file),
        _ => Err(Failure::refused(format!(
            "src/{}/EntryPoints has {} files that end with Routes.php, and orbel needs one. \
             Nothing was written.",
            domain.name,
            files.len()
        ))),
    }
}
