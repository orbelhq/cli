use php_ast::Visibility;
use php_ast::owned::{ClassDecl, ClassMemberKind};

use crate::check::name_scope::NameScope;

pub(crate) fn parent(class: &ClassDecl, scope: &NameScope) -> Option<String> {
    class.extends.as_ref().and_then(|name| scope.class(name))
}

pub(crate) fn interfaces(class: &ClassDecl, scope: &NameScope) -> Vec<String> {
    class
        .implements
        .iter()
        .filter_map(|name| scope.class(name))
        .collect()
}

pub(crate) fn has_run_method(class: &ClassDecl) -> bool {
    class.body.members.iter().any(|member| {
        matches!(&member.kind, ClassMemberKind::Method(method)
            if method.name.as_str() == Some("run")
                && matches!(method.modifiers.visibility, None | Some(Visibility::Public)))
    })
}
