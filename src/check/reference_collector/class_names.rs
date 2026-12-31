use std::ops::ControlFlow;

use php_ast::owned::visitor::OwnedVisitor;
use php_ast::owned::{Arg, Expr, ExprKind, MethodCallExpr, Name, StaticMethodCallExpr};

use crate::check::calls;
use crate::check::php_code::{ReferenceKind, RouteClass};
use crate::check::reference_collector::{ReferenceCollector, VisitResult};

impl ReferenceCollector<'_> {
    pub(super) fn method_call(&mut self, call: &MethodCallExpr) -> VisitResult {
        self.visit_expr(&call.object)?;
        self.visit_expr(&call.method)?;

        if let Some(kind) = calls::field_call(call) {
            self.add(call.method.span, kind);
        }

        let role = calls::role_in_a_route(&call.method);
        call.args.iter().try_for_each(|argument| match role {
            Some(role) => self.class_of_route(argument, role),
            None => self.visit_arg(argument),
        })
    }

    pub(super) fn static_method_call(&mut self, call: &StaticMethodCallExpr) -> VisitResult {
        self.date(&call.class, Some(&call.method), &call.args);
        self.declared_in_the_entry_points(call);
        self.class_member(&call.class, &call.method)?;

        call.args
            .iter()
            .try_for_each(|argument| self.visit_arg(argument))
    }

    fn declared_in_the_entry_points(&mut self, call: &StaticMethodCallExpr) {
        let ExprKind::Name(name) = &call.class.kind else {
            return;
        };

        if let Some(kind) = self.scope.class(name).and_then(|class| {
            calls::route(&class, call).or_else(|| calls::listened_event(&class, call))
        }) {
            self.add(name.span, kind);
        }
    }

    fn class_of_route(&mut self, argument: &Arg, role: fn(String) -> RouteClass) -> VisitResult {
        let class = argument
            .value()
            .and_then(calls::named_class)
            .and_then(|name| Some((name.span, self.scope.class(name)?)));

        match class {
            Some((span, class)) => {
                self.add(span, ReferenceKind::OfRoute(role(class)));
                ControlFlow::Continue(())
            }
            None => self.visit_arg(argument),
        }
    }

    pub(super) fn class_member(&mut self, class: &Expr, member: &Expr) -> VisitResult {
        let (ExprKind::Name(name), ExprKind::Identifier(member)) = (&class.kind, &member.kind)
        else {
            self.visit_expr(class)?;
            return self.visit_expr(member);
        };

        // `Order::class` is the name of the class, and `Order::LIMIT` a value that it holds.
        if member.eq_ignore_ascii_case("class") {
            return self.visit_name(name);
        }

        if let Some(class) = self.class_of_member(name) {
            let member = member.to_string();
            self.add(name.span, ReferenceKind::ClassMember { class, member });
        }

        ControlFlow::Continue(())
    }

    fn class_of_member(&self, name: &Name) -> Option<String> {
        if self.scope.is_current_class(name) {
            return self.code.classes.last().map(|class| class.name.clone());
        }

        self.scope.class(name)
    }

    pub(super) fn date(&mut self, class: &Expr, method: Option<&Expr>, arguments: &[Arg]) {
        let ExprKind::Name(name) = &class.kind else {
            return;
        };

        if let Some(kind) = self
            .scope
            .class(name)
            .and_then(|class| calls::date_reference(&class, method, arguments))
        {
            self.add(name.span, kind);
        }
    }
}
