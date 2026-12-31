use crate::check::class_index::ClassIndex;
use crate::check::php_code::{Class, PhpCode};
use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};

/// The parents of what the business refuses.
const REFUSALS: [&str; 3] = [
    "Orbel\\Domain\\Error\\Invalid",
    "Orbel\\Domain\\Error\\Conflict",
    "Orbel\\Domain\\Error\\Missing",
];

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

    check_refusal(file, class, classes)
        .or_else(|| check_channel_message(class, classes))
        .or_else(|| check_shared_aggregate(file, class, classes))
}

fn check_refusal(file: &SourceFile, class: &Class, classes: &ClassIndex<'_>) -> Option<Violation> {
    let is_refusal = REFUSALS
        .iter()
        .any(|parent| classes.descends_from(&class.name, parent));

    (is_refusal && !file.is_among_the_errors()).then(|| {
        Violation::new(
            "S5",
            "a refusal of the business stays in Domain/Errors/",
            format!("Move the file to src/{}/Domain/Errors/", file.domain),
        )
    })
}

fn check_channel_message(class: &Class, classes: &ClassIndex<'_>) -> Option<Violation> {
    classes.is_misplaced_channel_message(&class.name).then(|| {
        Violation::new(
            "S4",
            "the message of a channel that the project adds stays in \
             src/Notifications/Application/",
            "Move the file there",
        )
    })
}

fn check_shared_aggregate(
    file: &SourceFile,
    class: &Class,
    classes: &ClassIndex<'_>,
) -> Option<Violation> {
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
