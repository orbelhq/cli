use std::collections::{BTreeMap, BTreeSet};

use crate::check::class_index::ClassIndex;
use crate::check::php_code::{Class, PhpCode, short_name};
use crate::check::source_file::SourceFile;
use crate::check::tables::schema::{ForeignKey, Schema};

const DATABASE: &str = "Orbel\\Persistence\\Database";

/// Which domain saves each table.
pub(crate) struct TableOwners<'project> {
    schema: &'project Schema,
    domains: BTreeMap<String, BTreeSet<&'project str>>,
}

impl<'project> TableOwners<'project> {
    pub(crate) fn new(
        files: &'project [(SourceFile, PhpCode)],
        classes: &ClassIndex<'_>,
        schema: &'project Schema,
    ) -> Self {
        let mut domains: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();

        for (file, code) in files {
            let lists = code
                .classes
                .iter()
                .filter(|class| classes.is_aggregate(&class.name))
                .flat_map(tables_of_lists);

            for table in saved_tables(code).map(|(_, table)| table).chain(lists) {
                domains.entry(table).or_default().insert(&file.domain);
            }
        }

        Self { schema, domains }
    }

    /// With the table that holds each one.
    pub(crate) fn foreign_keys_between_domains(&self) -> impl Iterator<Item = (&str, &ForeignKey)> {
        self.schema.foreign_keys().filter(|(table, key)| {
            let domains = self.of(table);
            let referenced = self.of(&key.referenced_table);

            !domains.is_empty() && !referenced.is_empty() && domains.is_disjoint(&referenced)
        })
    }

    pub(crate) fn of(&self, table: &str) -> BTreeSet<&'project str> {
        self.schema
            .tables_behind(table)
            .into_iter()
            .filter_map(|table| self.domains.get(table))
            .flatten()
            .copied()
            .collect()
    }

    /// Nobody, when this domain owns it too.
    pub(crate) fn others(&self, domain: &str, table: &str) -> BTreeSet<&'project str> {
        let owners = self.of(table);

        if owners.contains(domain) {
            return BTreeSet::new();
        }

        owners
    }
}

/// What the repositories save and remove, with the lines.
pub(crate) fn saved_tables(code: &PhpCode) -> impl Iterator<Item = (u32, String)> {
    code.calls_of(DATABASE).filter_map(|(line, call)| {
        let is_a_change = ["save", "remove"]
            .iter()
            .any(|method| call.method.eq_ignore_ascii_case(method));

        is_a_change
            .then_some(call.first_text.as_ref())
            .flatten()
            .map(|table| (line, table.to_lowercase()))
    })
}

/// The core names the table of a list after its aggregate: `invoice_installments`.
fn tables_of_lists(aggregate: &Class) -> impl Iterator<Item = String> {
    let prefix = snake_case(short_name(&aggregate.name));

    aggregate
        .definition
        .lists
        .iter()
        .map(move |field| format!("{prefix}_{}", snake_case(field)))
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();

    for (position, letter) in name.char_indices() {
        if position > 0 && letter.is_ascii_uppercase() {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
    }

    snake
}
