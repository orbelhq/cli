use std::collections::HashMap;
use std::convert::Infallible;
use std::ops::ControlFlow;

use sqlparser::ast::{BinaryOperator, Expr, ObjectName, Query, Visit, Visitor};

use crate::check::tables::sql::sources::Source;

type VisitResult = ControlFlow<Infallible>;

/// The columns of a condition, by the name before them.
#[derive(Default)]
pub(super) struct NamedColumns {
    uses: HashMap<String, usize>,
    uses_in_a_join: HashMap<String, usize>,
    has_a_column_without_a_table: bool,
    can_join: bool,
    open_queries: usize,
}

impl NamedColumns {
    pub(super) fn of(condition: &Expr) -> Self {
        Self::default().read(condition)
    }

    /// `c.id = o.company_id` only joins two tables when a comma separates them.
    pub(super) fn without_joins(condition: &Expr) -> Self {
        let columns = Self {
            can_join: true,
            ..Self::default()
        };

        columns.read(condition)
    }

    fn read(mut self, condition: &Expr) -> Self {
        let ControlFlow::Continue(()) = condition.visit(&mut self);

        self
    }

    pub(super) fn can_belong_to(&self, source: &Source) -> bool {
        self.has_a_column_without_a_table
            || self.uses.get(&source.name) > self.uses_in_a_join.get(&source.name)
    }
}

impl Visitor for NamedColumns {
    type Break = Infallible;

    fn pre_visit_query(&mut self, _query: &Query) -> VisitResult {
        self.open_queries += 1;

        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _query: &Query) -> VisitResult {
        self.open_queries -= 1;

        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expression: &Expr) -> VisitResult {
        match expression {
            Expr::BinaryOp {
                left,
                op: BinaryOperator::Eq,
                right,
            } if self.can_join => {
                if let (Some(left), Some(right)) = (table_of(left), table_of(right)) {
                    *self.uses_in_a_join.entry(left).or_default() += 1;
                    *self.uses_in_a_join.entry(right).or_default() += 1;
                }
            }
            Expr::MatchAgainst { columns, .. } => {
                for table in columns.iter().filter_map(table_of_name) {
                    *self.uses.entry(table).or_default() += 1;
                }
            }
            Expr::CompoundIdentifier(_) => {
                if let Some(table) = table_of(expression) {
                    *self.uses.entry(table).or_default() += 1;
                }
            }
            Expr::Identifier(_) if self.open_queries == 0 => {
                self.has_a_column_without_a_table = true;
            }
            _ => {}
        }

        ControlFlow::Continue(())
    }
}

/// The name before a column.
fn table_of(column: &Expr) -> Option<String> {
    match column {
        Expr::CompoundIdentifier(names) => match names.as_slice() {
            [.., table, _column] => Some(table.value.to_lowercase()),
            _ => None,
        },
        _ => None,
    }
}

fn table_of_name(column: &ObjectName) -> Option<String> {
    match column.0.as_slice() {
        [.., table, _column] => table.as_ident().map(|table| table.value.to_lowercase()),
        _ => None,
    }
}
