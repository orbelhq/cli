use std::collections::HashSet;

use crate::check::input_output;
use crate::check::literals;
use crate::check::origin::{self, Origin};
use crate::check::php_code::{Class, ClassIndex, PhpCode, ReferenceKind};
use crate::check::randomness;
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::{Diagnostic, Violation};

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
        return code
            .syntax_errors
            .iter()
            .map(|error| Violation::syntax_error(&error.message).at(&file.path, Some(error.line)))
            .collect();
    }

    let checker = Checker { file, classes };
    let mut reported = HashSet::new();
    let declarations = code
        .classes
        .iter()
        .filter_map(|class| Some((class.line, checker.check_class(class)?)));
    let references = code
        .references
        .iter()
        .filter_map(|reference| Some((reference.line, checker.check_reference(&reference.kind)?)));

    declarations
        .chain(references)
        .filter(|(_, violation)| reported.insert(violation.clone()))
        .map(|(line, violation)| violation.at(&file.path, Some(line)))
        .chain(checker.check_missing_class(code))
        .collect()
}

struct Checker<'check> {
    file: &'check SourceFile,
    classes: &'check ClassIndex<'check>,
}

impl Checker<'_> {
    fn check_missing_class(&self, code: &PhpCode) -> Option<Diagnostic> {
        (!self.file.holds_instructions() && code.classes.is_empty()).then(|| {
            Violation::new(
                "N1",
                "this file holds no class",
                format!("By its place, it holds {}", self.file.expected_class()),
            )
            .at(&self.file.path, None)
        })
    }

    fn check_class(&self, class: &Class) -> Option<Violation> {
        let expected = self.file.expected_class();

        if class.name != expected {
            return Some(Violation::new(
                "N1",
                format!("this file holds {}", class.name),
                format!("By its place, it holds only {expected}: move or rename one of them"),
            ));
        }

        (self.file.domain == "Shared" && self.classes.is_aggregate(&class.name)).then(|| {
            Violation::new(
                "S6",
                "an aggregate is not shared",
                "Move it to the domain that owns it: only a value is shared",
            )
        })
    }

    fn check_reference(&self, kind: &ReferenceKind) -> Option<Violation> {
        match kind {
            ReferenceKind::Import(name) if origin::is_allowed_namespace(name) => None,
            ReferenceKind::Class(name) => self
                .check_dependency(name)
                .or_else(|| self.check_writer_in_a_read(name)),
            ReferenceKind::ClassMember { class, member } => self.check_class_member(class, member),
            ReferenceKind::Function(name) if randomness::is_random_function(name) => {
                self.check_randomness(&format!("{name}()"))
            }
            ReferenceKind::Import(name) | ReferenceKind::Function(name) => {
                self.check_dependency(name)
            }
            ReferenceKind::CurrentTime(name) => self
                .is_business()
                .then(|| Violation::current_time(self.file.layer, name)),
            ReferenceKind::Superglobal(name) => self.check_outside_the_infrastructure(name),
            ReferenceKind::Text(text) if literals::is_sql(text) => {
                self.check_outside_the_infrastructure("SQL")
            }
            ReferenceKind::Text(_) => None,
        }
    }

    fn check_dependency(&self, name: &str) -> Option<Violation> {
        match Origin::of(name) {
            Origin::Php
            | Origin::Project {
                domain: "Shared", ..
            } => None,
            Origin::Project { domain, .. }
                if domain != self.file.domain && !self.can_guard_a_route(name) =>
            {
                Some(Violation::other_domain(&self.file.domain, name))
            }
            Origin::Project { layer, .. } => self.check_own_domain(name, layer),
            Origin::Kernel => self.check_kernel_class(name),
            Origin::Randomness => self.check_randomness(name),
            Origin::InputOutput | Origin::Library => self.check_outside_the_infrastructure(name),
        }
    }

    fn can_guard_a_route(&self, name: &str) -> bool {
        self.file.layer == Layer::EntryPoints && self.classes.is_guard(name)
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

        (self.file.is_queries() && can_write).then(|| {
            Violation::new(
                "D2",
                format!("a read does not go through {name}"),
                "Read the table with Orbel\\Persistence\\Reads, and answer a view",
            )
        })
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
