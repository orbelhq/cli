mod address;

use address::Address;

use super::domain_files::DomainFiles;
use crate::check::parser;
use crate::check::php_code::{PhpCode, ReferenceKind, Route, short_name};
use crate::check::rules::addresses;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::project::php_file::PhpFile;

/// The only file of routes of a domain (E1).
pub(super) struct Routes<'domain> {
    file: &'domain PhpFile,
    code: PhpCode,
}

/// `Route::post('/v1/invoices/{invoiceId}/cancel', CancelInvoice::class);`
pub(super) struct NewRoute<'domain> {
    file: &'domain PhpFile,
    pub(super) path: String,
    pub(super) line: String,
    /// The complete name of the class that answers.
    class: String,
}

impl<'domain> Routes<'domain> {
    pub(super) fn of(domain: &'domain DomainFiles) -> Result<Self, Failure> {
        let files: Vec<_> = domain
            .in_layer(Layer::EntryPoints)
            .filter(|file| file.path.ends_with("Routes.php"))
            .collect();
        let [file] = files.as_slice() else {
            return Err(Failure::refused(format!(
                "src/{}/EntryPoints has {} files that end with Routes.php, and orbel needs one. \
                 Nothing was written.",
                domain.name,
                files.len()
            )));
        };
        file.refuse_an_error()?;

        Ok(Self {
            file,
            code: parser::parse(&file.text),
        })
    }

    pub(super) fn address_of_one(&self, aggregate: &str) -> Result<Address<'_>, Failure> {
        Address::of_one(aggregate, self.all())
    }

    pub(super) fn new_action(
        &self,
        path: String,
        class: String,
    ) -> Result<NewRoute<'domain>, Failure> {
        let action = short_name(&class);

        if self.file.uses_the_name(action) {
            return Err(Failure::refused(format!(
                "{} already uses another class named {action}, so nothing was written. Give \
                 another name.",
                self.file.path
            )));
        }
        let line = format!("Route::post('{path}', {action}::class);");

        self.refuse_the_same("POST", &path)?;

        Ok(NewRoute {
            file: self.file,
            path,
            line,
            class,
        })
    }

    pub(super) fn new_query(
        &self,
        path: String,
        method: ClassMethod<'_>,
    ) -> Result<NewRoute<'domain>, Failure> {
        let ClassMethod { class, name } = method;
        let line = format!(
            "Route::get('{path}', {}::class, '{name}');",
            short_name(class)
        );

        refuse_too_many_levels(&path)?;
        self.refuse_the_same("GET", &path)?;

        Ok(NewRoute {
            file: self.file,
            path,
            line,
            class: class.to_owned(),
        })
    }

    fn refuse_the_same(&self, method: &str, path: &str) -> Result<(), Failure> {
        let is_taken = self
            .all()
            .any(|route| route.method.eq_ignore_ascii_case(method) && route.path == path);

        if is_taken {
            return Err(Failure::refused(format!(
                "{} already has {method} {path}, so nothing was written. Give another name.",
                self.file.path
            )));
        }

        Ok(())
    }

    fn all(&self) -> impl Iterator<Item = &Route> {
        self.code
            .references
            .iter()
            .filter_map(|reference| match &reference.kind {
                ReferenceKind::Route(route) => Some(route),
                _ => None,
            })
    }
}

fn refuse_too_many_levels(path: &str) -> Result<(), Failure> {
    let route = Route {
        method: "get".to_owned(),
        path: path.to_owned(),
    };

    if addresses::has_too_many_levels(&route) {
        return Err(Failure::refused(format!(
            "An address has two levels at most, and {path} has more, so nothing was written. Write \
             this method yourself, with a shorter address."
        )));
    }

    Ok(())
}

/// The complete name of a class, with one of its methods.
#[derive(Clone, Copy)]
pub(super) struct ClassMethod<'name> {
    pub(super) class: &'name str,
    pub(super) name: &'name str,
}

impl NewRoute<'_> {
    pub(super) fn file_path(&self) -> &str {
        &self.file.path
    }

    pub(super) fn write(&self) -> Result<PhpFile, Failure> {
        self.file
            .with_class(&self.class)
            .and_then(|file| file.with_last_line(&self.line))
            .ok_or_else(|| {
                Failure::refused(format!(
                    "orbel cannot add an address to {}, so nothing was written. The file needs a \
                     use line, and an end without return, exit or ?>.",
                    self.file.path
                ))
            })
    }
}
