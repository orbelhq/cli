use sqlparser::ast::{
    ColumnDef, ColumnOption, ForeignKeyConstraint, Ident, ObjectName, TableConstraint,
};

use crate::check::tables::sql;

#[derive(Debug, Clone)]
pub(crate) struct ForeignKey {
    pub(crate) path: String,
    pub(crate) line: Option<u32>,
    pub(crate) referenced_table: String,
    pub(super) name: Option<String>,
    pub(super) columns: Vec<String>,
}

impl ForeignKey {
    pub(super) fn of_constraint(path: &str, constraint: &TableConstraint) -> Option<Self> {
        match constraint {
            TableConstraint::ForeignKey(key) => {
                Self::new(path, key, key.columns.iter().map(name_of).collect())
            }
            _ => None,
        }
    }

    pub(super) fn of_column(path: &str, column: &ColumnDef) -> Option<Self> {
        column.options.iter().find_map(|option| {
            let ColumnOption::ForeignKey(key) = &option.option else {
                return None;
            };
            let key = Self::new(path, key, vec![name_of(&column.name)])?;

            Some(Self {
                name: option.name.as_ref().map(name_of).or(key.name),
                ..key
            })
        })
    }

    /// PostgreSQL gives a name to a constraint that has none.
    pub(super) fn is_named(&self, name: &Ident, table: &str) -> bool {
        let given = format!("{table}_{}_fkey", self.columns.join("_"));

        self.name.as_ref().unwrap_or(&given) == &name_of(name)
    }

    fn new(path: &str, key: &ForeignKeyConstraint, columns: Vec<String>) -> Option<Self> {
        Some(Self {
            path: path.to_owned(),
            line: line_of(&key.foreign_table),
            referenced_table: sql::name_of(&key.foreign_table)?,
            name: key.name.as_ref().map(name_of),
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
