use crate::check::tables::file_sql::FileSql;
use crate::check::tables::owners::{TableOwners, saved_tables};
use crate::check::tables::schema::Schema;
use crate::check::violation::{self, Diagnostic, Violation};

pub(crate) struct SavedViews<'check> {
    pub(crate) schema: &'check Schema,
    pub(crate) owners: &'check TableOwners<'check>,
}

impl SavedViews<'_> {
    /// A view only shows its table to the other domains.
    pub(crate) fn check(&self, sql: &FileSql<'_>) -> Vec<Diagnostic> {
        if !sql.file.is_repository() {
            return Vec::new();
        }

        let changed = sql
            .changed_tables()
            .map(|(line, table)| (line, table.to_owned()));
        let violations = saved_tables(sql.code)
            .chain(changed)
            // The view of another domain has its own answer.
            .filter(|(_, name)| self.owners.others(&sql.file.domain, name).is_empty())
            .filter(|(_, name)| self.schema.is_view(name))
            .filter_map(|(line, view)| Some((line, self.saved_through(&view)?)));

        violation::first_of_each(&sql.file.path, violations)
    }

    fn saved_through(&self, view: &str) -> Option<Violation> {
        let tables = self.schema.tables_behind(view);

        (!tables.is_empty()).then(|| {
            Violation::new(
                "S15",
                format!("a repository does not save through a view, {view}"),
                format!("Save its table, {}", tables.join(" or ")),
            )
        })
    }
}
