use std::collections::HashSet;

use crate::check::php_code::{PhpCode, ReferenceKind};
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
        .filter_map(|(line, table)| Some((line, saved_by_several(&table, owners)?)));
    let changed = code.references.iter().flat_map(|reference| {
        let tables = match &reference.kind {
            ReferenceKind::Text(text) => changed_tables(text),
            _ => Vec::new(),
        };

        tables
            .into_iter()
            .filter_map(|table| changed_from_outside(&file.domain, &table, owners))
            .map(|violation| (reference.line, violation))
    });

    shared
        .chain(changed)
        .filter(|(_, violation)| reported.insert(violation.clone()))
        .map(|(line, violation)| violation.at(&file.path, Some(line)))
        .collect()
}

fn changed_tables(text: &str) -> Vec<String> {
    sql::parse_text(text)
        .iter()
        .flat_map(sql::changed_tables)
        .collect()
}

fn saved_by_several(table: &str, owners: &TableOwners<'_>) -> Option<Violation> {
    let domains: Vec<&str> = owners.of(table).into_iter().collect();

    (domains.len() > 1).then(|| {
        Violation::new(
            "S13",
            format!(
                "two domains save the table {table}, {}",
                domains.join(" and ")
            ),
            "Keep one, and let the other raise an event that it listens to",
        )
    })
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
        .schema
        .foreign_keys()
        .filter(|(table, key)| {
            let domains = owners.of(table);
            let referenced = owners.of(&key.referenced_table);

            !domains.is_empty() && !referenced.is_empty() && domains.is_disjoint(&referenced)
        })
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
