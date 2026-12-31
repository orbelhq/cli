use super::gesture::Gesture;
use crate::check::parser;
use crate::check::php_code::{PhpCode, ReferenceKind, short_name};
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::domain_files::DomainFiles;
use crate::make::words;
use crate::project::php_file::PhpFile;

/// The new address of an action, in the only file of routes of its domain (E1).
pub(super) struct NewRoute<'domain> {
    file: &'domain PhpFile,
    /// The address of one aggregate, such as `/v1/invoices/{invoiceId}`.
    parent: String,
    pub(super) path: String,
}

impl<'domain> NewRoute<'domain> {
    pub(super) fn of(gesture: &Gesture, domain: &'domain DomainFiles) -> Result<Self, Failure> {
        let file = only_file(domain)?;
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

        Ok(Self { file, parent, path })
    }

    pub(super) fn file_path(&self) -> &str {
        &self.file.path
    }

    /// `invoices`, for the name of a field.
    pub(super) fn plural(&self) -> String {
        let mut words = self
            .parent
            .rsplit('/')
            .nth(1)
            .unwrap_or_default()
            .split('-');
        let first = words.next().unwrap_or_default().to_owned();

        words.fold(first, |name, word| name + &words::capitalized(word))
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
                    "orbel cannot add a line at the end of {}, so nothing was written.",
                    self.file.path
                ))
            })
    }
}

/// A new version of an address comes after the old one, so the last one is the newest.
fn address_of_one(aggregate: &str, code: &PhpCode) -> Option<String> {
    let end = format!("/{{{}Id}}", words::variable(aggregate));

    code.texts()
        .map(|(_, path)| path)
        .filter(|path| path.ends_with(&end) && path.matches('{').count() == 1)
        .last()
        .map(str::to_owned)
}

fn has_post(code: &PhpCode, path: &str) -> bool {
    code.references.iter().any(|reference| {
        matches!(&reference.kind, ReferenceKind::Route(route)
            if route.method.eq_ignore_ascii_case("post") && route.path == path)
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
            "src/{}/EntryPoints needs one file of routes, like InvoiceRoutes.php, so nothing was \
             written.",
            domain.name
        ))),
    }
}
