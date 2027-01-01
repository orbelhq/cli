mod expressions;

use std::convert::Infallible;
use std::ops::ControlFlow;

use php_ast::BinaryOp;
use php_ast::owned::visitor::{OwnedVisitor, walk_owned_stmt};
use php_ast::owned::{
    Block, CatchClause, Expr, IfStmt, MatchArm, Stmt, StmtKind, SwitchStmt, TryCatchStmt,
};

use crate::check::php_code::Complexity;

pub(super) fn of(body: &Block) -> Complexity {
    read(|reader| reader.visit_block(body))
}

pub(super) fn of_expression(body: &Expr) -> Complexity {
    read(|reader| reader.visit_expr(body))
}

fn read(visit: impl FnOnce(&mut BodyReader) -> VisitResult) -> Complexity {
    let mut reader = BodyReader::default();
    reader.complexity.paths = 1;
    let ControlFlow::Continue(()) = visit(&mut reader);

    reader.complexity
}

/// The cognitive complexity is the one of `SonarSource`, where a `match` costs nothing: it is the
/// way out of a `switch`.
#[derive(Default)]
struct BodyReader {
    complexity: Complexity,
    level: u32,
    /// The blocks that make a decision inside them harder to follow.
    decisions: u32,
    /// The last `&&` or `||` of the condition.
    last_operator: Option<BinaryOp>,
}

type VisitResult = ControlFlow<Infallible>;

impl OwnedVisitor for BodyReader {
    type Break = Infallible;

    fn visit_stmt(&mut self, statement: &Stmt) -> VisitResult {
        match &statement.kind {
            StmtKind::If(branches) => self.branches(branches),
            StmtKind::Switch(switch) => self.switch(switch),
            StmtKind::TryCatch(attempt) => self.attempt(attempt),
            StmtKind::While(repeated) => self.repeat([&repeated.condition], &repeated.body),
            StmtKind::DoWhile(repeated) => self.repeat([&repeated.condition], &repeated.body),
            StmtKind::For(repeated) => self.repeat(
                [&repeated.init, &repeated.condition, &repeated.update]
                    .into_iter()
                    .flatten(),
                &repeated.body,
            ),
            StmtKind::Foreach(repeated) => self.repeat([&repeated.expr], &repeated.body),
            StmtKind::Break(Some(_)) | StmtKind::Continue(Some(_)) | StmtKind::Goto(_) => {
                self.complexity.cognitive += 1;
                ControlFlow::Continue(())
            }
            StmtKind::Function(_) | StmtKind::Class(_) => ControlFlow::Continue(()),
            _ => walk_owned_stmt(self, statement),
        }
    }

    fn visit_expr(&mut self, expression: &Expr) -> VisitResult {
        let outside = self.last_operator.take();
        let visited = self.operand(expression);
        self.last_operator = outside;

        visited
    }

    fn visit_catch_clause(&mut self, catch: &CatchClause) -> VisitResult {
        self.decide();
        self.inside_a_decision(|reader| reader.visit_block(&catch.body))
    }

    fn visit_match_arm(&mut self, arm: &MatchArm) -> VisitResult {
        self.complexity.paths += u32::from(arm.conditions.is_some());
        arm.conditions
            .iter()
            .flatten()
            .try_for_each(|condition| self.visit_expr(condition))?;
        self.visit_expr(&arm.body)
    }
}

impl BodyReader {
    fn decide(&mut self) {
        self.complexity.paths += 1;
        self.complexity.cognitive += 1 + self.decisions;
    }

    fn inside_a_decision(&mut self, visit: impl FnOnce(&mut Self) -> VisitResult) -> VisitResult {
        self.on_the_same_level(|reader| reader.one_level_deeper(visit))
    }

    /// A decision that opens no block.
    fn on_the_same_level(&mut self, visit: impl FnOnce(&mut Self) -> VisitResult) -> VisitResult {
        self.decisions += 1;
        let visited = visit(self);
        self.decisions -= 1;

        visited
    }

    fn one_level_deeper(&mut self, visit: impl FnOnce(&mut Self) -> VisitResult) -> VisitResult {
        self.level += 1;
        self.complexity.levels = self.complexity.levels.max(self.level);
        let visited = visit(self);
        self.level -= 1;

        visited
    }

    fn repeat<'code>(
        &mut self,
        heads: impl IntoIterator<Item = &'code Expr>,
        body: &Stmt,
    ) -> VisitResult {
        self.decide();
        heads
            .into_iter()
            .try_for_each(|head| self.visit_expr(head))?;

        self.inside_a_decision(|reader| reader.visit_stmt(body))
    }

    fn branches(&mut self, branches: &IfStmt) -> VisitResult {
        self.decide();
        self.visit_expr(&branches.condition)?;
        self.inside_a_decision(|reader| reader.visit_stmt(&branches.then_branch))?;

        for branch in &branches.elseif_branches {
            self.complexity.paths += 1;
            self.complexity.cognitive += 1;
            self.visit_expr(&branch.condition)?;
            self.inside_a_decision(|reader| reader.visit_stmt(&branch.body))?;
        }

        branches.else_branch.iter().try_for_each(|branch| {
            self.complexity.cognitive += 1;
            self.inside_a_decision(|reader| reader.visit_stmt(branch))
        })
    }

    fn switch(&mut self, switch: &SwitchStmt) -> VisitResult {
        self.complexity.cognitive += 1 + self.decisions;
        self.visit_expr(&switch.expr)?;

        self.inside_a_decision(|reader| {
            switch.body.cases.iter().try_for_each(|case| {
                reader.complexity.paths += u32::from(case.value.is_some());
                case.value
                    .iter()
                    .try_for_each(|value| reader.visit_expr(value))?;
                reader.one_level_deeper(|reader| {
                    case.body
                        .iter()
                        .try_for_each(|statement| reader.visit_stmt(statement))
                })
            })
        })
    }

    fn attempt(&mut self, attempt: &TryCatchStmt) -> VisitResult {
        self.one_level_deeper(|reader| reader.visit_block(&attempt.body))?;
        attempt
            .catches
            .iter()
            .try_for_each(|catch| self.visit_catch_clause(catch))?;

        attempt
            .finally
            .iter()
            .try_for_each(|block| self.one_level_deeper(|reader| reader.visit_block(block)))
    }
}
