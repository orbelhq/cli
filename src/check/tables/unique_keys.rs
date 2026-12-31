use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::slice;

use sqlparser::ast::{
    AlterTable, AlterTableOperation, ColumnOption, CreateIndex, CreateTable, Expr, IndexColumn,
    Statement, TableConstraint,
};

use crate::check::tables::sql::WrittenStatement;
use crate::check::tables::{migrations, sql};
use crate::failure::Failure;

/// The unique keys of the migrations, by name.
#[derive(Default)]
pub(crate) struct UniqueKeys {
    keys: BTreeMap<String, UniqueKey>,
    /// The columns of each table that always have a value.
    required: HashMap<String, HashSet<String>>,
    /// What a statement names when it can change a key, or when nobody can read it.
    doubtful_names: HashSet<String>,
}

struct UniqueKey {
    table: String,
    /// Empty when two rows could still have the same values, or when nobody can tell.
    columns: Vec<String>,
}

impl UniqueKeys {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        Ok(migrations::read(root)?
            .iter()
            .flat_map(migrations::Migration::written_statements)
            .fold(Self::default(), Self::after))
    }

    /// The columns whose values are in one row only.
    pub(crate) fn columns_of(&self, name: &str) -> &[String] {
        let is_certain =
            |name: &str| !sql::words_of(name).all(|word| self.doubtful_names.contains(&word));

        self.keys
            .get(name)
            .filter(|key| is_certain(name) && is_certain(&key.table))
            .map_or(&[], |key| &key.columns)
    }

    fn after(mut self, written: WrittenStatement) -> Self {
        match &written.whole {
            Some(Statement::CreateTable(table)) => self.add_table(table),
            Some(Statement::CreateIndex(index)) if index.unique => self.add_index(index),
            Some(Statement::AlterTable(altered)) if only_adds(altered) => {
                self.add_new_constraints(altered);
            }
            Some(statement) if keeps_the_keys(statement) => {}
            _ => self.doubtful_names.extend(written.names),
        }

        self
    }

    fn add_table(&mut self, created: &CreateTable) {
        let Some(table) = sql::name_of(&created.name) else {
            return;
        };
        self.add_required_columns(&table, created);
        self.add_constraints(&table, &created.constraints);
    }

    fn add_new_constraints(&mut self, altered: &AlterTable) {
        let Some(table) = sql::name_of(&altered.name) else {
            return;
        };

        for operation in &altered.operations {
            if let AlterTableOperation::AddConstraint { constraint, .. } = operation {
                self.add_constraints(&table, slice::from_ref(constraint));
            }
        }
    }

    fn add_constraints(&mut self, table: &str, constraints: &[TableConstraint]) {
        for constraint in constraints {
            if let TableConstraint::Unique(key) = constraint
                && let Some(name) = key.name.as_ref().or(key.index_name.as_ref())
            {
                let columns = self.columns_in_one_row(table, &key.columns);
                let table = table.to_owned();
                self.add(name.value.to_lowercase(), UniqueKey { table, columns });
            }
        }
    }

    /// Two databases can create the same table in two files.
    fn add_required_columns(&mut self, table: &str, created: &CreateTable) {
        let required: HashSet<String> = created
            .columns
            .iter()
            .filter(|column| {
                let mut options = column.options.iter().map(|option| &option.option);
                options.any(|option| matches!(option, ColumnOption::NotNull))
            })
            .map(|column| column.name.value.to_lowercase())
            .collect();

        self.required
            .entry(table.to_owned())
            .and_modify(|known| known.retain(|column| required.contains(column)))
            .or_insert(required);
    }

    fn add_index(&mut self, index: &CreateIndex) {
        let (Some(name), Some(table)) = (
            index.name.as_ref().and_then(sql::name_of),
            sql::name_of(&index.table_name),
        ) else {
            return;
        };
        let columns = match index.predicate {
            Some(_) => Vec::new(),
            None => self.columns_in_one_row(&table, &index.columns),
        };

        self.add(name, UniqueKey { table, columns });
    }

    fn add(&mut self, name: String, key: UniqueKey) {
        self.keys
            .entry(name)
            .and_modify(|known| {
                if known.table != key.table || known.columns != key.columns {
                    known.columns.clear();
                }
            })
            .or_insert(key);
    }

    /// A database accepts the same empty value twice.
    fn columns_in_one_row(&self, table: &str, columns: &[IndexColumn]) -> Vec<String> {
        let required = self.required.get(table);

        columns
            .iter()
            .map(|column| match &column.column.expr {
                Expr::Identifier(name) => Some(name.value.to_lowercase()),
                _ => None,
            })
            .map(|name| name.filter(|name| required.is_some_and(|known| known.contains(name))))
            .collect::<Option<_>>()
            .unwrap_or_default()
    }
}

fn keeps_the_keys(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::CreateIndex(_)
            | Statement::CreateView(_)
            | Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
    )
}

fn only_adds(altered: &AlterTable) -> bool {
    altered.operations.iter().all(|operation| match operation {
        AlterTableOperation::AddColumn { .. } => true,
        AlterTableOperation::AddConstraint { constraint, .. } => matches!(
            constraint,
            TableConstraint::Unique(_)
                | TableConstraint::ForeignKey(_)
                | TableConstraint::PrimaryKey(_)
                | TableConstraint::Check(_)
                | TableConstraint::Index(_)
        ),
        _ => false,
    })
}
