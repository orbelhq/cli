use std::ops::ControlFlow;

use php_ast::owned::visitor::{OwnedVisitor, walk_owned_expr};
use php_ast::owned::{BinaryExpr, Expr, ExprKind, MatchExpr, TernaryExpr};
use php_ast::{AssignOp, BinaryOp};

use super::{BodyReader, VisitResult};

impl BodyReader {
    pub(super) fn operand(&mut self, expression: &Expr) -> VisitResult {
        match &expression.kind {
            ExprKind::Binary(operation) => self.operation(operation),
            ExprKind::Ternary(choice) => self.ternary(choice),
            ExprKind::Match(choice) => self.choice(choice),
            ExprKind::Closure(closure) => {
                self.inside_a_decision(|reader| reader.visit_block(&closure.body))
            }
            ExprKind::ArrowFunction(arrow) => {
                self.on_the_same_level(|reader| reader.visit_expr(&arrow.body))
            }
            ExprKind::AnonymousClass(_) => ControlFlow::Continue(()),
            kind => {
                self.complexity.paths += u32::from(can_skip_a_part(kind));
                walk_owned_expr(self, expression)
            }
        }
    }

    /// Each change between `&&` and `||` is one more thing to follow.
    fn operation(&mut self, operation: &BinaryExpr) -> VisitResult {
        self.operand_of_operation(&operation.left)?;
        if is_boolean(operation.op) && self.last_operator != Some(operation.op) {
            self.complexity.cognitive += 1;
            self.last_operator = Some(operation.op);
        }

        self.operand_of_operation(&operation.right)
    }

    fn operand_of_operation(&mut self, operand: &Expr) -> VisitResult {
        match &operand.kind {
            ExprKind::Binary(operation) => self.operation(operation),
            _ => self.visit_expr(operand),
        }
    }

    fn ternary(&mut self, choice: &TernaryExpr) -> VisitResult {
        self.decide();
        self.visit_expr(&choice.condition)?;

        self.on_the_same_level(|reader| {
            choice
                .then_expr
                .iter()
                .chain([&choice.else_expr])
                .try_for_each(|answer| reader.visit_expr(answer))
        })
    }

    fn choice(&mut self, choice: &MatchExpr) -> VisitResult {
        self.visit_expr(&choice.subject)?;

        self.one_level_deeper(|reader| {
            choice
                .arms
                .iter()
                .try_for_each(|arm| reader.visit_match_arm(arm))
        })
    }
}

fn is_boolean(operator: BinaryOp) -> bool {
    matches!(
        operator,
        BinaryOp::BooleanAnd | BinaryOp::BooleanOr | BinaryOp::LogicalAnd | BinaryOp::LogicalOr
    )
}

fn can_skip_a_part(kind: &ExprKind) -> bool {
    match kind {
        ExprKind::NullCoalesce(_)
        | ExprKind::NullsafePropertyAccess(_)
        | ExprKind::NullsafeMethodCall(_) => true,
        ExprKind::Assign(assignment) => assignment.op == AssignOp::Coalesce,
        _ => false,
    }
}
