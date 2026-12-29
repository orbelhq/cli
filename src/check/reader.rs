use std::convert::Infallible;
use std::ops::ControlFlow;

use php_ast::Span;
use php_ast::owned::visitor::{OwnedVisitor, walk_owned_expr, walk_owned_stmt};
use php_ast::owned::{
    Arg, CallableCreateKind, ClassDecl, ClassMemberKind, Expr, ExprKind, Ident, Name,
    NamespaceBody, NewExpr, Stmt, StmtKind, TraitAdaptation,
};
use php_ast::resolve::{NameContext, NameResolver, ResolvedName};
use php_ast::{Visibility, owned::UseDecl};
use php_rs_parser::source_map::SourceMap;

use crate::check::code::{Class, Code, Mention, SyntaxError, What};
use crate::check::{text, time};

pub(crate) fn read(source: &str) -> Code {
    let file = php_rs_parser::parse(source);
    let mut reader = Reader {
        lines: &file.source_map,
        names: NameResolver::new(),
        code: Code::default(),
    };

    for error in &file.errors {
        let line = reader.line(error.span());
        let text = error.to_string();
        reader.code.errors.push(SyntaxError { line, text });
    }

    let ControlFlow::Continue(()) = reader.visit_program(&file.program);

    reader.code
}

struct Reader<'file> {
    lines: &'file SourceMap,
    names: NameResolver,
    code: Code,
}

type Next = ControlFlow<Infallible>;

impl OwnedVisitor for Reader<'_> {
    type Break = Infallible;

    fn visit_stmt(&mut self, statement: &Stmt) -> Next {
        self.names.observe_owned_stmt(statement);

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

    fn visit_expr(&mut self, expression: &Expr) -> Next {
        match &expression.kind {
            ExprKind::FunctionCall(call) => {
                self.call(&call.name)?;
                return call.args.iter().try_for_each(|arg| self.visit_arg(arg));
            }
            ExprKind::CallableCreate(callable) => {
                if let CallableCreateKind::Function(name) = &callable.kind {
                    return self.call(name);
                }
            }
            ExprKind::StaticMethodCall(call) => {
                self.static_call(&call.class, &call.method)?;
                return call.args.iter().try_for_each(|arg| self.visit_arg(arg));
            }
            ExprKind::ShellExec(_) => {
                self.note(expression.span, What::Function("shell_exec".to_owned()));
            }
            ExprKind::New(new) => self.create(new),
            ExprKind::AnonymousClass(class) => self.parents(class)?,
            _ => self.text(expression),
        }

        walk_owned_expr(self, expression)
    }

    fn visit_name(&mut self, name: &Name) -> Next {
        if let Some(class) = self.class(name) {
            self.note(name.span, What::Class(class));
        }

        ControlFlow::Continue(())
    }

    /// The name of an argument is not the name of a class.
    fn visit_arg(&mut self, argument: &Arg) -> Next {
        argument
            .value()
            .map_or(ControlFlow::Continue(()), |value| self.visit_expr(value))
    }

    /// Its classes are already in the list of the `use` that it adapts.
    fn visit_trait_adaptation(&mut self, _adaptation: &TraitAdaptation) -> Next {
        ControlFlow::Continue(())
    }
}

impl Reader<'_> {
    fn import(&mut self, imports: &UseDecl) {
        for item in &imports.uses {
            self.note(item.span, What::Import(item.name.text.to_string()));
        }
    }

    fn declare(&mut self, name: Option<&Ident>, class: Option<&ClassDecl>) {
        let Some((name, short)) = name.and_then(|name| Some((name, name.as_str()?))) else {
            return;
        };
        let parent = class.and_then(|class| self.class(class.extends.as_ref()?));

        self.code.classes.push(Class {
            line: self.line(name.span),
            name: self
                .names
                .namespace()
                .map_or(short.to_owned(), |namespace| {
                    format!("{namespace}\\{short}")
                }),
            parent,
            has_run: class.is_some_and(has_run),
        });
    }

    fn parents(&mut self, class: &ClassDecl) -> Next {
        class
            .extends
            .iter()
            .chain(&class.implements)
            .try_for_each(|parent| self.visit_name(parent))
    }

    fn call(&mut self, function: &Expr) -> Next {
        let ExprKind::Name(name) = &function.kind else {
            return self.visit_expr(function);
        };

        match self.names.resolve_owned_name(name, NameContext::Function) {
            ResolvedName::Fqn(function)
            | ResolvedName::Fallback {
                global: function, ..
            } => {
                self.note(name.span, What::Function(function));
            }
            _ => {}
        }

        ControlFlow::Continue(())
    }

    fn static_call(&mut self, class: &Expr, method: &Expr) -> Next {
        let (ExprKind::Name(name), ExprKind::Identifier(method)) = (&class.kind, &method.kind)
        else {
            self.visit_expr(class)?;
            return self.visit_expr(method);
        };

        if let Some(class) = self.class(name) {
            let method = method.to_string();
            self.note(name.span, What::StaticCall { class, method });
        }

        ControlFlow::Continue(())
    }

    fn create(&mut self, new: &NewExpr) {
        let ExprKind::Name(name) = &new.class.kind else {
            return;
        };

        if let Some(class) = self.class(name)
            && time::is_current(&class, &new.args)
        {
            self.note(name.span, What::CurrentTime(class));
        }
    }

    fn text(&mut self, expression: &Expr) {
        let Some(text) = text::written(&expression.kind) else {
            return;
        };

        self.note(
            expression.span,
            text::class_in(&text).map_or(What::Text(text), What::Class),
        );
    }

    /// `self`, `static` and `parent` name a class that the file already names.
    fn class(&self, name: &Name) -> Option<String> {
        match self.names.resolve_owned_name(name, NameContext::Class) {
            ResolvedName::Fqn(class) => Some(class),
            _ => None,
        }
    }

    fn note(&mut self, span: Span, what: What) {
        let line = self.line(span);
        self.code.mentions.push(Mention { line, what });
    }

    fn line(&self, span: Span) -> u32 {
        self.lines.offset_to_line_col(span.start).to_one_based().0
    }
}

fn has_run(class: &ClassDecl) -> bool {
    class.body.members.iter().any(|member| {
        matches!(&member.kind, ClassMemberKind::Method(method)
            if method.name.as_str() == Some("run")
                && matches!(method.modifiers.visibility, None | Some(Visibility::Public)))
    })
}
