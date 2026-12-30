use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use sqlparser::dialect::{Dialect, GenericDialect, MySqlDialect, PostgreSqlDialect};

pub(crate) use crate::check::tables::schema::foreign_key::ForeignKey;
use crate::check::tables::sql;
use crate::failure::Failure;

mod foreign_key;
mod migration;

/// The tables and the views that the migrations leave, one after the other.
#[derive(Debug, Default)]
pub(crate) struct Schema {
    foreign_keys: BTreeMap<String, Vec<ForeignKey>>,
    /// What each view reads.
    views: HashMap<String, Vec<String>>,
}

impl Schema {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        let mut schema = Self::default();

        for file in migrations(&root.join("migrations"))? {
            let path = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();
            let source = fs::read(&file).map_err(Failure::during(format!("Cannot read {path}")))?;
            let statements = sql::parse(dialect_of(&path), &String::from_utf8_lossy(&source));

            for statement in &statements {
                schema.apply(&path, statement);
            }
        }

        Ok(schema)
    }

    /// Each foreign key, with the table that holds it.
    pub(crate) fn foreign_keys(&self) -> impl Iterator<Item = (&str, &ForeignKey)> {
        self.foreign_keys
            .iter()
            .flat_map(|(table, keys)| keys.iter().map(move |key| (table.as_str(), key)))
    }

    pub(crate) fn is_view(&self, name: &str) -> bool {
        self.views.contains_key(name)
    }

    /// The table itself, or those that a view reads.
    pub(crate) fn tables_behind<'name>(&'name self, name: &'name str) -> Vec<&'name str> {
        let mut tables = Vec::new();
        let mut pending = vec![name];
        // Two views can name each other in the files of two databases.
        let mut visited = HashSet::new();

        while let Some(name) = pending.pop() {
            match self.views.get(name) {
                Some(read) if visited.insert(name) => {
                    pending.extend(read.iter().map(String::as_str));
                }
                None if visited.insert(name) => tables.push(name),
                _ => {}
            }
        }

        tables
    }
}

/// A project for one database keeps them in a folder with its name.
fn migrations(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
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
