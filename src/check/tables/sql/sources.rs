use sqlparser::ast::{
    Delete, FromTable, JoinOperator, Query, Select, SetExpr, TableFactor, TableWithJoins, Update,
    UpdateTableFromKind,
};

use crate::check::tables::sql;

/// A table that a statement reads, with the name that its columns use.
pub(super) struct Source {
    pub(super) table: String,
    pub(super) name: String,
}

/// A line disappears when one of these tables has no match for it.
pub(crate) struct RequiredTables {
    pub(crate) first: Vec<String>,
    pub(crate) joined: Vec<String>,
    /// The first one, or the one of a `RIGHT JOIN`: a read can be about it.
    pub(crate) beside: Vec<String>,
}

pub(super) fn sources_of_update(update: &Update) -> Vec<Source> {
    let from = match &update.from {
        Some(UpdateTableFromKind::BeforeSet(tables) | UpdateTableFromKind::AfterSet(tables)) => {
            tables.as_slice()
        }
        None => &[],
    };

    sources(std::iter::once(&update.table).chain(from))
}

pub(super) fn sources_of_delete(delete: &Delete) -> Vec<Source> {
    let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;

    sources(from.iter().chain(delete.using.iter().flatten()))
}

pub(super) fn sources<'sql>(from: impl IntoIterator<Item = &'sql TableWithJoins>) -> Vec<Source> {
    from.into_iter()
        .flat_map(|tables| {
            let joined = tables.joins.iter().map(|join| &join.relation);

            std::iter::once(&tables.relation).chain(joined)
        })
        .flat_map(tables_in)
        .collect()
}

/// A comma between two tables joins them too.
pub(super) fn required_tables(from: &[TableWithJoins]) -> RequiredTables {
    let joins = || from.iter().flat_map(|tables| &tables.joins);
    let strict = joins()
        .filter(|join| requires_both(&join.join_operator))
        .map(|join| &join.relation);
    let right = joins()
        .filter(|join| is_right(&join.join_operator))
        .map(|join| &join.relation);
    let after_a_comma = from.iter().skip(1).map(|tables| &tables.relation);
    let joined: Vec<&TableFactor> = after_a_comma.chain(strict).collect();
    let first = from.first().map(|tables| &tables.relation);

    RequiredTables {
        first: names(first),
        beside: names(first.into_iter().chain(right)),
        joined: names(joined),
    }
}

fn names<'sql>(relations: impl IntoIterator<Item = &'sql TableFactor>) -> Vec<String> {
    relations
        .into_iter()
        .flat_map(tables_in)
        .map(|source| source.table)
        .collect()
}

fn tables_in(relation: &TableFactor) -> Vec<Source> {
    match relation {
        TableFactor::Table { name, alias, .. } => sql::name_of(name)
            .map(|table| Source {
                name: alias
                    .as_ref()
                    .map_or_else(|| table.clone(), |alias| alias.name.value.to_lowercase()),
                table,
            })
            .into_iter()
            .collect(),
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => sources([table_with_joins.as_ref()]),
        TableFactor::Derived {
            subquery,
            alias: Some(alias),
            ..
        } => sources_of_query(subquery)
            .into_iter()
            .map(|source| Source {
                name: alias.name.value.to_lowercase(),
                ..source
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn sources_of_query(query: &Query) -> Vec<Source> {
    selects_of(query)
        .into_iter()
        .flat_map(|select| sources(&select.from))
        .collect()
}

/// Each side of its `UNION`.
pub(super) fn selects_of(query: &Query) -> Vec<&Select> {
    let mut selects = Vec::new();
    let mut pending = vec![query.body.as_ref()];

    while let Some(body) = pending.pop() {
        match body {
            SetExpr::Select(select) => selects.push(select.as_ref()),
            SetExpr::Query(query) => pending.push(&query.body),
            SetExpr::SetOperation { left, right, .. } => {
                pending.extend([left, right].map(AsRef::as_ref));
            }
            _ => {}
        }
    }

    selects
}

fn requires_both(operator: &JoinOperator) -> bool {
    matches!(
        operator,
        JoinOperator::Join(_)
            | JoinOperator::Inner(_)
            | JoinOperator::CrossJoin(_)
            | JoinOperator::StraightJoin(_)
    )
}

fn is_right(operator: &JoinOperator) -> bool {
    matches!(
        operator,
        JoinOperator::Right(_) | JoinOperator::RightOuter(_)
    )
}
