use crate::check::tables::file_sql::FileSql;
use crate::check::tables::owners::{TableOwners, saved_tables};
use crate::check::violation::{self, Diagnostic, Violation};

/// Only the domain that owns a table changes it.
pub(crate) fn check(files: &[FileSql<'_>], owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    files
        .iter()
        .flat_map(|file| check_file(file, owners))
        .chain(foreign_keys_between_domains(owners))
        .collect()
}

fn check_file(sql: &FileSql<'_>, owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    let domain = &sql.file.domain;
    let shared = saved_tables(sql.code)
        .filter_map(|(line, table)| Some((line, saved_by_several(domain, &table, owners)?)));
    let changed = sql
        .changed_tables()
        .filter_map(|(line, table)| Some((line, changed_from_outside(domain, table, owners)?)));

    violation::first_of_each(&sql.file.path, shared.chain(changed))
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
