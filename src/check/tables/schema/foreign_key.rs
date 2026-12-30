use sqlparser::ast::{
    ColumnDef, ColumnOption, ForeignKeyConstraint, Ident, ObjectName, TableConstraint,
};

use crate::check::tables::sql;

/// Where a migration writes a foreign key.
pub(super) struct Place<'migration> {
    pub(super) path: &'migration str,
    pub(super) table: &'migration str,
}

#[derive(Debug, Clone)]
pub(crate) struct ForeignKey {
    pub(crate) path: String,
    pub(crate) line: Option<u32>,
    pub(crate) referenced_table: String,
    pub(super) name: String,
    pub(super) columns: Vec<String>,
}

impl ForeignKey {
    pub(super) fn of_constraint(place: &Place<'_>, constraint: &TableConstraint) -> Option<Self> {
        match constraint {
            TableConstraint::ForeignKey(key) => {
                Self::new(place, key, key.columns.iter().map(name_of).collect())
            }
            _ => None,
        }
    }

    pub(super) fn of_column(place: &Place<'_>, column: &ColumnDef) -> Option<Self> {
        column.options.iter().find_map(|option| {
            let ColumnOption::ForeignKey(key) = &option.option else {
                return None;
            };
            let key = Self::new(place, key, vec![name_of(&column.name)])?;

            Some(Self {
                name: option.name.as_ref().map_or(key.name, name_of),
                ..key
            })
        })
    }

    fn new(place: &Place<'_>, key: &ForeignKeyConstraint, columns: Vec<String>) -> Option<Self> {
        // PostgreSQL gives a name to a constraint that has none, and never changes it.
        let given = || format!("{}_{}_fkey", place.table, columns.join("_"));

        Some(Self {
            path: place.path.to_owned(),
            line: line_of(&key.foreign_table),
            referenced_table: sql::name_of(&key.foreign_table)?,
            name: key.name.as_ref().map_or_else(given, name_of),
            columns,
        })
    }
}

pub(super) fn name_of(identifier: &Ident) -> String {
    identifier.value.to_lowercase()
}

fn line_of(table: &ObjectName) -> Option<u32> {
    let line = table.0.first()?.as_ident()?.span.start.line;

    u32::try_from(line).ok()
}
