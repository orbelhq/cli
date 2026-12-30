use php_ast::owned::{Arg, Expr, ExprKind, MethodCallExpr, Name};

use crate::check::php_code::{FieldCall, ReferenceKind};
use crate::check::{clock, input_output, literals};

/// Without arguments, the code only names the function, like `time(...)`.
pub(crate) fn function_reference(
    function: String,
    arguments: Option<&[Arg]>,
) -> Option<ReferenceKind> {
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

/// Without a method, the code creates the date with `new`.
pub(crate) fn date_reference(
    class: &str,
    method: Option<&Expr>,
    arguments: &[Arg],
) -> Option<ReferenceKind> {
    if !clock::is_date(class) {
        return None;
    }

    let (reads_the_clock, name) = match method.map(|method| &method.kind) {
        None => (clock::is_relative_date(arguments), format!("new {class}")),
        Some(ExprKind::Identifier(method)) if method.eq_ignore_ascii_case("createFromFormat") => (
            clock::leaves_the_time_to_the_clock(arguments),
            format!("{class}::createFromFormat()"),
        ),
        _ => return None,
    };

    reads_the_clock.then_some(ReferenceKind::CurrentTime(name))
}

/// PHP runs them like a function, without the form of a call.
pub(crate) fn language_construct(expression: &ExprKind) -> Option<&'static str> {
    match expression {
        ExprKind::ShellExec(_) => Some("shell_exec"),
        ExprKind::Include(..) => Some("include"),
        _ => None,
    }
}

pub(crate) fn field_call(call: &MethodCallExpr) -> Option<ReferenceKind> {
    let ExprKind::PropertyAccess(access) = &call.object.kind else {
        return None;
    };

    match (
        &access.object.kind,
        &access.property.kind,
        &call.method.kind,
    ) {
        (ExprKind::Variable(object), ExprKind::Identifier(field), ExprKind::Identifier(method))
            if &**object == "this" =>
        {
            Some(ReferenceKind::FieldCall(FieldCall {
                field: field.to_string(),
                method: method.to_string(),
                first_text: call
                    .args
                    .first()
                    .and_then(Arg::value)
                    .and_then(|value| literals::text_of(&value.kind)),
            }))
        }
        _ => None,
    }
}

pub(crate) fn adds_a_guard(method: &Expr) -> bool {
    matches!(&method.kind, ExprKind::Identifier(name) if name.eq_ignore_ascii_case("guard"))
}

/// The class of `TeamOnly::class`.
pub(crate) fn named_class(expression: &Expr) -> Option<&Name> {
    let ExprKind::ClassConstAccess(access) = &expression.kind else {
        return None;
    };

    match (&access.class.kind, &access.member.kind) {
        (ExprKind::Name(name), ExprKind::Identifier(member))
            if member.eq_ignore_ascii_case("class") =>
        {
            Some(name)
        }
        _ => None,
    }
}
