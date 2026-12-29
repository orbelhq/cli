use sqlparser::ast::{
    AlterTable, AlterTableOperation, CreateTable, Ident, ObjectName, ObjectType, Query,
    RenameTable, RenameTableNameKind, Statement,
};

use crate::check::tables::schema::Schema;
use crate::check::tables::schema::foreign_key::{ForeignKey, Place, name_of};
use crate::check::tables::sql;

impl Schema {
    pub(super) fn apply(&mut self, path: &str, statement: &Statement) {
        match statement {
            Statement::CreateTable(created) => self.create_table(path, created),
            Statement::AlterTable(altered) => self.alter_table(path, altered),
            Statement::RenameTable(renamed) => self.rename_tables(renamed),
            Statement::CreateView(view) => self.create_view(&view.name, &view.query),
            Statement::Drop {
                object_type: ObjectType::Table | ObjectType::View,
                names,
                ..
            } => self.remove(names),
            _ => {}
        }
    }

    fn create_table(&mut self, path: &str, created: &CreateTable) {
        let Some(table) = &sql::name_of(&created.name) else {
            return;
        };
        let place = Place { path, table };
        let of_columns = created
            .columns
            .iter()
            .filter_map(|column| ForeignKey::of_column(&place, column));
        let of_table = created
            .constraints
            .iter()
            .filter_map(|constraint| ForeignKey::of_constraint(&place, constraint));

        self.keys_of(table).extend(of_columns.chain(of_table));
    }

    fn alter_table(&mut self, path: &str, altered: &AlterTable) {
        let Some(table) = &sql::name_of(&altered.name) else {
            return;
        };

        for operation in &altered.operations {
            change_keys(self.keys_of(table), &Place { path, table }, operation);

            if let AlterTableOperation::RenameTable {
                table_name: RenameTableNameKind::As(name) | RenameTableNameKind::To(name),
            } = operation
            {
                self.rename(Some(table.clone()), sql::name_of(name));
            }
        }
    }

    fn rename_tables(&mut self, renamed: &[RenameTable]) {
        for table in renamed {
            self.rename(sql::name_of(&table.old_name), sql::name_of(&table.new_name));
        }
    }

    fn create_view(&mut self, name: &ObjectName, query: &Query) {
        if let Some(name) = sql::name_of(name) {
            self.views.insert(name, sql::named_tables(query));
        }
    }

    fn remove(&mut self, names: &[ObjectName]) {
        for name in names.iter().filter_map(sql::name_of) {
            self.foreign_keys.remove(&name);
            self.views.remove(&name);
        }
    }

    fn keys_of(&mut self, table: &str) -> &mut Vec<ForeignKey> {
        self.foreign_keys.entry(table.to_owned()).or_default()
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

fn change_keys(keys: &mut Vec<ForeignKey>, place: &Place<'_>, operation: &AlterTableOperation) {
    match operation {
        AlterTableOperation::AddConstraint { constraint, .. } => {
            keys.extend(ForeignKey::of_constraint(place, constraint));
        }
        AlterTableOperation::AddColumn { column_def, .. } => {
            keys.extend(ForeignKey::of_column(place, column_def));
        }
        AlterTableOperation::DropConstraint { name, .. }
        | AlterTableOperation::DropForeignKey { name, .. } => {
            keys.retain(|key| key.name != name_of(name));
        }
        AlterTableOperation::DropColumn { column_names, .. } => {
            let dropped: Vec<String> = column_names.iter().map(name_of).collect();
            keys.retain(|key| !key.columns.iter().any(|column| dropped.contains(column)));
        }
        AlterTableOperation::RenameConstraint { old_name, new_name } => {
            replace(keys.iter_mut().map(|key| &mut key.name), old_name, new_name);
        }
        AlterTableOperation::RenameColumn {
            old_column_name: old_name,
            new_column_name: new_name,
        }
        | AlterTableOperation::ChangeColumn {
            old_name, new_name, ..
        } => {
            let columns = keys.iter_mut().flat_map(|key| &mut key.columns);
            replace(columns, old_name, new_name);
        }
        _ => {}
    }
}

fn replace<'key>(names: impl Iterator<Item = &'key mut String>, old: &Ident, new: &Ident) {
    let old = name_of(old);

    for name in names.filter(|name| **name == old) {
        *name = name_of(new);
    }
}
