use php_ast::owned::{ExprKind, NamespaceBody, Stmt, StmtKind};

/// PHP never runs a line that comes after a `return`, and refuses one after `namespace App {…}`.
pub(crate) fn is_reached(text: &str) -> bool {
    let file = php_rs_parser::parse(text);

    file.errors.is_empty() && !file.program.stmts.iter().any(stops_php)
}

fn stops_php(statement: &Stmt) -> bool {
    match &statement.kind {
        StmtKind::Return(_)
        | StmtKind::Throw(_)
        | StmtKind::HaltCompiler(_)
        | StmtKind::InlineHtml(_) => true,
        StmtKind::Expression(expression) => {
            matches!(expression.kind, ExprKind::Exit(_) | ExprKind::Throw(_))
        }
        StmtKind::Namespace(namespace) => matches!(namespace.body, NamespaceBody::Braced(_)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_at_the_end_runs() {
        for text in [
            "<?php\n",
            "<?php\nnamespace App;\nuse Orbel\\SignIn\\SignInMethod;\n",
            "<?php\nif ($isLocal) {\n    return;\n}\nstart();\n",
        ] {
            assert!(is_reached(&format!("{text}last();\n")), "{text}");
        }
    }

    #[test]
    fn a_line_at_the_end_never_runs() {
        for text in [
            "",
            "<?php\n?>\n",
            "<?php\nreturn;\n",
            "<?php\nexit;\n",
            "<?php\nthrow new Exception();\n",
            "<?php\nnamespace App {\n}\n",
            "<?php\n__halt_compiler();\n",
        ] {
            assert!(!is_reached(&format!("{text}last();\n")), "{text}");
        }
    }
}
