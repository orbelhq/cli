use php_ast::owned::{
    Arg, Attribute, ClassDecl, ClassMember, ClassMemberKind, InterfaceDecl, MethodDecl, Name,
    Param, TypeHint, TypeHintKind,
};
use php_ast::{BuiltinType, Visibility};
use php_rs_parser::source_map::SourceMap;

use crate::check::name_scope::NameScope;
use crate::check::php_code::{Definition, NamedType, Role};
use crate::check::{calls, literals, parser};

const LIST_OF: &str = "Orbel\\Domain\\ListOf";

/// Reads what a class or an interface says about itself, before the code of its methods.
pub(crate) struct DeclarationReader<'file> {
    pub(crate) scope: &'file NameScope,
    pub(crate) source_map: &'file SourceMap,
    /// What `self` means.
    pub(crate) class_name: Option<String>,
}

impl DeclarationReader<'_> {
    pub(crate) fn class(&self, class: &ClassDecl) -> Definition {
        Definition {
            parent: class
                .extends
                .as_ref()
                .and_then(|name| self.scope.class(name)),
            interfaces: self.complete_names(&class.implements),
            is_abstract: class.modifiers.is_abstract,
            is_trait: false,
            has_run_method: methods(&class.body.members).any(|method| is_public(method, "run")),
            types: self.types(&class.body.members),
            lists: self.lists(&class.body.members),
            message: message(&class.body.members),
        }
    }

    pub(crate) fn interface(&self, interface: &InterfaceDecl) -> Definition {
        Definition {
            interfaces: self.complete_names(&interface.extends),
            types: self.types(&interface.body.members),
            ..Definition::default()
        }
    }

    fn complete_names(&self, names: &[Name]) -> Vec<String> {
        names
            .iter()
            .filter_map(|name| self.scope.class(name))
            .collect()
    }

    fn types(&self, members: &[ClassMember]) -> Vec<NamedType> {
        written_types(members)
            .flat_map(|written| self.named_types(&written))
            .collect()
    }

    fn lists(&self, members: &[ClassMember]) -> Vec<String> {
        written_types(members)
            .filter(|written| {
                written
                    .attributes
                    .iter()
                    .any(|attribute| self.listed_class(attribute).is_some())
            })
            .filter_map(|written| match written.role {
                Role::Field(name) => Some(name),
                Role::Saved | Role::Returned => None,
            })
            .collect()
    }

    fn named_types(&self, written: &WrittenType<'_>) -> Vec<NamedType> {
        let listed = written
            .attributes
            .iter()
            .filter_map(|attribute| self.listed_class(attribute))
            .map(|name| (self.class_named(name), name.span));

        written
            .hint
            .into_iter()
            .flat_map(parts)
            .map(|hint| (self.class_of(hint), hint.span))
            .chain(listed)
            .filter_map(|(name, span)| {
                Some(NamedType {
                    line: parser::line_of(span, self.source_map),
                    role: written.role.clone(),
                    name: name?,
                })
            })
            .collect()
    }

    fn class_of(&self, hint: &TypeHint) -> Option<String> {
        match &hint.kind {
            TypeHintKind::Named(name) => self.class_named(name),
            TypeHintKind::Keyword(BuiltinType::Self_, _) => self.class_name.clone(),
            _ => None,
        }
    }

    fn class_named(&self, name: &Name) -> Option<String> {
        if self.scope.is_current_class(name) {
            return self.class_name.clone();
        }

        self.scope.class(name)
    }

    fn listed_class<'code>(&self, attribute: &'code Attribute) -> Option<&'code Name> {
        let is_list = self.scope.class(&attribute.name).as_deref() == Some(LIST_OF);

        is_list
            .then(|| attribute.args.first().and_then(Arg::value))
            .flatten()
            .and_then(calls::named_class)
    }
}

/// A type, with the attributes that can say what its list holds.
struct WrittenType<'code> {
    role: Role,
    hint: Option<&'code TypeHint>,
    attributes: &'code [Attribute],
}

impl<'code> WrittenType<'code> {
    fn of_parameter(role: Role, parameter: &'code Param) -> Self {
        Self {
            role,
            hint: parameter.type_hint.as_ref(),
            attributes: &parameter.attributes,
        }
    }
}

fn written_types(members: &[ClassMember]) -> impl Iterator<Item = WrittenType<'_>> {
    properties(members).chain(methods(members).flat_map(types_of_method))
}

fn properties(members: &[ClassMember]) -> impl Iterator<Item = WrittenType<'_>> {
    members.iter().filter_map(|member| match &member.kind {
        ClassMemberKind::Property(property) => Some(WrittenType {
            role: Role::Field(property.name.to_string()),
            hint: property.type_hint.as_ref(),
            attributes: &property.attributes,
        }),
        _ => None,
    })
}

fn message(members: &[ClassMember]) -> Option<String> {
    members.iter().find_map(|member| match &member.kind {
        ClassMemberKind::Property(property) if property.name.as_str() == Some("message") => {
            let pieces = literals::pieces_of(property.default.as_ref()?);
            let text = literals::text_of_pieces(&pieces);

            (!text.contains(literals::UNKNOWN)).then_some(text)
        }
        _ => None,
    })
}

fn types_of_method(method: &MethodDecl) -> Vec<WrittenType<'_>> {
    let fields = method
        .params
        .iter()
        .filter(|parameter| is_promoted(parameter))
        .map(|field| WrittenType::of_parameter(Role::Field(field.name.to_string()), field));
    let saved = method
        .params
        .first()
        .filter(|_| is_public(method, "save"))
        .map(|parameter| WrittenType::of_parameter(Role::Saved, parameter));
    let returned = is_public(method, "run").then_some(WrittenType {
        role: Role::Returned,
        hint: method.return_type.as_ref(),
        attributes: &method.attributes,
    });

    fields.chain(saved).chain(returned).collect()
}

fn methods(members: &[ClassMember]) -> impl Iterator<Item = &MethodDecl> {
    members.iter().filter_map(|member| match &member.kind {
        ClassMemberKind::Method(method) => Some(method),
        _ => None,
    })
}

fn is_public(method: &MethodDecl, name: &str) -> bool {
    method
        .name
        .as_str()
        .is_some_and(|written| written.eq_ignore_ascii_case(name))
        && matches!(method.modifiers.visibility, None | Some(Visibility::Public))
}

fn is_promoted(parameter: &Param) -> bool {
    let modifiers = &parameter.modifiers;

    modifiers.visibility.is_some()
        || modifiers.set_visibility.is_some()
        || modifiers.is_readonly
        || modifiers.is_final
}

/// `?Order` and `Order|Invoice` name each class by itself.
fn parts(hint: &TypeHint) -> Vec<&TypeHint> {
    match &hint.kind {
        TypeHintKind::Nullable(hint) => parts(hint),
        TypeHintKind::Union(hints) | TypeHintKind::Intersection(hints) => {
            hints.iter().flat_map(parts).collect()
        }
        _ => vec![hint],
    }
}
