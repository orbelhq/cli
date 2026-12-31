use std::collections::HashSet;

use crate::check::php_code::{Class, PhpCode, ReferenceKind, short_name};
use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};

const LISTEN: &str = "Orbel\\Jobs\\Listen";

pub(crate) fn is_listening(class: &str, method: &str) -> bool {
    class == LISTEN && method.eq_ignore_ascii_case("to")
}

/// The events of the project that nobody listens to.
pub(crate) fn check(files: &[(SourceFile, PhpCode)]) -> Vec<Diagnostic> {
    // The core still refuses the event at the start, when a file hides who listens.
    if files.iter().any(|(_, code)| hides_a_listener(code)) {
        return Vec::new();
    }

    let listened: HashSet<&str> = files.iter().flat_map(|(_, code)| listened(code)).collect();

    files
        .iter()
        .filter(|(file, _)| file.is_among_the_events())
        .flat_map(|(file, code)| code.classes.iter().map(move |class| (file, class)))
        .filter(|(_, class)| {
            !class.definition.is_trait && !listened.contains(short_name(&class.name))
        })
        .map(|(file, class)| nobody_listens(class).at(&file.path, Some(class.line)))
        .collect()
}

/// A name that only the running code knows, or a file that PHP cannot read.
fn hides_a_listener(code: &PhpCode) -> bool {
    let calls = code
        .references
        .iter()
        .filter(|reference| {
            matches!(&reference.kind, ReferenceKind::ClassMember { class, member }
                if is_listening(class, member))
        })
        .count();

    !code.syntax_errors.is_empty() || calls != listened(code).count()
}

fn listened(code: &PhpCode) -> impl Iterator<Item = &str> {
    code.references
        .iter()
        .filter_map(|reference| match &reference.kind {
            ReferenceKind::ListenedEvent(event) => Some(event.as_str()),
            _ => None,
        })
}

fn nobody_listens(class: &Class) -> Violation {
    let event = short_name(&class.name);

    Violation::new(
        "V10",
        format!("nobody listens to {event}"),
        format!(
            "Write Listen::to('{event}', <Action>::class); in \
             src/<Domain>/EntryPoints/<Name>Listeners.php, or delete the event"
        ),
    )
}
