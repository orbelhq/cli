use crate::check::php_code::{Class, PhpCode, ReferenceKind, Role};
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::Violation;

const CACHE: &str = "Orbel\\Cache\\Cache";

/// The list of the layers already refuses the cache in the domain and in the application.
pub(crate) fn check_use(file: &SourceFile, name: &str) -> Option<Violation> {
    let is_refused = name == CACHE
        && matches!(file.layer, Layer::Infrastructure | Layer::EntryPoints)
        && !file.is_queries()
        && !file.is_repository();

    is_refused.then(|| {
        Violation::new(
            "R4",
            "only Queries and repositories use the cache",
            "Move this code to one of them",
        )
    })
}

pub(crate) fn check_calls(file: &SourceFile, code: &PhpCode) -> Vec<(u32, Violation)> {
    code.references
        .iter()
        .filter_map(|reference| match &reference.kind {
            ReferenceKind::FieldCall { field, method } if is_a_cache(&code.classes, field) => {
                Some((reference.line, check_call(file, method)?))
            }
            _ => None,
        })
        .collect()
}

fn check_call(file: &SourceFile, method: &str) -> Option<Violation> {
    match method.to_ascii_lowercase().as_str() {
        "remember" if file.is_repository() => Some(Violation::new(
            "R4",
            "only Queries keep an answer in the cache",
            "Move remember() to them",
        )),
        "forget" if file.is_queries() => Some(Violation::new(
            "R4",
            "only a repository removes an answer from the cache",
            "Call forget() after save()",
        )),
        _ => None,
    }
}

fn is_a_cache(classes: &[Class], field: &str) -> bool {
    classes
        .iter()
        .flat_map(|class| &class.definition.types)
        .any(|named| {
            named.name == CACHE && matches!(&named.role, Role::Field(name) if name == field)
        })
}
