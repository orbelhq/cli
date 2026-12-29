use sqlparser::ast::{
    AlterTable, AlterTableOperation, CreateTable, CreateView, ObjectName, ObjectType, RenameTable,
    RenameTableNameKind, Statement,
};

use crate::check::tables::schema::Schema;
use crate::check::tables::schema::foreign_key::{ForeignKey, name_of};
use crate::check::tables::sql;

impl Schema {
    pub(super) fn apply(&mut self, path: &str, statement: &Statement) {
        match statement {
            Statement::CreateTable(created) => self.create_table(path, created),
            Statement::AlterTable(altered) => self.alter_table(path, altered),
            Statement::RenameTable(renamed) => self.rename_tables(renamed),
            Statement::CreateView(view) => self.create_view(view),
            Statement::Drop {
                object_type: ObjectType::Table | ObjectType::View,
                names,
                ..
            } => self.remove(names),
            _ => {}
        }
    }

    fn create_table(&mut self, path: &str, created: &CreateTable) {
        let of_columns = created
            .columns
            .iter()
            .filter_map(|column| ForeignKey::of_column(path, column));
        let of_table = created
            .constraints
            .iter()
            .filter_map(|constraint| ForeignKey::of_constraint(path, constraint));

        if let Some(table) = sql::name_of(&created.name) {
            self.add(&table, of_columns.chain(of_table));
        }
    }

    fn alter_table(&mut self, path: &str, altered: &AlterTable) {
        let Some(table) = sql::name_of(&altered.name) else {
            return;
        };

        for operation in &altered.operations {
            self.alter(path, &table, operation);
        }
    }

    fn rename_tables(&mut self, renamed: &[RenameTable]) {
        for table in renamed {
            self.rename(sql::name_of(&table.old_name), sql::name_of(&table.new_name));
        }
    }

    fn create_view(&mut self, view: &CreateView) {
        if let Some(name) = sql::name_of(&view.name) {
            self.views.insert(name, sql::named_tables(&*view.query));
        }
    }

    fn remove(&mut self, names: &[ObjectName]) {
        for name in names.iter().filter_map(sql::name_of) {
            self.foreign_keys.remove(&name);
            self.views.remove(&name);
        }
    }

    fn alter(&mut self, path: &str, table: &str, operation: &AlterTableOperation) {
        match operation {
            AlterTableOperation::AddConstraint { constraint, .. } => {
                self.add(table, ForeignKey::of_constraint(path, constraint));
            }
            AlterTableOperation::AddColumn { column_def, .. } => {
                self.add(table, ForeignKey::of_column(path, column_def));
            }
            AlterTableOperation::DropConstraint { name, .. }
            | AlterTableOperation::DropForeignKey { name, .. } => {
                self.keep(table, |key| !key.is_named(name, table));
            }
            AlterTableOperation::DropColumn { column_names, .. } => {
                let dropped: Vec<String> = column_names.iter().map(name_of).collect();
                self.keep(table, |key| {
                    !key.columns.iter().any(|column| dropped.contains(column))
                });
            }
            AlterTableOperation::RenameTable {
                table_name: RenameTableNameKind::As(name) | RenameTableNameKind::To(name),
            } => self.rename(Some(table.to_owned()), sql::name_of(name)),
            _ => {}
        }
    }

    fn add(&mut self, table: &str, keys: impl IntoIterator<Item = ForeignKey>) {
        self.foreign_keys
            .entry(table.to_owned())
            .or_default()
            .extend(keys);
    }

    fn keep(&mut self, table: &str, is_kept: impl Fn(&ForeignKey) -> bool) {
        if let Some(keys) = self.foreign_keys.get_mut(table) {
            keys.retain(is_kept);
        }
    }

    fn rename(&mut self, from: Option<String>, to: Option<String>) {
        let (Some(from), Some(to)) = (from, to) else {
            return;
        };

        if let Some(keys) = self.foreign_keys.remove(&from) {
            self.foreign_keys.insert(to.clone(), keys);
        }

        for key in self.foreign_keys.values_mut().flatten() {
            if key.referenced_table == from {
                key.referenced_table.clone_from(&to);
            }
        }
    }
}
