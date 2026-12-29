use php_ast::owned::Arg;

use crate::check::php_code::ReferenceKind;
use crate::check::{clock, input_output, literals};

/// Without arguments, the code only names the function, like `time(...)`.
pub(crate) fn reference(function: String, arguments: Option<&[Arg]>) -> Option<ReferenceKind> {
    let reads_the_clock = arguments.map_or_else(
        || clock::always_reads_the_clock(&function),
        |arguments| clock::reads_the_clock(&function, arguments),
    );

    if reads_the_clock {
        return Some(ReferenceKind::CurrentTime(format!("{function}()")));
    }

    let opens_memory = function.eq_ignore_ascii_case("fopen")
        && arguments
            .and_then(|arguments| arguments.first()?.value())
            .and_then(|address| literals::text_of(&address.kind))
            .is_some_and(|address| input_output::is_memory_stream(&address));

    (!opens_memory).then_some(ReferenceKind::Function(function))
}
