use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::check::tables::migrations;
pub(crate) use crate::check::tables::schema::foreign_key::ForeignKey;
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

        for migration in migrations::read(root)? {
            for statement in &migration.statements() {
                schema.apply(&migration.path, statement);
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
