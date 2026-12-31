mod file_sql;
mod migrations;
mod owners;
mod ownership;
mod questions;
mod reads;
mod saved_views;
mod schema;
mod sql;
pub(crate) mod unique_keys;

use std::path::Path;

use crate::check::class_index::ClassIndex;
use crate::check::php_code::PhpCode;
use crate::check::source_file::SourceFile;
use crate::check::violation::Diagnostic;
use crate::failure::Failure;

use file_sql::FileSql;
use owners::TableOwners;
use saved_views::SavedViews;
use schema::Schema;

/// What the domains do with the tables of the others.
pub(crate) fn check(
    root: &Path,
    files: &[(SourceFile, PhpCode)],
    classes: &ClassIndex<'_>,
) -> Result<Vec<Diagnostic>, Failure> {
    let schema = Schema::read(root)?;
    let owners = TableOwners::new(files, classes, &schema);
    let files: Vec<FileSql<'_>> = files
        .iter()
        .map(|(file, code)| FileSql::new(file, code))
        .collect();
    let mut diagnostics = ownership::check(&files, &owners);
    diagnostics.extend(questions::check(&files, &owners));
    let views = SavedViews {
        schema: &schema,
        owners: &owners,
    };

    for file in &files {
        diagnostics.extend(reads::check(file, &owners));
        diagnostics.extend(views.check(file));
    }

    Ok(diagnostics)
}
