use std::convert::Infallible;
use std::ops::ControlFlow;

use php_ast::Span;
use php_ast::owned::visitor::{OwnedVisitor, walk_owned_expr, walk_owned_stmt};
use php_ast::owned::{
    Arg, CallableCreateKind, ClassDecl, Expr, ExprKind, Ident, Name, NamespaceBody, Program, Stmt,
    StmtKind, TraitAdaptation, UseDecl,
};
use php_rs_parser::source_map::SourceMap;

use crate::check::name_scope::NameScope;
use crate::check::php_code::{Class, PhpCode, Reference, ReferenceKind};
use crate::check::{calls, class_declaration, input_output, literals, parser};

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
            StmtKind::Class(class) => self.declare(class.name.as_ref(), Some(class)),
            StmtKind::Interface(interface) => self.declare(Some(&interface.name), None),
            StmtKind::Trait(r#trait) => self.declare(Some(&r#trait.name), None),
            StmtKind::Enum(r#enum) => self.declare(Some(&r#enum.name), None),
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
        match &expression.kind {
            ExprKind::FunctionCall(call) => {
                self.function(&call.name, Some(&call.args))?;
                return call.args.iter().try_for_each(|arg| self.visit_arg(arg));
            }
            ExprKind::CallableCreate(callable) => return self.callable(&callable.kind),
            ExprKind::ClassConstAccess(access) => {
                return self.class_member(&access.class, &access.member);
            }
            ExprKind::StaticMethodCall(call) => {
                self.date(&call.class, Some(&call.method), &call.args);
                self.class_member(&call.class, &call.method)?;
                return call.args.iter().try_for_each(|arg| self.visit_arg(arg));
            }
            ExprKind::ShellExec(_) => self.php_function(expression.span, "shell_exec"),
            ExprKind::Include(..) => self.php_function(expression.span, "include"),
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
    fn import(&mut self, imports: &UseDecl) {
        for item in &imports.uses {
            self.add(item.span, ReferenceKind::Import(item.name.text.to_string()));
        }
    }

    fn declare(&mut self, name: Option<&Ident>, class: Option<&ClassDecl>) {
        let Some((name, complete)) =
            name.and_then(|name| Some((name, self.scope.qualified_name(name)?)))
        else {
            return;
        };

        self.code.classes.push(Class {
            line: parser::line_of(name.span, self.source_map),
            name: complete,
            parent: class.and_then(|class| class_declaration::parent(class, &self.scope)),
            interfaces: class.map_or_else(Vec::new, |class| {
                class_declaration::interfaces(class, &self.scope)
            }),
            has_run_method: class.is_some_and(class_declaration::has_run_method),
        });
    }

    fn visit_parents(&mut self, class: &ClassDecl) -> VisitResult {
        class
            .extends
            .iter()
            .chain(&class.implements)
            .try_for_each(|parent| self.visit_name(parent))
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

    fn php_function(&mut self, span: Span, name: &str) {
        self.add(span, ReferenceKind::Function(name.to_owned()));
    }

    fn variable(&mut self, span: Span, name: &str) {
        if input_output::is_superglobal(name) {
            self.add(span, ReferenceKind::Superglobal(format!("${name}")));
        }
    }

    fn class_member(&mut self, class: &Expr, member: &Expr) -> VisitResult {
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

    fn date(&mut self, class: &Expr, method: Option<&Expr>, arguments: &[Arg]) {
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

    fn literal(&mut self, expression: &Expr) {
        let Some(text) = literals::text_of(&expression.kind) else {
            return;
        };

        self.add(
            expression.span,
            literals::class_name_in(&text).map_or(ReferenceKind::Text(text), ReferenceKind::Class),
        );
    }

    fn add(&mut self, span: Span, kind: ReferenceKind) {
        let line = parser::line_of(span, self.source_map);
        self.code.references.push(Reference { line, kind });
    }
}
