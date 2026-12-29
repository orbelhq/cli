use std::convert::Infallible;
use std::ops::ControlFlow;

use sqlparser::ast::{Cte, ObjectName, Query, Statement, Visitor};

use crate::check::tables::sql;

type VisitResult = ControlFlow<Infallible>;

/// The tables of a statement, without the names that its own `WITH` declares.
#[derive(Default)]
pub(super) struct NamedTables {
    pub(super) named: Vec<String>,
    /// Those that it inserts in, updates or empties.
    pub(super) changed: Vec<String>,
    open_queries: Vec<OpenQuery>,
}

struct OpenQuery {
    declared: Vec<String>,
    is_recursive: bool,
    /// Its `WITH` comes before the rest.
    started_queries: usize,
}

impl OpenQuery {
    fn new(query: &Query) -> Self {
        let declarations = query.with.iter().flat_map(|with| &with.cte_tables);

        Self {
            declared: declarations.map(name_of).collect(),
            is_recursive: query.with.as_ref().is_some_and(|with| with.recursive),
            started_queries: 0,
        }
    }

    /// The query of a declaration knows only the names before it, unless it is recursive.
    fn knows_inside(&self, name: &str) -> bool {
        let known = if self.is_recursive {
            self.declared.len()
        } else {
            self.started_queries.saturating_sub(1)
        };

        self.declared.iter().take(known).any(|known| known == name)
    }
}

impl Visitor for NamedTables {
    type Break = Infallible;

    fn pre_visit_statement(&mut self, statement: &Statement) -> VisitResult {
        self.changed.extend(sql::changed_tables(statement));

        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> VisitResult {
        if let Some(outside) = self.open_queries.last_mut() {
            outside.started_queries += 1;
        }
        self.open_queries.push(OpenQuery::new(query));

        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _query: &Query) -> VisitResult {
        self.open_queries.pop();

        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, table: &ObjectName) -> VisitResult {
        if let Some(name) = sql::name_of(table).filter(|name| !self.is_declared(name)) {
            self.named.push(name);
        }

        ControlFlow::Continue(())
    }
}

impl NamedTables {
    fn is_declared(&self, name: &str) -> bool {
        self.open_queries
            .split_last()
            .is_some_and(|(query, outside)| {
                query.declared.iter().any(|declared| declared == name)
                    || outside.iter().any(|query| query.knows_inside(name))
            })
    }
}

fn name_of(declaration: &Cte) -> String {
    declaration.alias.name.value.to_lowercase()
}
