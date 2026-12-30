use std::collections::HashSet;

use crate::check::php_code::PhpCode;
use crate::check::source_file::SourceFile;
use crate::check::tables::owners::{TableOwners, saved_tables};
use crate::check::tables::sql;
use crate::check::violation::{Diagnostic, Violation};

/// Only the domain that owns a table changes it.
pub(crate) fn check(files: &[(SourceFile, PhpCode)], owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    files
        .iter()
        .flat_map(|(file, code)| check_file(file, code, owners))
        .chain(foreign_keys_between_domains(owners))
        .collect()
}

fn check_file(file: &SourceFile, code: &PhpCode, owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    let mut reported = HashSet::new();
    let shared = saved_tables(code)
        .filter_map(|(line, table)| Some((line, saved_by_several(&file.domain, &table, owners)?)));
    let changed = code.texts().flat_map(|(line, text)| {
        sql::tables_changed_by(text)
            .into_iter()
            .filter_map(move |table| {
                Some((line, changed_from_outside(&file.domain, &table, owners)?))
            })
    });

    shared
        .chain(changed)
        .filter(|(_, violation)| reported.insert(violation.clone()))
        .map(|(line, violation)| violation.at(&file.path, Some(line)))
        .collect()
}

fn saved_by_several(domain: &str, table: &str, owners: &TableOwners<'_>) -> Option<Violation> {
    let other = owners
        .of(table)
        .into_iter()
        .find(|owner| *owner != domain)?;
    let (first, second) = (domain.min(other), domain.max(other));

    Some(Violation::new(
        "S13",
        format!("two domains save the table {table}, {first} and {second}"),
        "Keep one, and let the other raise an event that it listens to",
    ))
}

fn changed_from_outside(domain: &str, table: &str, owners: &TableOwners<'_>) -> Option<Violation> {
    let owner = owners.others(domain, table).into_iter().next()?;

    Some(Violation::new(
        "S13",
        format!("a domain does not change the table of another one, {table} of {owner}"),
        format!("Raise an event that {owner} listens to"),
    ))
}

fn foreign_keys_between_domains(owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    owners
        .foreign_keys_between_domains()
        .map(|(table, key)| {
            Violation::new(
                "S13",
                format!(
                    "no foreign key goes from one domain to another, {table} to {}",
                    key.referenced_table
                ),
                "Keep the identifier in a simple column",
            )
            .at(&key.path, key.line)
        })
        .collect()
}
