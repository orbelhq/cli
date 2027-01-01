use std::collections::HashSet;
use std::iter;

use php_ast::Span;
use php_lexer::{Lexer, Token, TokenKind};
use php_rs_parser::source_map::SourceMap;

use crate::check::php_code::{Comment, PhpCode, SyntaxError};
use crate::check::{functions, reference_collector};

pub(crate) fn parse(source: &str) -> PhpCode {
    let file = php_rs_parser::parse(source);
    let mut code = reference_collector::collect(&file.program, &file.source_map);

    for error in &file.errors {
        code.syntax_errors.push(SyntaxError {
            line: line_of(error.span(), &file.source_map),
            message: error.to_string(),
        });
    }

    let tokens = tokens_of(source);
    let lines = lines_of_code(source, &tokens, &file.source_map);
    code.functions = functions::collect(&file.program, &file.source_map, &lines);
    code.lines = lines.len();
    code.comments = tokens
        .iter()
        .filter(|token| token.kind.is_comment())
        .map(|token| Comment {
            line: line_of(token.span, &file.source_map),
            text: text_of(token.span, source).to_owned(),
        })
        .collect();

    code
}

/// The parser only gives the comments that it did not attach to a class or to a method.
fn tokens_of(source: &str) -> Vec<Token> {
    let mut lexer = Lexer::new(source);

    iter::from_fn(|| Some(lexer.next_token()))
        .take_while(|token| token.kind != TokenKind::Eof)
        .collect()
}

fn lines_of_code(source: &str, tokens: &[Token], source_map: &SourceMap) -> Vec<u32> {
    let mut lines: Vec<u32> = tokens
        .iter()
        .filter(|token| !token.kind.is_comment() && token.kind != TokenKind::OpenTag)
        .flat_map(|token| line_of(token.span, source_map)..=last_line_of(token.span, source_map))
        .collect();
    lines.dedup();
    let blank_lines: HashSet<u32> = (1..)
        .zip(source.lines())
        .filter(|(_, line)| line.trim().is_empty())
        .map(|(number, _)| number)
        .collect();
    lines.retain(|line| !blank_lines.contains(line));

    lines
}

fn text_of(span: Span, source: &str) -> &str {
    let range = usize::try_from(span.start)
        .ok()
        .zip(usize::try_from(span.end).ok());

    range
        .and_then(|(start, end)| source.get(start..end))
        .unwrap_or_default()
}

pub(crate) fn line_of(span: Span, source_map: &SourceMap) -> u32 {
    source_map.offset_to_line_col(span.start).to_one_based().0
}

pub(crate) fn last_line_of(span: Span, source_map: &SourceMap) -> u32 {
    source_map.offset_to_line_col(span.end).to_one_based().0
}
