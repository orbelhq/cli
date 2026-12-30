use php_ast::Span;
use php_ast::owned::Expr;
use php_ast::owned::visitor::{OwnedVisitor, walk_owned_expr};

use crate::check::literals;
use crate::check::php_code::ReferenceKind;
use crate::check::reference_collector::{ReferenceCollector, VisitResult};

impl ReferenceCollector<'_> {
    pub(super) fn operation(&mut self, expression: &Expr) -> VisitResult {
        let pieces = literals::pieces_of(expression);

        if pieces.len() > 1 {
            return self.concatenation(expression.span, &pieces);
        }

        walk_owned_expr(self, expression)
    }

    /// Its pieces are one text, and only what is not a text is still unknown.
    fn concatenation(&mut self, span: Span, pieces: &[&Expr]) -> VisitResult {
        let text = literals::text_of_pieces(pieces);
        let is_sql = literals::is_sql(&text);

        if is_sql || literals::is_a_part_of_sql(&text) {
            self.add(span, ReferenceKind::Text(text));
        }

        pieces.iter().try_for_each(|piece| {
            if is_sql {
                self.piece_of_sql(piece)
            } else {
                self.visit_expr(piece)
            }
        })
    }

    /// The text itself is already read, but not the class or the code that it holds.
    fn piece_of_sql(&mut self, piece: &Expr) -> VisitResult {
        let Some(text) = literals::text_of(&piece.kind) else {
            return self.visit_expr(piece);
        };

        if let Some(class) = literals::class_name_in(&text) {
            self.add(piece.span, ReferenceKind::Class(class));
        }

        walk_owned_expr(self, piece)
    }

    pub(super) fn literal(&mut self, expression: &Expr) {
        let Some(text) = literals::text_of(&expression.kind) else {
            return;
        };

        self.add(
            expression.span,
            literals::class_name_in(&text).map_or(ReferenceKind::Text(text), ReferenceKind::Class),
        );
    }
}
