use php_ast::owned::{Ident, Name, Stmt};
use php_ast::resolve::{NameContext, NameResolver, ResolvedName, SpecialClass};

/// Completes a name with the namespace and the imports that the file has declared so far.
pub(crate) struct NameScope {
    resolver: NameResolver,
}

impl NameScope {
    pub(crate) fn new() -> Self {
        Self {
            resolver: NameResolver::new(),
        }
    }

    pub(crate) fn observe(&mut self, statement: &Stmt) {
        self.resolver.observe_owned_stmt(statement);
    }

    pub(crate) fn qualified_name(&self, name: &Ident) -> Option<String> {
        let name = name.as_str()?;

        Some(
            self.resolver
                .namespace()
                .map_or(name.to_owned(), |namespace| format!("{namespace}\\{name}")),
        )
    }

    /// `self`, `static` and `parent` name a class that the file already names.
    pub(crate) fn class(&self, name: &Name) -> Option<String> {
        match self.resolver.resolve_owned_name(name, NameContext::Class) {
            ResolvedName::Fqn(class) => Some(class),
            _ => None,
        }
    }

    pub(crate) fn is_current_class(&self, name: &Name) -> bool {
        matches!(
            self.resolver.resolve_owned_name(name, NameContext::Class),
            ResolvedName::Special(SpecialClass::Self_ | SpecialClass::Static)
        )
    }

    pub(crate) fn function(&self, name: &Name) -> Option<String> {
        match self
            .resolver
            .resolve_owned_name(name, NameContext::Function)
        {
            ResolvedName::Fqn(function)
            | ResolvedName::Fallback {
                global: function, ..
            } => Some(function),
            _ => None,
        }
    }
}
