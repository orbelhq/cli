use php_ast::Visibility;
use php_ast::owned::{ClassDecl, ClassMemberKind, InterfaceDecl, Name};

use crate::check::name_scope::NameScope;
use crate::check::php_code::Definition;

pub(crate) fn of_class(class: &ClassDecl, scope: &NameScope) -> Definition {
    Definition {
        parent: class.extends.as_ref().and_then(|name| scope.class(name)),
        interfaces: complete_names(&class.implements, scope),
        has_run_method: has_run_method(class),
    }
}

pub(crate) fn of_interface(interface: &InterfaceDecl, scope: &NameScope) -> Definition {
    Definition {
        interfaces: complete_names(&interface.extends, scope),
        ..Definition::default()
    }
}

fn complete_names(names: &[Name], scope: &NameScope) -> Vec<String> {
    names.iter().filter_map(|name| scope.class(name)).collect()
}

fn has_run_method(class: &ClassDecl) -> bool {
    class.body.members.iter().any(|member| {
        matches!(&member.kind, ClassMemberKind::Method(method)
            if method.name.as_str() == Some("run")
                && matches!(method.modifiers.visibility, None | Some(Visibility::Public)))
    })
}
