use std::collections::BTreeSet;

use crate::check::literals;
use crate::check::tables::file_sql::FileSql;
use crate::check::tables::owners::TableOwners;
use crate::check::tables::sql::{RequiredTables, SqlText};
use crate::check::violation::{self, Diagnostic, Violation};

/// What a domain reads in the tables of the others, to show it or to check a right.
pub(crate) fn check(sql: &FileSql<'_>, owners: &TableOwners<'_>) -> Vec<Diagnostic> {
    let rule = if sql.file.is_queries() {
        JOINS_OF_QUERIES
    } else if sql.file.is_repository() {
        READS_OF_A_REPOSITORY
    } else {
        return Vec::new();
    };

    // One text can complete another, so none can be judged alone.
    if sql
        .code
        .texts()
        .any(|(_, text)| literals::is_a_part_of_sql(text))
    {
        return Vec::new();
    }

    let reader = Reader {
        domain: &sql.file.domain,
        owners,
    };
    let violations = sql
        .texts
        .iter()
        .filter(|(_, text)| text.is_whole)
        .flat_map(|(line, text)| {
            (rule.find)(&reader, text).into_iter().filter_map(|table| {
                let owner = owners.others(&sql.file.domain, &table).into_iter().next()?;

                Some((*line, (rule.refuse)(&table, owner)))
            })
        });

    violation::first_of_each(&sql.file.path, violations)
}

struct ReadRule {
    find: fn(&Reader<'_>, &SqlText) -> Vec<String>,
    /// With the name of the table, then its owner.
    refuse: fn(&str, &str) -> Violation,
}

struct Reader<'check> {
    domain: &'check str,
    owners: &'check TableOwners<'check>,
}

impl Reader<'_> {
    /// The tables of one domain disappear together.
    fn joins_two_domains(&self, select: &RequiredTables) -> bool {
        let domains: BTreeSet<&str> = select
            .joined
            .iter()
            .chain(&select.first)
            .flat_map(|table| self.owners.of(table))
            .collect();

        domains.len() > 1
    }

    fn reads_its_own_lines(&self, select: &RequiredTables) -> bool {
        select
            .joined
            .iter()
            .chain(&select.first)
            .any(|table| self.owners.of(table).contains(self.domain))
    }

    fn tables_that_remove_lines<'sql>(&self, select: &'sql RequiredTables) -> Vec<&'sql String> {
        let mut tables = Vec::new();

        if self.joins_two_domains(select) {
            tables.extend(&select.joined);
        }
        if self.reads_its_own_lines(select) {
            tables.extend(&select.beside);
        }

        tables
    }
}

const JOINS_OF_QUERIES: ReadRule = ReadRule {
    find: |reader, sql| {
        sql.reads
            .selects
            .iter()
            .flat_map(|select| reader.tables_that_remove_lines(select))
            .filter(|table| sql.named.contains(*table) && !sql.reads.in_conditions.contains(*table))
            .cloned()
            .collect()
    },
    refuse: |table, owner| {
        Violation::new(
            "S10",
            format!(
                "a read keeps its lines when another domain removes its own, and {table} of \
                 {owner} is joined without LEFT"
            ),
            format!("If it checks a right, name it in WHERE. Otherwise, write LEFT JOIN {table}"),
        )
    },
};

const READS_OF_A_REPOSITORY: ReadRule = ReadRule {
    find: |_, sql| {
        sql.named
            .difference(&sql.changed)
            .filter(|table| !sql.reads.in_conditions.contains(*table))
            .cloned()
            .collect()
    },
    refuse: |table, owner| {
        Violation::new(
            "S10",
            format!(
                "a repository reads the table of another domain only in WHERE, to check a right, \
                 {table} of {owner}"
            ),
            "Read it in Queries to show it, or in a Gateway before a decision",
        )
    },
};
