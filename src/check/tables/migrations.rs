use std::fs;
use std::path::{Path, PathBuf};

use sqlparser::ast::Statement;
use sqlparser::dialect::{Dialect, GenericDialect, MySqlDialect, PostgreSqlDialect};

use crate::check::tables::sql::{self, WrittenStatement};
use crate::failure::Failure;

pub(super) struct Migration {
    pub(super) path: String,
    sql: String,
}

impl Migration {
    pub(super) fn statements(&self) -> Vec<Statement> {
        sql::parse(dialect_of(&self.path), &self.sql)
    }

    pub(super) fn written_statements(&self) -> Vec<WrittenStatement> {
        sql::written_statements(dialect_of(&self.path), &self.sql)
    }
}

/// In the order that a database receives them.
pub(super) fn read(root: &Path) -> Result<Vec<Migration>, Failure> {
    files(&root.join("migrations"))?
        .iter()
        .map(|file| read_file(root, file))
        .collect()
}

fn read_file(root: &Path, file: &Path) -> Result<Migration, Failure> {
    let path = file.strip_prefix(root).unwrap_or(file).to_string_lossy();
    let source = fs::read(file).map_err(Failure::during(format!("Cannot read {path}")))?;

    Ok(Migration {
        path: path.into_owned(),
        sql: String::from_utf8_lossy(&source).into_owned(),
    })
}

/// A project for one database keeps them in a folder with its name.
fn files(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();

    for path in entries(folder)? {
        if path.is_dir() {
            files.extend(entries(&path)?);
        } else {
            files.push(path);
        }
    }

    files.retain(|path| path.extension().is_some_and(|extension| extension == "sql"));
    files.sort_by(|one, other| one.file_name().cmp(&other.file_name()));

    Ok(files)
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }

    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(Failure::during(format!("Cannot read {}", folder.display())))
}

/// The others write the SQL that the three databases share.
fn dialect_of(path: &str) -> &'static dyn Dialect {
    let is_for = |database: &str| {
        path.ends_with(&format!(".{database}.sql"))
            || path.starts_with(&format!("migrations/{database}/"))
    };

    if is_for("mysql") {
        return &MySqlDialect {};
    }

    if is_for("postgresql") {
        return &PostgreSqlDialect {};
    }

    &GenericDialect {}
}
