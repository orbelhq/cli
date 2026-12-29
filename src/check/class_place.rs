use crate::check::php_code::{Class, ClassIndex, PhpCode};
use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};

pub(crate) fn check_class(
    file: &SourceFile,
    class: &Class,
    classes: &ClassIndex<'_>,
) -> Option<Violation> {
    let expected = file.expected_class();

    if class.name != expected {
        return Some(Violation::new(
            "N1",
            format!("this file holds {}", class.name),
            format!("By its place, it holds only {expected}: move or rename one of them"),
        ));
    }

    (file.domain == "Shared" && classes.is_aggregate(&class.name)).then(|| {
        Violation::new(
            "S6",
            "an aggregate is not shared",
            "Move it to the domain that owns it: only a value is shared",
        )
    })
}

pub(crate) fn check_missing_class(file: &SourceFile, code: &PhpCode) -> Option<Diagnostic> {
    (!file.holds_instructions() && code.classes.is_empty()).then(|| {
        Violation::new(
            "N1",
            "this file holds no class",
            format!("By its place, it holds {}", file.expected_class()),
        )
        .at(&file.path, None)
    })
}
