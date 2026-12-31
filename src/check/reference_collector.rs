use std::convert::Infallible;
use std::ops::ControlFlow;

use php_ast::Span;
use php_ast::owned::visitor::{OwnedVisitor, walk_owned_expr, walk_owned_stmt};
use php_ast::owned::{
    Arg, CallableCreateKind, ClassDecl, Expr, ExprKind, FunctionCallExpr, Ident, Name,
    NamespaceBody, Program, Stmt, StmtKind, TraitAdaptation, UseDecl,
};
use php_rs_parser::source_map::SourceMap;

use crate::check::name_scope::NameScope;
use crate::check::php_code::{Class, Definition, PhpCode, Reference, ReferenceKind};
use crate::check::reference_collector::class_declaration::DeclarationReader;
use crate::check::{calls, input_output, parser};

mod class_declaration;
mod class_names;
mod texts;

pub(crate) fn collect(program: &Program, source_map: &SourceMap) -> PhpCode {
    let mut collector = ReferenceCollector {
        source_map,
        scope: NameScope::new(),
        code: PhpCode::default(),
    };
    let ControlFlow::Continue(()) = collector.visit_program(program);

    collector.code
}

struct ReferenceCollector<'file> {
    source_map: &'file SourceMap,
    scope: NameScope,
    code: PhpCode,
}

type VisitResult = ControlFlow<Infallible>;

impl OwnedVisitor for ReferenceCollector<'_> {
    type Break = Infallible;

    fn visit_stmt(&mut self, statement: &Stmt) -> VisitResult {
        self.scope.observe(statement);

        match &statement.kind {
            StmtKind::Use(imports) => self.import(imports),
            StmtKind::Class(class) => {
                let definition = self.reader(class.name.as_ref()).class(class);
                self.declare(class.name.as_ref(), definition);
            }
            StmtKind::Interface(interface) => {
                let definition = self.reader(Some(&interface.name)).interface(interface);
                self.declare(Some(&interface.name), definition);
            }
            StmtKind::Trait(r#trait) => {
                let definition = Definition {
                    is_trait: true,
                    ..Definition::default()
                };
                self.declare(Some(&r#trait.name), definition);
            }
            StmtKind::Enum(r#enum) => self.declare(Some(&r#enum.name), Definition::default()),
            _ => {}
        }

        match &statement.kind {
            StmtKind::Use(_) => ControlFlow::Continue(()),
            StmtKind::Namespace(namespace) => match &namespace.body {
                NamespaceBody::Braced(block) => self.visit_block(block),
                _ => ControlFlow::Continue(()),
            },
            _ => walk_owned_stmt(self, statement),
        }
    }

    fn visit_expr(&mut self, expression: &Expr) -> VisitResult {
        if let Some(visited) = self.call(expression) {
            return visited;
        }

        match &expression.kind {
            ExprKind::CallableCreate(callable) => return self.callable(&callable.kind),
            ExprKind::Binary(_) | ExprKind::Assign(_) => return self.operation(expression),
            ExprKind::ClassConstAccess(access) => {
                return self.class_member(&access.class, &access.member);
            }
            ExprKind::ShellExec(_) | ExprKind::Include(..) => self.language_construct(expression),
            ExprKind::Variable(name) => self.variable(expression.span, name),
            ExprKind::New(new) => self.date(&new.class, None, &new.args),
            ExprKind::AnonymousClass(class) => self.visit_parents(class)?,
            _ => self.literal(expression),
        }

        walk_owned_expr(self, expression)
    }

    fn visit_name(&mut self, name: &Name) -> VisitResult {
        if let Some(class) = self.scope.class(name) {
            self.add(name.span, ReferenceKind::Class(class));
        }

        ControlFlow::Continue(())
    }

    /// The name of an argument is not the name of a class.
    fn visit_arg(&mut self, argument: &Arg) -> VisitResult {
        argument
            .value()
            .map_or(ControlFlow::Continue(()), |value| self.visit_expr(value))
    }

    /// Its classes are already in the list of the `use` that it adapts.
    fn visit_trait_adaptation(&mut self, _adaptation: &TraitAdaptation) -> VisitResult {
        ControlFlow::Continue(())
    }
}

impl ReferenceCollector<'_> {
    fn reader(&self, name: Option<&Ident>) -> DeclarationReader<'_> {
        DeclarationReader {
            scope: &self.scope,
            source_map: self.source_map,
            class_name: name.and_then(|name| self.scope.qualified_name(name)),
        }
    }

    fn import(&mut self, imports: &UseDecl) {
        for item in &imports.uses {
            self.add(item.span, ReferenceKind::Import(item.name.text.to_string()));
        }
    }

    fn declare(&mut self, name: Option<&Ident>, definition: Definition) {
        let Some((name, complete)) =
            name.and_then(|name| Some((name, self.scope.qualified_name(name)?)))
        else {
            return;
        };

        self.code.classes.push(Class {
            line: parser::line_of(name.span, self.source_map),
            name: complete,
            definition,
        });
    }

    fn visit_parents(&mut self, class: &ClassDecl) -> VisitResult {
        class
            .extends
            .iter()
            .chain(&class.implements)
            .try_for_each(|parent| self.visit_name(parent))
    }

    fn call(&mut self, expression: &Expr) -> Option<VisitResult> {
        match &expression.kind {
            ExprKind::FunctionCall(call) => Some(self.function_call(call)),
            ExprKind::StaticMethodCall(call) => Some(self.static_method_call(call)),
            ExprKind::MethodCall(call) | ExprKind::NullsafeMethodCall(call) => {
                Some(self.method_call(call))
            }
            _ => None,
        }
    }

    fn function_call(&mut self, call: &FunctionCallExpr) -> VisitResult {
        self.function(&call.name, Some(&call.args))?;

        call.args
            .iter()
            .try_for_each(|argument| self.visit_arg(argument))
    }

    fn function(&mut self, function: &Expr, arguments: Option<&[Arg]>) -> VisitResult {
        let ExprKind::Name(name) = &function.kind else {
            return self.visit_expr(function);
        };

        if let Some(kind) = self
            .scope
            .function(name)
            .and_then(|function| calls::function_reference(function, arguments))
        {
            self.add(name.span, kind);
        }

        ControlFlow::Continue(())
    }

    fn callable(&mut self, callable: &CallableCreateKind) -> VisitResult {
        match callable {
            CallableCreateKind::Function(name) => self.function(name, None),
            CallableCreateKind::StaticMethod { class, method } => self.class_member(class, method),
            CallableCreateKind::Method { object, .. }
            | CallableCreateKind::NullsafeMethod { object, .. } => self.visit_expr(object),
            _ => ControlFlow::Continue(()),
        }
    }

    fn language_construct(&mut self, expression: &Expr) {
        if let Some(name) = calls::language_construct(&expression.kind) {
            self.add(expression.span, ReferenceKind::Function(name.to_owned()));
        }
    }

    fn variable(&mut self, span: Span, name: &str) {
        if input_output::is_superglobal(name) {
            self.add(span, ReferenceKind::Superglobal(format!("${name}")));
        }
    }

    fn add(&mut self, span: Span, kind: ReferenceKind) {
        let line = parser::line_of(span, self.source_map);
        self.code.references.push(Reference { line, kind });
    }
}
