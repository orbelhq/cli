use sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer, TokenizerError};

/// Words can stand between them, such as `GLOBAL TEMPORARY`.
const LONGEST_DISTANCE_TO_TABLE: usize = 3;
/// Some editors write it at the start of a file.
const BYTE_ORDER_MARK: char = '\u{feff}';

/// Each database has its own quotes and comments, and the file does not say which one it is for.
/// So a table that one of them reads is enough, and a file is wrong when none can read it.
pub(super) fn created_tables(sql: &str) -> Result<Vec<String>, TokenizerError> {
    let readings = [
        read(sql, &MySqlDialect {}),
        read(sql, &PostgreSqlDialect {}),
        read(sql, &SQLiteDialect {}),
    ];

    if readings.iter().all(Result::is_err) {
        return readings
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map(|tables| tables.concat());
    }

    Ok(readings.into_iter().flatten().flatten().collect())
}

fn read(sql: &str, dialect: &dyn Dialect) -> Result<Vec<String>, TokenizerError> {
    let tokens: Vec<_> = Tokenizer::new(dialect, sql.trim_start_matches(BYTE_ORDER_MARK))
        .tokenize()?
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();

    Ok(tokens
        .split(|token| *token == Token::SemiColon)
        .filter_map(created_table)
        .map(str::to_owned)
        .collect())
}

fn created_table(statement: &[Token]) -> Option<&str> {
    let (_, words) = statement
        .split_first()
        .filter(|(first, _)| is_keyword(first, Keyword::CREATE))?;
    let position = words
        .iter()
        .take(LONGEST_DISTANCE_TO_TABLE)
        .position(|word| is_keyword(word, Keyword::TABLE))?;

    match words.get(position + 1..)? {
        [condition, _, _, name @ ..] if is_keyword(condition, Keyword::IF) => last_part(name),
        name => last_part(name),
    }
}

/// The name can start with the one of its schema.
fn last_part(name: &[Token]) -> Option<&str> {
    match name {
        [_, Token::Period, rest @ ..] => last_part(rest),
        [Token::Word(word), ..] => Some(&word.value),
        [Token::SingleQuotedString(name), ..] => Some(name),
        _ => None,
    }
}

fn is_keyword(token: &Token, keyword: Keyword) -> bool {
    matches!(token, Token::Word(word) if word.keyword == keyword)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creates_jobs(sql: &str) -> bool {
        created_tables(sql).unwrap().contains(&"jobs".to_owned())
    }

    #[test]
    fn finds_each_way_to_create_a_table() {
        for sql in [
            "CREATE TABLE jobs (id INT);",
            "create table if not exists jobs(id INT)",
            "-- Mine.\nCREATE GLOBAL TEMPORARY TABLE \"jobs\" AS SELECT 1",
            "CREATE TABLE `shop`.`jobs` (id INT) ENGINE=InnoDB",
        ] {
            assert!(creates_jobs(sql), "{sql}");
        }
    }

    #[test]
    fn reads_what_is_proper_to_each_database() {
        for sql in [
            "# Don't stop.\nCREATE TABLE jobs (id INT)",
            "INSERT INTO notes VALUES ('it\\'s'); CREATE TABLE jobs (id INT)",
            "SELECT $$ it's $$; CREATE TABLE jobs (id INT)",
            "INSERT INTO notes VALUES ('C:\\'); CREATE TABLE jobs (id INT)",
            "/* a /* b */ CREATE TABLE jobs (id INT)",
            "CREATE TABLE [jobs] (id INT)",
            "CREATE TABLE 'jobs' (id INT)",
            "\u{feff}CREATE TABLE jobs (id INT)",
        ] {
            assert!(creates_jobs(sql), "{sql}");
        }
    }

    #[test]
    fn a_name_in_a_text_or_in_another_statement_creates_nothing() {
        for sql in [
            "-- CREATE TABLE jobs (id INT);",
            "INSERT INTO notes VALUES ('; CREATE TABLE jobs (id INT);')",
            "CREATE INDEX jobs_by_date ON jobs (date)",
            "DROP TABLE jobs",
        ] {
            assert!(!creates_jobs(sql), "{sql}");
        }
    }

    #[test]
    fn refuses_a_file_that_no_database_can_read() {
        assert!(created_tables("INSERT INTO notes VALUES ('it").is_err());
    }
}
