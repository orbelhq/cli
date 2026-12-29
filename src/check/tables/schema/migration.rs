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
                object_type: ObjectType::Table | ObjectType::View | ObjectType::MaterializedView,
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
        let Some(mut table) = sql::name_of(&altered.name) else {
            return;
        };

        for operation in &altered.operations {
            let place = Place {
                path,
                table: &table,
            };
            change_keys(self.keys_of(&table), &place, operation);

            if let Some(name) = new_name(operation) {
                self.rename(&table, &name);
                table = name;
            }
        }
    }

    fn rename_tables(&mut self, renamed: &[RenameTable]) {
        for table in renamed {
            if let (Some(from), Some(to)) =
                (sql::name_of(&table.old_name), sql::name_of(&table.new_name))
            {
                self.rename(&from, &to);
            }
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

    fn rename(&mut self, from: &str, to: &str) {
        let is_done = self
            .views
            .get(from)
            .is_some_and(|tables| tables.iter().any(|table| table == to));

        // A view keeps the old name for the readers, and another database renames the table too.
        if is_done {
            return;
        }

        // The files of two databases can say it twice: the second time, nothing is left to move.
        if let Some(keys) = self
            .foreign_keys
            .remove(from)
            .filter(|keys| !keys.is_empty())
        {
            self.foreign_keys.insert(to.to_owned(), keys);
        }

        if let Some(tables) = self.views.remove(from) {
            self.views.insert(to.to_owned(), tables);
        }

        let referenced = self
            .foreign_keys
            .values_mut()
            .flatten()
            .map(|key| &mut key.referenced_table);
        replace(
            referenced.chain(self.views.values_mut().flatten()),
            from,
            to,
        );
    }
}

fn new_name(operation: &AlterTableOperation) -> Option<String> {
    match operation {
        AlterTableOperation::RenameTable {
            table_name: RenameTableNameKind::As(name) | RenameTableNameKind::To(name),
        } => sql::name_of(name),
        _ => None,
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
            let names = keys.iter_mut().map(|key| &mut key.name);
            replace(names, &name_of(old_name), &name_of(new_name));
        }
        AlterTableOperation::RenameColumn {
            old_column_name: old_name,
            new_column_name: new_name,
        }
        | AlterTableOperation::ChangeColumn {
            old_name, new_name, ..
        } => rename_column(keys, old_name, new_name),
        _ => {}
    }
}

fn rename_column(keys: &mut [ForeignKey], from: &Ident, to: &Ident) {
    let columns = keys.iter_mut().flat_map(|key| &mut key.columns);
    replace(columns, &name_of(from), &name_of(to));
}

fn replace<'schema>(names: impl Iterator<Item = &'schema mut String>, from: &str, to: &str) {
    for name in names.filter(|name| *name == from) {
        to.clone_into(name);
    }
}
