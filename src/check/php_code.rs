use std::collections::{HashMap, HashSet};

use crate::check::origin::{self, Origin};
use crate::check::source_file::Layer;

const IDENTIFIER: &str = "Orbel\\Domain\\Identifier";
const VALUE: &str = "Orbel\\Domain\\ValueObject";
const AGGREGATE: &str = "Orbel\\Domain\\AggregateRoot";
pub(crate) const CHANNEL_MESSAGE: &str = "Orbel\\Notifications\\Message";

/// What the rules need to know of a PHP file.
#[derive(Debug, Default)]
pub(crate) struct PhpCode {
    pub(crate) classes: Vec<Class>,
    pub(crate) references: Vec<Reference>,
    pub(crate) syntax_errors: Vec<SyntaxError>,
}

impl PhpCode {
    pub(crate) fn guards(&self) -> impl Iterator<Item = &str> {
        self.references
            .iter()
            .filter_map(|reference| match &reference.kind {
                ReferenceKind::Guard(name) => Some(name.as_str()),
                _ => None,
            })
    }

    pub(crate) fn texts(&self) -> impl Iterator<Item = (u32, &str)> {
        self.references
            .iter()
            .filter_map(|reference| match &reference.kind {
                ReferenceKind::Text(text) => Some((reference.line, text.as_str())),
                _ => None,
            })
    }

    /// The calls of a field that holds this class, with their lines.
    pub(crate) fn calls_of(&self, class: &str) -> impl Iterator<Item = (u32, &FieldCall)> {
        self.references
            .iter()
            .filter_map(move |reference| match &reference.kind {
                ReferenceKind::FieldCall(call) if self.has_field(&call.field, class) => {
                    Some((reference.line, call))
                }
                _ => None,
            })
    }

    fn has_field(&self, field: &str, class: &str) -> bool {
        self.classes
            .iter()
            .flat_map(|declared| &declared.definition.types)
            .any(|named| {
                named.name == class && matches!(&named.role, Role::Field(name) if name == field)
            })
    }
}

#[derive(Debug)]
pub(crate) struct Class {
    pub(crate) line: u32,
    pub(crate) name: String,
    pub(crate) definition: Definition,
}

#[derive(Debug, Default)]
pub(crate) struct Definition {
    pub(crate) parent: Option<String>,
    /// Those that a class implements, or that an interface extends.
    pub(crate) interfaces: Vec<String>,
    pub(crate) has_run_method: bool,
    pub(crate) types: Vec<NamedType>,
    /// The fields that hold a list of objects.
    pub(crate) lists: Vec<String>,
}

/// A class that the type of a field or of a method names.
#[derive(Debug)]
pub(crate) struct NamedType {
    pub(crate) line: u32,
    pub(crate) role: Role,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Role {
    Field(String),
    /// What the method `save` receives first.
    Saved,
    /// What the method `run` returns.
    Returned,
}

#[derive(Debug)]
pub(crate) struct SyntaxError {
    pub(crate) line: u32,
    pub(crate) message: String,
}

#[derive(Debug)]
pub(crate) struct Reference {
    pub(crate) line: u32,
    pub(crate) kind: ReferenceKind,
}

/// Every name is complete, whatever the file imports.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReferenceKind {
    Import(String),
    Class(String),
    /// A static method or a constant.
    ClassMember {
        class: String,
        member: String,
    },
    /// What `->guard(…)` receives.
    Guard(String),
    FieldCall(FieldCall),
    Route(Route),
    Function(String),
    CurrentTime(String),
    Superglobal(String),
    Text(String),
}

/// `$this->database->save('orders', $order)`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct FieldCall {
    pub(crate) field: String,
    pub(crate) method: String,
    pub(crate) first_text: Option<String>,
}

/// `Route::get('/v1/orders', OrderQueries::class)`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub(crate) method: String,
    pub(crate) path: String,
}

pub(crate) struct ClassIndex<'code> {
    by_name: HashMap<&'code str, &'code Class>,
}

impl<'code> ClassIndex<'code> {
    pub(crate) fn new(files: impl Iterator<Item = &'code PhpCode>) -> Self {
        let by_name = files
            .flat_map(|code| &code.classes)
            .map(|class| (class.name.as_str(), class))
            .collect();

        Self { by_name }
    }

    pub(crate) fn is_action(&self, name: &str) -> bool {
        is_in(Layer::Application, name)
            && self
                .by_name
                .get(name)
                .is_some_and(|class| class.definition.has_run_method)
    }

    pub(crate) fn is_identifier(&self, name: &str) -> bool {
        self.descends_from(name, IDENTIFIER)
    }

    pub(crate) fn is_aggregate(&self, name: &str) -> bool {
        self.descends_from(name, AGGREGATE)
    }

    /// What a table keeps: an aggregate, its entities and its values.
    pub(crate) fn is_stored(&self, name: &str) -> bool {
        self.is_entity(name) || self.is_value(name)
    }

    /// An aggregate, or what it holds with its own identifier, like `Line` and `LineId`.
    pub(crate) fn is_entity(&self, name: &str) -> bool {
        let holds_its_identifier =
            is_in(Layer::Domain, name) && !self.is_value(name) && self.has_its_own_identifier(name);

        self.is_aggregate(name) || holds_its_identifier
    }

    fn is_value(&self, name: &str) -> bool {
        self.descends_from(name, VALUE)
    }

    fn has_its_own_identifier(&self, name: &str) -> bool {
        let identifier = format!("{}Id", short_name(name));

        self.by_name.get(name).is_some_and(|class| {
            class.definition.types.iter().any(|named| {
                matches!(named.role, Role::Field(_))
                    && short_name(&named.name) == identifier
                    && self.is_identifier(&named.name)
            })
        })
    }

    /// A provider of webhooks that signs in its own way.
    pub(crate) fn is_webhook_signature(&self, name: &str) -> bool {
        self.descends_from(name, "\\WebhookSignature")
    }

    pub(crate) fn is_guard(&self, name: &str) -> bool {
        is_in(Layer::Application, name) && self.descends_from(name, "\\Security\\Guard")
    }

    /// The message of a channel that the project adds, like `WhatsappMessage`.
    pub(crate) fn is_channel_message(&self, name: &str) -> bool {
        let is_among_the_messages = matches!(
            Origin::of(name),
            Origin::Project { domain, layer: Some(layer) }
                if origin::holds_channel_messages(domain, layer)
        );

        is_among_the_messages && self.descends_from(name, CHANNEL_MESSAGE)
    }

    pub(crate) fn descends_from(&self, name: &str, end_of_name: &str) -> bool {
        let mut pending = vec![name];
        // Two classes that extend each other would never end.
        let mut visited = HashSet::new();

        while let Some(name) = pending.pop() {
            if name.starts_with("Orbel\\") && name.ends_with(end_of_name) {
                return true;
            }

            if visited.insert(name) {
                pending.extend(self.parents(name));
            }
        }

        false
    }

    fn parents(&self, name: &str) -> impl Iterator<Item = &'code str> {
        self.by_name.get(name).into_iter().flat_map(|class| {
            let Definition {
                parent, interfaces, ..
            } = &class.definition;

            parent.iter().chain(interfaces).map(String::as_str)
        })
    }
}

pub(crate) fn short_name(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}

fn is_in(expected: Layer, name: &str) -> bool {
    matches!(Origin::of(name), Origin::Project { layer: Some(layer), .. } if layer == expected)
}
