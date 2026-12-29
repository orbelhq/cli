use std::convert::Infallible;
use std::ops::ControlFlow;

use sqlparser::ast::{
    FromTable, ObjectName, ObjectNamePart, Statement, TableFactor, TableObject, TableWithJoins,
    Visit, visit_relations,
};
use sqlparser::dialect::GenericDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

/// A statement that nobody can read, like the setting of one database, does not hide the next ones.
pub(crate) fn parse(sql: &str) -> Vec<Statement> {
    let Ok(mut parser) = Parser::new(&GenericDialect {}).try_with_sql(sql) else {
        return Vec::new();
    };
    let mut statements = Vec::new();

    while parser.peek_token_ref().token != Token::EOF {
        statements.extend(parser.parse_statement());
        skip_to_the_next_statement(&mut parser);
    }

    statements
}

fn skip_to_the_next_statement(parser: &mut Parser<'_>) {
    while !matches!(parser.next_token().token, Token::SemiColon | Token::EOF) {}
}

/// The core names the columns of a text that starts with `FROM`, and removes the brackets of an
/// optional part.
pub(crate) fn parse_text(text: &str) -> Vec<Statement> {
    let text = text.replace(['[', ']'], " ");
    let has_no_columns = text
        .split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("FROM"));
    let columns = if has_no_columns { "SELECT * " } else { "" };

    parse(&format!("{columns}{text}"))
}

pub(crate) fn named_tables(sql: &impl Visit) -> Vec<String> {
    let mut tables = Vec::new();
    let ControlFlow::Continue(()) = visit_relations(sql, |table| {
        tables.extend(name_of(table));
        ControlFlow::<Infallible>::Continue(())
    });

    tables
}

pub(crate) fn changed_tables(statement: &Statement) -> Vec<String> {
    let tables = match statement {
        Statement::Insert(insert) => match &insert.table {
            TableObject::TableName(table) => vec![table],
            _ => Vec::new(),
        },
        Statement::Update(update) => table_of(&update.table).into_iter().collect(),
        Statement::Delete(delete) => match &delete.from {
            FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => {
                tables.iter().filter_map(table_of).collect()
            }
        },
        Statement::Truncate(truncate) => truncate
            .table_names
            .iter()
            .map(|target| &target.name)
            .collect(),
        _ => Vec::new(),
    };

    tables.into_iter().filter_map(name_of).collect()
}

/// Without the schema before it: the core gives the same tables to the whole project.
pub(crate) fn name_of(table: &ObjectName) -> Option<String> {
    table
        .0
        .last()
        .and_then(ObjectNamePart::as_ident)
        .map(|name| name.value.to_lowercase())
}

fn table_of(table: &TableWithJoins) -> Option<&ObjectName> {
    match &table.relation {
        TableFactor::Table { name, .. } => Some(name),
        _ => None,
    }
}
