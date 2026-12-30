use std::collections::HashSet;
use std::convert::Infallible;
use std::ops::ControlFlow;

use sqlparser::ast::{
    Expr, Insert, OnConflictAction, OnInsert, Query, Select, Statement, TableFactor, Visitor,
};

use crate::check::tables::sql;
use crate::check::tables::sql::named_columns::NamedColumns;
use crate::check::tables::sql::sources::{self, RequiredTables, Source};

type VisitResult = ControlFlow<Infallible>;

/// How a statement reads its tables.
#[derive(Default)]
pub(crate) struct Reads {
    pub(crate) selects: Vec<RequiredTables>,
    /// The tables that a `WHERE` names, in a query or by one of their columns.
    pub(crate) in_conditions: HashSet<String>,
    alone_with_a_condition: HashSet<String>,
}

impl Visitor for Reads {
    type Break = Infallible;

    fn pre_visit_statement(&mut self, statement: &Statement) -> VisitResult {
        match statement {
            Statement::Update(update) => {
                let sources = sources::sources_of_update(update);
                self.add_condition(
                    update.selection.as_ref(),
                    &sources,
                    NamedColumns::without_joins,
                );
            }
            Statement::Delete(delete) => {
                let sources = sources::sources_of_delete(delete);
                self.add_condition(
                    delete.selection.as_ref(),
                    &sources,
                    NamedColumns::without_joins,
                );
            }
            Statement::Insert(Insert {
                on: Some(OnInsert::OnConflict(conflict)),
                ..
            }) => {
                if let OnConflictAction::DoUpdate(update) = &conflict.action {
                    self.add_condition(update.selection.as_ref(), &[], NamedColumns::of);
                }
            }
            _ => {}
        }

        ControlFlow::Continue(())
    }

    /// Only then is it known which names of its `WITH` are in a `WHERE`.
    fn post_visit_query(&mut self, query: &Query) -> VisitResult {
        let declarations = query.with.iter().flat_map(|with| &with.cte_tables);

        for declaration in declarations.rev() {
            let name = declaration.alias.name.value.to_lowercase();

            if self.in_conditions.contains(&name) || self.alone_with_a_condition.contains(&name) {
                self.add_tables(&declaration.query);
            }
            self.add_filtered(&declaration.query);
        }

        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, table: &TableFactor) -> VisitResult {
        if let TableFactor::Derived { subquery, .. } = table {
            self.add_filtered(subquery);
        }

        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> VisitResult {
        let has_a_comma = select.from.len() > 1;
        let columns_of = if has_a_comma {
            NamedColumns::without_joins
        } else {
            NamedColumns::of
        };
        let sources = sources::sources(&select.from);
        self.add_condition(select.selection.as_ref(), &sources, columns_of);
        self.selects.push(sources::required_tables(&select.from));

        ControlFlow::Continue(())
    }
}

impl Reads {
    /// `JOIN (SELECT company_id FROM company_members WHERE user_id = ?)` checks a right too.
    fn add_filtered(&mut self, query: &Query) {
        let filtered = sources::selects_of(query)
            .into_iter()
            .filter(|select| select.selection.is_some())
            .flat_map(|select| sources::sources(&select.from));

        self.in_conditions
            .extend(filtered.map(|source| source.table));
    }

    fn add_tables(&mut self, query: &Query) {
        let sources = sources::sources_of_query(query);

        self.in_conditions
            .extend(sources.into_iter().map(|source| source.table));
    }

    fn add_condition(
        &mut self,
        condition: Option<&Expr>,
        sources: &[Source],
        columns_of: fn(&Expr) -> NamedColumns,
    ) {
        let Some(condition) = condition else {
            return;
        };
        self.in_conditions.extend(sql::named_tables(condition));

        // A table that is alone is what the statement reads, not a right that it checks.
        if let [source] = sources {
            self.alone_with_a_condition.insert(source.table.clone());
        } else {
            let columns = columns_of(condition);
            let named = sources
                .iter()
                .filter(|source| columns.can_belong_to(source));

            self.in_conditions
                .extend(named.map(|source| source.table.clone()));
        }
    }
}
