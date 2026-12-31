use crate::check::class_index::ClassIndex;
use crate::check::origin::Origin;
use crate::check::php_code::{Class, NamedType, Role, short_name};
use crate::check::source_file::SourceFile;
use crate::check::violation::Violation;

const VIEW: &str = "Orbel\\Application\\View";

/// Where an entity goes: never in another one, nor out of an action.
pub(crate) fn check(
    file: &SourceFile,
    class: &Class,
    classes: &ClassIndex<'_>,
) -> Vec<(u32, Violation)> {
    let rules = EntityRules { class, classes };

    class
        .definition
        .types
        .iter()
        .filter(|named| is_in_domain(&named.name, &file.domain))
        .filter_map(|named| Some((named.line, rules.check(named)?)))
        .collect()
}

/// Rule S4 answers for the class of another domain.
fn is_in_domain(name: &str, expected: &str) -> bool {
    matches!(Origin::of(name), Origin::Project { domain, .. } if domain == expected)
}

struct EntityRules<'check> {
    class: &'check Class,
    classes: &'check ClassIndex<'check>,
}

impl EntityRules<'_> {
    fn check(&self, NamedType { role, name, .. }: &NamedType) -> Option<Violation> {
        let is_aggregate = self.classes.is_aggregate(name);

        match role {
            Role::Field(_) if self.classes.is_stored(&self.class.name) => {
                is_aggregate.then(|| held_aggregate(name))
            }
            Role::Field(_) if self.classes.descends_from(&self.class.name, VIEW) => {
                self.classes.is_entity(name).then(|| sent_entity(name))
            }
            Role::Saved if self.class.name.ends_with("Repository") => {
                (!is_aggregate).then(|| saved_without_its_aggregate(name))
            }
            Role::Returned if self.classes.is_action(&self.class.name) => {
                self.classes.is_entity(name).then(|| returned_entity(name))
            }
            Role::Field(_) | Role::Saved | Role::Returned => None,
        }
    }
}

fn held_aggregate(name: &str) -> Violation {
    Violation::new(
        "C6",
        format!("another aggregate is held by its identifier, not as {name}"),
        format!("Hold {} {}Id", article(short_name(name)), short_name(name)),
    )
}

fn saved_without_its_aggregate(name: &str) -> Violation {
    Violation::new(
        "C6",
        format!("a repository saves an aggregate, and {name} is not one"),
        "Save the aggregate that holds it",
    )
}

fn sent_entity(name: &str) -> Violation {
    Violation::new(
        "C12",
        format!("a view does not send an entity, {name}"),
        "Show the fields that the client needs",
    )
}

fn returned_entity(name: &str) -> Violation {
    Violation::new(
        "C12",
        format!("an action does not return an entity, {name}"),
        format!("Return a view, like {}View", short_name(name)),
    )
}

fn article(name: &str) -> &'static str {
    if name.starts_with(['A', 'E', 'I', 'O']) {
        return "an";
    }

    "a"
}
