mod named_columns;
mod named_tables;
mod reads;
mod sources;

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use sqlparser::ast::{
    FromTable, ObjectName, ObjectNamePart, Statement, TableFactor, TableObject, TableWithJoins,
    Visit,
};
use sqlparser::dialect::{Dialect, GenericDialect};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer, Whitespace};

use crate::check::literals;
use named_tables::NamedTables;
use reads::Reads;
pub(crate) use sources::RequiredTables;

/// A statement that nobody can read, like the setting of one database, does not hide the others.
pub(crate) fn parse(dialect: &dyn Dialect, sql: &str) -> Vec<Statement> {
    read_statements(dialect, sql)
        .into_iter()
        .flatten()
        .map(|read| read.statement)
        .collect()
}

/// A statement as somebody wrote it, even when nobody can read it to its end.
pub(crate) struct WrittenStatement {
    pub(crate) whole: Option<Statement>,
    /// Each word, also those of the SQL that a text holds.
    pub(crate) names: BTreeSet<String>,
}

/// Nobody knows what a file does after a character that the tokenizer refuses.
pub(crate) fn written_statements(dialect: &dyn Dialect, sql: &str) -> Vec<WrittenStatement> {
    let (tokens, is_known_to_the_end) = tokens_of(dialect, sql);

    if !is_known_to_the_end {
        return vec![WrittenStatement {
            whole: None,
            names: words_of(sql).collect(),
        }];
    }

    tokens
        .split(|token| token.token == Token::SemiColon)
        .map(|statement| WrittenStatement {
            whole: read_statement(dialect, statement)
                .filter(|read| read.is_whole)
                .map(|read| read.statement),
            names: statement
                .iter()
                .filter(|token| !is_a_comment(&token.token))
                .flat_map(|token| words_of(&token.token.to_string()).collect::<Vec<_>>())
                .collect(),
        })
        .collect()
}

/// MySQL runs what `/*! … */` holds.
fn is_a_comment(token: &Token) -> bool {
    match token {
        Token::Whitespace(Whitespace::MultiLineComment(text)) => !text.starts_with('!'),
        Token::Whitespace(_) => true,
        _ => false,
    }
}

pub(crate) fn words_of(sql: &str) -> impl Iterator<Item = String> {
    sql.split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .map(str::to_lowercase)
}

fn tokens_of(dialect: &dyn Dialect, sql: &str) -> (Vec<TokenWithSpan>, bool) {
    let mut tokens = Vec::new();
    let is_known_to_the_end = Tokenizer::new(dialect, sql)
        .tokenize_with_location_into_buf(&mut tokens)
        .is_ok();

    (tokens, is_known_to_the_end)
}

struct ReadStatement {
    statement: Statement,
    /// The parser stops at the first word that it does not know.
    is_whole: bool,
}

fn read_statements(dialect: &dyn Dialect, sql: &str) -> Vec<Option<ReadStatement>> {
    let (tokens, is_known_to_the_end) = tokens_of(dialect, sql);

    tokens
        .split(|token| token.token == Token::SemiColon)
        .map(|statement| {
            let read = read_statement(dialect, statement).or_else(|| {
                let start = before_the_condition(statement)?;
                read_statement(dialect, start).map(|read| ReadStatement {
                    is_whole: false,
                    ..read
                })
            })?;

            Some(ReadStatement {
                is_whole: read.is_whole && is_known_to_the_end,
                ..read
            })
        })
        .collect()
}

fn read_statement(dialect: &dyn Dialect, tokens: &[TokenWithSpan]) -> Option<ReadStatement> {
    let mut parser = Parser::new(dialect).with_tokens_with_locations(tokens.to_vec());

    Some(ReadStatement {
        statement: parser.parse_statement().ok()?,
        is_whole: parser.peek_token().token == Token::EOF,
    })
}

/// The tables come first, and the code often completes the rest.
fn before_the_condition(statement: &[TokenWithSpan]) -> Option<&[TokenWithSpan]> {
    let first = |keyword| {
        statement
            .iter()
            .position(|token| matches!(&token.token, Token::Word(word) if word.keyword == keyword))
    };
    let end = first(Keyword::WHERE).or_else(|| first(Keyword::ON))?;

    statement.get(..end)
}

/// What a text of PHP does with the tables.
pub(crate) struct SqlText {
    pub(crate) named: BTreeSet<String>,
    pub(crate) changed: BTreeSet<String>,
    /// Otherwise, nobody can say what is missing in it.
    pub(crate) is_whole: bool,
    pub(crate) reads: Reads,
}

impl SqlText {
    pub(crate) fn read(text: &str) -> Option<Self> {
        if !literals::is_sql(text) {
            return None;
        }

        let read = parse_text(text);
        let is_whole = read
            .iter()
            .all(|read| read.as_ref().is_some_and(|read| read.is_whole));
        let statements: Vec<Statement> = read
            .into_iter()
            .flatten()
            .map(|read| read.statement)
            .collect();
        let NamedTables { named, changed, .. } = tables_of(&statements);
        let mut reads = Reads::default();
        let ControlFlow::Continue(()) = statements.visit(&mut reads);

        Some(Self {
            named: named.into_iter().collect(),
            changed: changed.into_iter().collect(),
            is_whole,
            reads,
        })
    }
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
fn parse_text(text: &str) -> Vec<Option<ReadStatement>> {
    let text = text
        .replace(['[', ']'], " ")
        .replace(literals::UNKNOWN, "?");
    let columns = if text.trim_start().starts_with("FROM") {
        "SELECT * "
    } else {
        ""
    };

    read_statements(&GenericDialect {}, &format!("{columns}{text}"))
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
