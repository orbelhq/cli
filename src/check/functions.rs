use std::convert::Infallible;
use std::mem;
use std::ops::ControlFlow;

use php_ast::owned::visitor::{
    OwnedVisitor, walk_owned_block, walk_owned_class_member, walk_owned_expr,
    walk_owned_property_hook, walk_owned_stmt,
};
use php_ast::owned::{
    Block, ClassMember, ClassMemberKind, EnumDecl, EnumMemberKind, Expr, ExprKind, MethodDecl,
    Param, Program, PropertyHook, PropertyHookBody, Stmt, StmtKind,
};
use php_ast::{PropertyHookKind, Span};
use php_rs_parser::source_map::SourceMap;

use crate::check::functions::class_context::ClassContext;
use crate::check::parser;
use crate::check::php_code::{Body, Function, FunctionRole};

mod class_context;
mod complexity;

/// The lines of the code are in order, without the blank ones nor the comments.
pub(crate) fn collect(
    program: &Program,
    source_map: &SourceMap,
    lines_of_code: &[u32],
) -> Vec<Function> {
    let mut collector = FunctionCollector {
        source_map,
        lines_of_code,
        class: ClassContext::default(),
        is_in_a_function: false,
        functions: Vec::new(),
    };
    let ControlFlow::Continue(()) = collector.visit_program(program);

    collector.functions
}

struct FunctionCollector<'file> {
    source_map: &'file SourceMap,
    lines_of_code: &'file [u32],
    class: ClassContext,
    /// It already counts the body of its closures.
    is_in_a_function: bool,
    functions: Vec<Function>,
}

type VisitResult = ControlFlow<Infallible>;

impl OwnedVisitor for FunctionCollector<'_> {
    type Break = Infallible;

    fn visit_stmt(&mut self, statement: &Stmt) -> VisitResult {
        match &statement.kind {
            StmtKind::Function(function) => {
                self.functions.push(Function {
                    name: Some(function.name.to_string()),
                    body: Some(self.body(&function.body)),
                    ..self.function(function.name.span, &function.params)
                });
                walk_owned_stmt(self, statement)
            }
            StmtKind::Class(class) => self.inside_a_class(ClassContext::of(class), |collector| {
                walk_owned_stmt(collector, statement)
            }),
            StmtKind::Enum(r#enum) => {
                self.inside_a_class(ClassContext::of_enum(r#enum), |collector| {
                    collector.methods(r#enum);
                    walk_owned_stmt(collector, statement)
                })
            }
            StmtKind::Block(block) => walk_owned_block(self, block),
            _ => walk_owned_stmt(self, statement),
        }
    }

    /// The one of a function: those of an `if` or of a loop are statements.
    fn visit_block(&mut self, block: &Block) -> VisitResult {
        self.inside_a_function(|collector| walk_owned_block(collector, block))
    }

    fn visit_expr(&mut self, expression: &Expr) -> VisitResult {
        match &expression.kind {
            ExprKind::Closure(closure) => {
                let body = (!self.is_in_a_function).then(|| self.body(&closure.body));
                self.functions.push(Function {
                    body,
                    ..self.function(expression.span, &closure.params)
                });
                walk_owned_expr(self, expression)
            }
            ExprKind::ArrowFunction(arrow) => {
                let body = (!self.is_in_a_function).then(|| self.short_body(&arrow.body));
                self.functions.push(Function {
                    body,
                    ..self.function(expression.span, &arrow.params)
                });
                self.inside_a_function(|collector| walk_owned_expr(collector, expression))
            }
            ExprKind::AnonymousClass(class) => self
                .inside_a_class(ClassContext::of(class), |collector| {
                    walk_owned_expr(collector, expression)
                }),
            _ => walk_owned_expr(self, expression),
        }
    }

    fn visit_class_member(&mut self, member: &ClassMember) -> VisitResult {
        if let ClassMemberKind::Method(method) = &member.kind {
            self.method(method);
        }

        walk_owned_class_member(self, member)
    }

    fn visit_property_hook(&mut self, hook: &PropertyHook) -> VisitResult {
        let name = match hook.kind {
            PropertyHookKind::Get => "get",
            _ => "set",
        };
        let body = match &hook.body {
            PropertyHookBody::Block(body) => Some(self.body(body)),
            PropertyHookBody::Expression(body) => Some(self.short_body(body)),
            _ => None,
        };
        self.functions.push(Function {
            name: Some(name.to_owned()),
            body,
            ..self.function(hook.name_span, &hook.params)
        });

        self.inside_a_function(|collector| walk_owned_property_hook(collector, hook))
    }
}

impl FunctionCollector<'_> {
    fn inside_a_class(
        &mut self,
        class: ClassContext,
        visit: impl FnOnce(&mut Self) -> VisitResult,
    ) -> VisitResult {
        let outside = mem::replace(&mut self.class, class);
        let is_in_a_function = mem::take(&mut self.is_in_a_function);
        let visited = visit(self);
        self.class = outside;
        self.is_in_a_function = is_in_a_function;

        visited
    }

    fn inside_a_function(&mut self, visit: impl FnOnce(&mut Self) -> VisitResult) -> VisitResult {
        let outside = mem::replace(&mut self.is_in_a_function, true);
        let visited = visit(self);
        self.is_in_a_function = outside;

        visited
    }

    fn methods(&mut self, r#enum: &EnumDecl) {
        for member in &r#enum.body.members {
            if let EnumMemberKind::Method(method) = &member.kind {
                self.method(method);
            }
        }
    }

    fn method(&mut self, method: &MethodDecl) {
        self.functions.push(Function {
            name: Some(method.name.to_string()),
            role: self.class.role(method),
            body: method.body.as_ref().map(|body| self.body(body)),
            ..self.function(method.name.span, &method.params)
        });
    }

    fn function(&self, span: Span, parameters: &[Param]) -> Function {
        Function {
            line: parser::line_of(span, self.source_map),
            name: None,
            parameters: parameters.len(),
            role: FunctionRole::Other,
            body: None,
        }
    }

    /// The lines of the braces are not counted.
    fn body(&self, body: &Block) -> Body {
        let first = parser::line_of(body.span, self.source_map) + 1;
        let end = parser::last_line_of(body.span, self.source_map);

        Body {
            lines: self.lines_between(first, end),
            complexity: complexity::of(body),
        }
    }

    /// What follows `=>`.
    fn short_body(&self, body: &Expr) -> Body {
        let first = parser::line_of(body.span, self.source_map);
        let end = parser::last_line_of(body.span, self.source_map) + 1;

        Body {
            lines: self.lines_between(first, end),
            complexity: complexity::of_expression(body),
        }
    }

    fn lines_between(&self, first: u32, end: u32) -> usize {
        let before = |line| self.lines_of_code.partition_point(|&other| other < line);

        before(end).saturating_sub(before(first))
    }
}
