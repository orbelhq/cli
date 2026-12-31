use std::collections::BTreeMap;
use std::path::Path;

use crate::check::violation::{Diagnostic, Violation};
use crate::project::migration_folders::{MIGRATIONS, database_folders};

/// A database that already ran a migration never runs it again.
pub(super) fn broken(
    root: &Path,
    approved: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
) -> Vec<Diagnostic> {
    approved
        .iter()
        .filter_map(|(file, fingerprint)| {
            let violation = match now.get(file) {
                Some(same) if same == fingerprint => return None,
                Some(_) => changed(),
                None => gone(),
            };

            Some(violation.at(&place_of(root, file), None))
        })
        .collect()
}

fn changed() -> Violation {
    Violation::new(
        "P8",
        "this migration changed since it was approved, but a server that ran it will not run it \
         again",
        "Bring it back from git, and write the change in a new migration",
    )
}

fn gone() -> Violation {
    Violation::new(
        "P8",
        "this migration was approved, and it is gone",
        "Bring it back from git. To undo what it does, write a new migration",
    )
}

fn place_of(root: &Path, file: &str) -> String {
    database_folders()
        .chain([MIGRATIONS.to_owned()])
        .map(|folder| format!("{folder}/{file}"))
        .find(|place| root.join(place).is_file())
        .unwrap_or_else(|| format!("{MIGRATIONS}/{file}"))
}
