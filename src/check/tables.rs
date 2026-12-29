mod owners;
mod ownership;
mod questions;
mod schema;
mod sql;

use std::path::Path;

use crate::check::php_code::{ClassIndex, PhpCode};
use crate::check::source_file::SourceFile;
use crate::check::violation::Diagnostic;
use crate::failure::Failure;

use owners::TableOwners;
use schema::Schema;

/// What the domains do with the tables of the others.
pub(crate) fn check(
    root: &Path,
    files: &[(SourceFile, PhpCode)],
    classes: &ClassIndex<'_>,
) -> Result<Vec<Diagnostic>, Failure> {
    let schema = Schema::read(root)?;
    let owners = TableOwners::new(files, classes, &schema);
    let mut diagnostics = ownership::check(files, &owners);
    diagnostics.extend(questions::check(files, &owners));

    Ok(diagnostics)
}
