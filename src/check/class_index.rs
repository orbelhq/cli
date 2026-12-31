use std::collections::{HashMap, HashSet};

use crate::check::origin::Origin;
use crate::check::php_code::{Class, Definition, PhpCode, Role, short_name};
use crate::check::source_file::Layer;

const IDENTIFIER: &str = "Orbel\\Domain\\Identifier";
const VALUE: &str = "Orbel\\Domain\\ValueObject";
const AGGREGATE: &str = "Orbel\\Domain\\AggregateRoot";
pub(crate) const CHANNEL_MESSAGE: &str = "Orbel\\Notifications\\Message";

/// The parents of what the business refuses.
const REFUSALS: [&str; 3] = [
    "Orbel\\Domain\\Error\\Invalid",
    "Orbel\\Domain\\Error\\Conflict",
    "Orbel\\Domain\\Error\\Missing",
];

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

    /// What the business refuses.
    pub(crate) fn is_refusal(&self, name: &str) -> bool {
        REFUSALS
            .iter()
            .any(|parent| self.descends_from(name, parent))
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

    /// What recognizes who calls, in the way of the project.
    pub(crate) fn is_callers(&self, name: &str) -> bool {
        self.descends_from(name, "\\Http\\Server\\Callers")
    }

    pub(crate) fn is_guard(&self, name: &str) -> bool {
        is_in(Layer::Application, name) && self.descends_from(name, "\\Security\\Guard")
    }

    /// The message of a channel that the project adds, like `WhatsappMessage`.
    pub(crate) fn is_channel_message(&self, name: &str) -> bool {
        is_among_the_channel_messages(name) && self.descends_from(name, CHANNEL_MESSAGE)
    }

    pub(crate) fn is_misplaced_channel_message(&self, name: &str) -> bool {
        !is_among_the_channel_messages(name) && self.descends_from(name, CHANNEL_MESSAGE)
    }

    /// A misplaced message can too: the answer is then about its place.
    pub(crate) fn can_name_the_channel_messages(&self, class: &str) -> bool {
        is_among_the_channel_messages(class) || self.descends_from(class, CHANNEL_MESSAGE)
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

fn is_in(expected: Layer, name: &str) -> bool {
    matches!(Origin::of(name), Origin::Project { layer: Some(layer), .. } if layer == expected)
}

fn is_among_the_channel_messages(name: &str) -> bool {
    matches!(
        Origin::of(name),
        Origin::Project {
            domain: "Notifications",
            ..
        }
    ) && is_in(Layer::Application, name)
}
