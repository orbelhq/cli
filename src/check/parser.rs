use php_ast::Span;
use php_rs_parser::source_map::SourceMap;

use crate::check::php_code::{PhpCode, SyntaxError};
use crate::check::reference_collector;

pub(crate) fn parse(source: &str) -> PhpCode {
    let file = php_rs_parser::parse(source);
    let mut code = reference_collector::collect(&file.program, &file.source_map);

    for error in &file.errors {
        code.syntax_errors.push(SyntaxError {
            line: line_of(error.span(), &file.source_map),
            message: error.to_string(),
        });
    }

    code
}

pub(crate) fn line_of(span: Span, source_map: &SourceMap) -> u32 {
    source_map.offset_to_line_col(span.start).to_one_based().0
}
