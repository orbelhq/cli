mod addresses;
mod cache;
mod class_place;
mod entities;

use std::collections::HashSet;

use crate::check::input_output;
use crate::check::literals;
use crate::check::origin::{self, Origin};
use crate::check::php_code::{ClassIndex, PhpCode, ReferenceKind};
use crate::check::randomness;
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::{self, Diagnostic, Violation};

/// What can write, so what a read cannot use.
const WRITERS: [&str; 2] = [
    "Orbel\\Persistence\\Connection",
    "Orbel\\Persistence\\Database",
];

pub(crate) fn check(
    file: &SourceFile,
    code: &PhpCode,
    classes: &ClassIndex<'_>,
) -> Vec<Diagnostic> {
    if !code.syntax_errors.is_empty() {
        return syntax_errors(file, code);
    }

    let checker = Checker {
        file,
        classes,
        guards: code.guards().collect(),
    };
    let declarations = code
        .classes
        .iter()
        .filter_map(|class| Some((class.line, class_place::check_class(file, class, classes)?)));
    let references = code
        .references
        .iter()
        .filter_map(|reference| Some((reference.line, checker.check_reference(&reference.kind)?)));

    let entities = code
        .classes
        .iter()
        .flat_map(|class| entities::check(file, class, classes));

    let violations = declarations
        .chain(references)
        .chain(entities)
        .chain(cache::check_calls(file, code));
    let mut diagnostics = violation::first_of_each(&file.path, violations);
    diagnostics.extend(class_place::check_missing_class(file, code));

    diagnostics
}

fn syntax_errors(file: &SourceFile, code: &PhpCode) -> Vec<Diagnostic> {
    code.syntax_errors
        .iter()
        .map(|error| Violation::syntax_error(&error.message).at(&file.path, Some(error.line)))
        .collect()
}

struct Checker<'check> {
    file: &'check SourceFile,
    classes: &'check ClassIndex<'check>,
    guards: HashSet<&'check str>,
}

impl Checker<'_> {
    fn check_reference(&self, kind: &ReferenceKind) -> Option<Violation> {
        match kind {
            ReferenceKind::Import(name) => self.check_import(name),
            ReferenceKind::Guard(name) if self.file.layer == Layer::EntryPoints => {
                self.check_guard(name)
            }
            ReferenceKind::Class(name) | ReferenceKind::Guard(name) => self
                .check_dependency(name)
                .or_else(|| self.check_writer_in_a_read(name)),
            ReferenceKind::ClassMember { class, member } => self.check_class_member(class, member),
            ReferenceKind::Function(name) => self.check_function(name),
            ReferenceKind::CurrentTime(name) => self
                .is_business()
                .then(|| Violation::current_time(self.file.layer, name)),
            ReferenceKind::Superglobal(name) => self.check_outside_the_infrastructure(name),
            ReferenceKind::Text(text) if literals::is_sql(text) => {
                self.check_outside_the_infrastructure("SQL")
            }
            ReferenceKind::Route(route) => addresses::check(route),
            ReferenceKind::FieldCall(_) | ReferenceKind::Text(_) => None,
        }
    }

    fn check_import(&self, name: &str) -> Option<Violation> {
        // The line that gives it to `->guard(…)` has its own answer.
        let is_checked_elsewhere = self.guards.contains(name);

        (!is_checked_elsewhere && !origin::is_allowed_namespace(name))
            .then(|| self.check_dependency(name))
            .flatten()
    }

    fn check_function(&self, name: &str) -> Option<Violation> {
        if randomness::is_random_function(name) {
            return self.check_randomness(&format!("{name}()"));
        }

        self.check_dependency(name)
    }

    fn check_dependency(&self, name: &str) -> Option<Violation> {
        match Origin::of(name) {
            Origin::Php
            | Origin::Project {
                domain: "Shared", ..
            } => None,
            Origin::Project { domain, .. } if domain != self.file.domain => {
                Some(Violation::other_domain(&self.file.domain, name))
            }
            Origin::Project { layer, .. } => self.check_own_domain(name, layer),
            Origin::Kernel => self.check_kernel_class(name),
            Origin::Randomness => self.check_randomness(name),
            Origin::InputOutput | Origin::Library => self.check_outside_the_infrastructure(name),
        }
    }

    fn check_guard(&self, name: &str) -> Option<Violation> {
        let is_in_another_domain = matches!(
            Origin::of(name),
            Origin::Project { domain, .. } if domain != self.file.domain
        );
        // Only the guard of another domain has an exception to the rules of the layers.
        let forbidden = (!is_in_another_domain)
            .then(|| self.check_dependency(name))
            .flatten();

        forbidden.or_else(|| (!self.classes.is_guard(name)).then(|| Violation::not_a_guard(name)))
    }

    fn check_own_domain(&self, name: &str, layer: Option<Layer>) -> Option<Violation> {
        let is_allowed = match (self.file.layer, layer?) {
            (Layer::Domain, used) => used == Layer::Domain,
            (Layer::Application, used) => matches!(used, Layer::Domain | Layer::Application),
            (Layer::Infrastructure, used) => used != Layer::EntryPoints,
            (Layer::EntryPoints, Layer::Infrastructure) => self.classes.is_webhook_signature(name),
            (Layer::EntryPoints, _) => true,
        };

        if !is_allowed {
            return Some(Violation::forbidden_dependency(self.file.layer, name));
        }

        let is_another_action = self.file.layer != Layer::EntryPoints
            && name != self.file.expected_class()
            && self.classes.is_action(name);

        is_another_action.then(|| {
            Violation::new(
                "C10",
                format!("only the entry points start the action {name}"),
                "Put what two actions share in the entity, or let the second one listen to an \
                 event",
            )
        })
    }

    fn check_kernel_class(&self, name: &str) -> Option<Violation> {
        if let Some(violation) = cache::check_use(self.file, name) {
            return Some(violation);
        }

        if !origin::is_allowed_in(self.file.layer, name) {
            return Some(Violation::forbidden_dependency(self.file.layer, name));
        }

        (self.file.layer == Layer::EntryPoints && origin::is_http_client(name)).then(|| {
            Violation::new(
                "C24",
                "an HTTP call starts from the infrastructure only",
                "Write it in a Gateway of Infrastructure/",
            )
        })
    }

    fn check_writer_in_a_read(&self, name: &str) -> Option<Violation> {
        let can_write = WRITERS.contains(&name)
            || name.ends_with("UnitOfWork")
            || name.ends_with("Repository")
            || input_output::is_database(name)
            || self.classes.is_aggregate(name);

        (self.file.is_queries() && can_write).then(|| Violation::writer_in_a_read(name))
    }

    fn check_class_member(&self, class: &str, member: &str) -> Option<Violation> {
        if let Some(violation) = self.check_dependency(class) {
            return Some(violation);
        }

        if origin::is_http_client(class) && member.eq_ignore_ascii_case("fake") {
            return Some(Violation::new(
                "C24",
                "Http::fake() is only for the tests",
                "Remove it from src/",
            ));
        }

        let is_new_identifier = self.file.layer == Layer::Domain
            && member.eq_ignore_ascii_case("new")
            && self.classes.is_identifier(class);

        is_new_identifier.then(|| {
            Violation::new(
                "C7",
                format!("the domain does not create an identifier with {class}::new()"),
                "The action creates it, and gives it to the entity",
            )
        })
    }

    fn check_randomness(&self, name: &str) -> Option<Violation> {
        self.is_business()
            .then(|| Violation::randomness(self.file.layer, name))
    }

    fn check_outside_the_infrastructure(&self, name: &str) -> Option<Violation> {
        (self.file.layer != Layer::Infrastructure)
            .then(|| Violation::forbidden_dependency(self.file.layer, name))
    }

    fn is_business(&self) -> bool {
        matches!(self.file.layer, Layer::Domain | Layer::Application)
    }
}
