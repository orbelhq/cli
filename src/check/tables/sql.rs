mod named_tables;

use std::ops::ControlFlow;

use sqlparser::ast::{
    FromTable, ObjectName, ObjectNamePart, Statement, TableFactor, TableObject, TableWithJoins,
    Visit,
};
use sqlparser::dialect::{Dialect, GenericDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

use crate::check::literals;
use named_tables::NamedTables;

/// A statement that nobody can read, like the setting of one database, does not hide the others.
pub(crate) fn parse(dialect: &dyn Dialect, sql: &str) -> Vec<Statement> {
    let tokens = Tokenizer::new(dialect, sql)
        .tokenize_with_location()
        .unwrap_or_default();

    tokens
        .split(|token| token.token == Token::SemiColon)
        .filter_map(|statement| {
            Parser::new(dialect)
                .with_tokens_with_locations(statement.to_vec())
                .parse_statement()
                .ok()
        })
        .collect()
}

/// The tables that the texts of a PHP file read.
pub(crate) fn tables_read_by(text: &str) -> Vec<String> {
    tables_of(&parse_text(text)).named
}

pub(crate) fn tables_changed_by(text: &str) -> Vec<String> {
    tables_of(&parse_text(text)).changed
}

pub(crate) fn named_tables(sql: &impl Visit) -> Vec<String> {
    tables_of(sql).named
}

/// Without the schema before it: the core gives the same tables to the whole project.
pub(crate) fn name_of(table: &ObjectName) -> Option<String> {
    table
        .0
        .last()
        .and_then(ObjectNamePart::as_ident)
        .map(|name| name.value.to_lowercase())
}

/// The core names the columns of a text that starts with `FROM`, and removes the brackets of an
/// optional part.
fn parse_text(text: &str) -> Vec<Statement> {
    if !literals::is_sql(text) {
        return Vec::new();
    }

    let text = text.replace(['[', ']'], " ");
    let columns = if text.trim_start().starts_with("FROM") {
        "SELECT * "
    } else {
        ""
    };

    parse(&GenericDialect {}, &format!("{columns}{text}"))
}

fn tables_of(sql: &impl Visit) -> NamedTables {
    let mut tables = NamedTables::default();
    let ControlFlow::Continue(()) = sql.visit(&mut tables);

    tables
}

fn changed_tables(statement: &Statement) -> Vec<String> {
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

fn table_of(table: &TableWithJoins) -> Option<&ObjectName> {
    match &table.relation {
        TableFactor::Table { name, .. } => Some(name),
        _ => None,
    }
}
