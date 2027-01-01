pub(crate) mod addresses;
mod cache;
mod class_place;
mod entities;
mod references;
mod sessions;
mod silenced_tools;
mod sizes;

use crate::check::class_index::ClassIndex;
use crate::check::php_code::PhpCode;
use crate::check::source_file::SourceFile;
use crate::check::violation::{self, Diagnostic, Violation};

pub(crate) fn check(
    file: &SourceFile,
    code: &PhpCode,
    classes: &ClassIndex<'_>,
) -> Vec<Diagnostic> {
    if !code.syntax_errors.is_empty() {
        return syntax_errors(&file.path, code);
    }

    let declarations = code
        .classes
        .iter()
        .filter_map(|class| Some((class.line, class_place::check_class(file, class, classes)?)));
    let references = references::check(file, code, classes);
    let entities = code
        .classes
        .iter()
        .flat_map(|class| entities::check(file, class, classes));

    let violations = declarations
        .chain(references)
        .chain(entities)
        .chain(cache::check_calls(file, code))
        .chain(sessions::check_calls(file, code))
        .chain(everywhere(code));
    let mut diagnostics = violation::first_of_each(&file.path, violations);
    diagnostics.extend(class_place::check_missing_class(file, code));

    diagnostics
}

/// The other rules do not read the tests.
pub(crate) fn check_test(path: &str, code: &PhpCode) -> Vec<Diagnostic> {
    violation::first_of_each(path, everywhere(code))
}

fn everywhere(code: &PhpCode) -> impl Iterator<Item = (u32, Violation)> {
    silenced_tools::check(code).chain(sizes::check(code))
}

pub(crate) fn syntax_errors(path: &str, code: &PhpCode) -> Vec<Diagnostic> {
    code.syntax_errors
        .iter()
        .map(|error| Violation::syntax_error(&error.message).at(path, Some(error.line)))
        .collect()
}
