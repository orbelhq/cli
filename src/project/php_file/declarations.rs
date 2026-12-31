use php_ast::UseKind;
use php_ast::owned::{ClassBody, ClassMember, ClassMemberKind, Program, Stmt, StmtKind};
use php_ast::owned::{Ident, MethodDecl, Param, TypeHintKind, UseItem};

use crate::check::name_scope::NameScope;
use crate::check::php_code::short_name;

/// What the first level of a file names, in the order of the file.
#[derive(Default)]
pub(super) struct Declarations {
    pub(super) classes: Vec<DeclaredClass>,
    pub(super) imports: Vec<Import>,
}

/// A class, an interface or a trait. Each name is complete.
pub(crate) struct DeclaredClass {
    pub(crate) name: String,
    pub(crate) parent: Option<String>,
    pub(crate) is_abstract: bool,
    pub(crate) traits: Vec<String>,
    pub(crate) methods: Vec<DeclaredMethod>,
    pub(super) closing_brace: usize,
}

pub(crate) struct DeclaredMethod {
    pub(crate) name: String,
    /// The class of each parameter, when its type is one class.
    pub(crate) parameters: Vec<Option<String>>,
}

pub(super) struct Import {
    pub(super) name: String,
    alias: String,
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Declarations {
    pub(super) fn of(program: &Program) -> Self {
        let mut scope = NameScope::new();
        let mut declarations = Self::default();

        for statement in &program.stmts {
            scope.observe(statement);
            declarations.imports.extend(imports(statement));
            declarations.classes.extend(class(statement, &scope));
        }

        declarations
    }

    /// An import gives the short name of a class, and so does its own namespace.
    pub(super) fn sees(&self, class: &str) -> bool {
        let is_imported = self
            .imports
            .iter()
            .any(|import| import.name == class && import.alias == short_name(class));
        let is_beside = self
            .classes
            .first()
            .is_some_and(|first| namespace(&first.name) == namespace(class));

        is_imported || (is_beside && !self.imports_the_name(short_name(class)))
    }

    fn imports_the_name(&self, short_name: &str) -> bool {
        self.imports
            .iter()
            .any(|import| import.alias.eq_ignore_ascii_case(short_name))
    }

    pub(super) fn short_names(&self) -> impl Iterator<Item = &str> {
        let imports = self.imports.iter().map(|import| import.alias.as_str());
        let classes = self.classes.iter().map(|class| short_name(&class.name));

        imports.chain(classes)
    }
}

impl DeclaredClass {
    pub(crate) fn method(&self, name: &str) -> Option<&DeclaredMethod> {
        self.methods
            .iter()
            .find(|method| method.name.eq_ignore_ascii_case(name))
    }

    pub(crate) fn short_name(&self) -> &str {
        short_name(&self.name)
    }
}

fn namespace(class: &str) -> &str {
    class
        .rsplit_once('\\')
        .map_or("", |(namespace, _)| namespace)
}

fn imports(statement: &Stmt) -> Vec<Import> {
    let declaration = match &statement.kind {
        StmtKind::Use(declaration) if declaration.kind == UseKind::Normal => declaration,
        _ => return Vec::new(),
    };
    let of_item = |item: &UseItem| Import {
        name: item.name.text.to_string(),
        alias: item.alias.as_ref().map_or_else(
            || short_name(&item.name.text).to_owned(),
            ToString::to_string,
        ),
        start: offset(statement.span.start),
        end: offset(statement.span.end),
    };

    declaration.uses.iter().map(of_item).collect()
}

fn class(statement: &Stmt, scope: &NameScope) -> Option<DeclaredClass> {
    match &statement.kind {
        StmtKind::Class(class) => Some(DeclaredClass {
            parent: class.extends.as_ref().and_then(|name| scope.class(name)),
            is_abstract: class.modifiers.is_abstract,
            ..declared(class.name.as_ref()?, &class.body, scope)?
        }),
        StmtKind::Interface(interface) => declared(&interface.name, &interface.body, scope),
        StmtKind::Trait(r#trait) => declared(&r#trait.name, &r#trait.body, scope),
        _ => None,
    }
}

fn declared(name: &Ident, body: &ClassBody, scope: &NameScope) -> Option<DeclaredClass> {
    Some(DeclaredClass {
        name: scope.qualified_name(name)?,
        parent: None,
        is_abstract: false,
        traits: traits(&body.members, scope),
        methods: methods(&body.members, scope),
        closing_brace: offset(body.span.end).saturating_sub(1),
    })
}

fn traits(members: &[ClassMember], scope: &NameScope) -> Vec<String> {
    members
        .iter()
        .filter_map(|member| match &member.kind {
            ClassMemberKind::TraitUse(used) => Some(&used.traits),
            _ => None,
        })
        .flatten()
        .filter_map(|name| scope.class(name))
        .collect()
}

fn methods(members: &[ClassMember], scope: &NameScope) -> Vec<DeclaredMethod> {
    let of_method = |method: &MethodDecl| DeclaredMethod {
        name: method.name.to_string(),
        parameters: method
            .params
            .iter()
            .map(|parameter| class_of(parameter, scope))
            .collect(),
    };

    members
        .iter()
        .filter_map(|member| match &member.kind {
            ClassMemberKind::Method(method) => Some(of_method(method)),
            _ => None,
        })
        .collect()
}

fn class_of(parameter: &Param, scope: &NameScope) -> Option<String> {
    match &parameter.type_hint.as_ref()?.kind {
        TypeHintKind::Named(name) => scope.class(name),
        _ => None,
    }
}

fn offset(position: u32) -> usize {
    usize::try_from(position).unwrap_or(usize::MAX)
}
