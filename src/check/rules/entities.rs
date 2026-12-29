use crate::check::origin::Origin;
use crate::check::php_code::{Class, ClassIndex, NamedType, Role};
use crate::check::source_file::{Layer, SourceFile};
use crate::check::violation::Violation;

const VIEW: &str = "Orbel\\Application\\View";

/// Where an entity goes: never in another one, nor out of an action.
pub(crate) fn check(
    file: &SourceFile,
    class: &Class,
    classes: &ClassIndex<'_>,
) -> Vec<(u32, Violation)> {
    let holder = Holder {
        file,
        class,
        classes,
    };

    class
        .definition
        .types
        .iter()
        .filter(|named| is_in_domain(&named.name, &file.domain))
        .filter_map(|named| Some((named.line, holder.check(named)?)))
        .collect()
}

/// Rule S4 answers for the class of another domain.
fn is_in_domain(name: &str, expected: &str) -> bool {
    matches!(Origin::of(name), Origin::Project { domain, .. } if domain == expected)
}

struct Holder<'check> {
    file: &'check SourceFile,
    class: &'check Class,
    classes: &'check ClassIndex<'check>,
}

impl Holder<'_> {
    fn check(&self, NamedType { role, name, .. }: &NamedType) -> Option<Violation> {
        let is_aggregate = self.classes.is_aggregate(name);

        match role {
            Role::Field(_) if self.file.layer == Layer::Domain => {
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
        format!("Hold {} {}Id", article(short(name)), short(name)),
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
        format!("Return a view, like {}View", short(name)),
    )
}

fn short(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}

fn article(name: &str) -> &'static str {
    if name.starts_with(['A', 'E', 'I', 'O']) {
        return "an";
    }

    "a"
}
