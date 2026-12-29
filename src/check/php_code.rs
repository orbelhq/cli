use std::collections::{HashMap, HashSet};

use crate::check::origin::Origin;
use crate::check::source_file::Layer;

const IDENTIFIER: &str = "Orbel\\Domain\\Identifier";
const AGGREGATE: &str = "Orbel\\Domain\\AggregateRoot";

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
    Function(String),
    CurrentTime(String),
    Superglobal(String),
    Text(String),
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
        is_in_the_application(name)
            && self
                .by_name
                .get(name)
                .is_some_and(|class| class.definition.has_run_method)
    }

    pub(crate) fn is_identifier(&self, name: &str) -> bool {
        self.extends(name, IDENTIFIER)
    }

    pub(crate) fn is_aggregate(&self, name: &str) -> bool {
        self.extends(name, AGGREGATE)
    }

    /// A provider of webhooks that signs in its own way.
    pub(crate) fn is_webhook_signature(&self, name: &str) -> bool {
        self.descends_from(name, "\\WebhookSignature")
    }

    pub(crate) fn is_guard(&self, name: &str) -> bool {
        is_in_the_application(name) && self.descends_from(name, "\\Security\\Guard")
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

    fn extends(&self, name: &str, parent: &str) -> bool {
        self.by_name
            .get(name)
            .is_some_and(|class| class.definition.parent.as_deref() == Some(parent))
    }
}

fn is_in_the_application(name: &str) -> bool {
    matches!(
        Origin::of(name),
        Origin::Project {
            layer: Some(Layer::Application),
            ..
        }
    )
}
