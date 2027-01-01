use php_ast::BuiltinType;
use php_ast::owned::{ClassDecl, ClassMemberKind, EnumDecl, MethodDecl, TypeHint, TypeHintKind};

use crate::check::php_code::{FunctionRole, short_name};

/// The class whose methods are read.
#[derive(Default)]
pub(super) struct ClassContext {
    name: Option<String>,
    has_one_method: bool,
}

impl ClassContext {
    pub(super) fn of(class: &ClassDecl) -> Self {
        let methods = class
            .body
            .members
            .iter()
            .filter(|member| matches!(member.kind, ClassMemberKind::Method(_)));

        Self {
            name: class.name.as_ref().map(ToString::to_string),
            has_one_method: methods.count() == 1,
        }
    }

    pub(super) fn of_enum(r#enum: &EnumDecl) -> Self {
        Self {
            name: Some(r#enum.name.to_string()),
            has_one_method: false,
        }
    }

    pub(super) fn role(&self, method: &MethodDecl) -> FunctionRole {
        let is_constructor = method.name.to_string().eq_ignore_ascii_case("__construct");
        let has_an_empty_body = method
            .body
            .as_ref()
            .is_some_and(|body| body.stmts.is_empty());

        if is_constructor && has_an_empty_body && self.has_one_method {
            return FunctionRole::CarriesData;
        }
        if is_constructor || (method.modifiers.is_static && self.is_returned_by(method)) {
            return FunctionRole::CreatesObject;
        }

        FunctionRole::Other
    }

    fn is_returned_by(&self, method: &MethodDecl) -> bool {
        method
            .return_type
            .as_ref()
            .is_some_and(|returned| self.is_named_by(returned))
    }

    fn is_named_by(&self, hint: &TypeHint) -> bool {
        match &hint.kind {
            TypeHintKind::Keyword(BuiltinType::Self_ | BuiltinType::Static, _) => true,
            TypeHintKind::Named(name) => self
                .name
                .as_ref()
                .is_some_and(|own| short_name(&name.text).eq_ignore_ascii_case(own)),
            TypeHintKind::Nullable(hint) => self.is_named_by(hint),
            _ => false,
        }
    }
}
