use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::aggregate;
use super::changes::Changes;
use super::domain_files::DomainFiles;
use super::forbidden_names::refuse_an_empty_word;
use super::taken_names;
use super::words::{self, Words};
use crate::check::php_code::short_name;
use crate::failure::Failure;
use crate::project::Project;

/// Everything that the new file names.
struct NewEvent<'domain> {
    name: &'domain str,
    domain: &'domain str,
    aggregate: &'domain str,
    aggregate_file: &'domain str,
    /// The complete name of `InvoiceId`.
    identifier: &'domain str,
}

pub(super) fn make(project: &Project, name: &str, files: &DomainFiles) -> Result<String, Failure> {
    let aggregates = aggregate::names(files);
    let class = aggregate_of(name, files, &aggregates)?;
    let file = files
        .file_of(class)
        .ok_or_else(|| aggregate::none_in(&files.name))?;
    refuse_an_empty_word(name, "what happened")?;
    taken_names::refuse_a_class(project, name)?;

    let event = NewEvent {
        name,
        domain: &files.name,
        aggregate: short_name(class),
        aggregate_file: &file.path,
        identifier: aggregate::identifier(files, short_name(class))?,
    };
    event.changes().write(project)?;

    Ok(event.answer())
}

/// The complete name of the one that the event begins with (V10).
fn aggregate_of<'names>(
    name: &str,
    files: &DomainFiles,
    aggregates: &'names [String],
) -> Result<&'names str, Failure> {
    let mut aggregates: Vec<_> = aggregates.iter().map(String::as_str).collect();
    // `OrderItemMoved` is about an `OrderItem`, not about an `Order`.
    aggregates.sort_by_key(|name| Reverse(short_name(name).len()));

    let event = Words::parse(name);
    let named = aggregates.iter().find(|aggregate| {
        event
            .as_ref()
            .is_some_and(|event| begins_with(event, short_name(aggregate)))
    });
    files.refuse_an_unread_aggregate(|file| named.is_none() || name.starts_with(file))?;
    let shortest = aggregates
        .last()
        .ok_or_else(|| aggregate::none_in(&files.name))?;

    named
        .copied()
        .filter(|aggregate| short_name(aggregate) != name)
        .ok_or_else(|| {
            let example = short_name(named.unwrap_or(shortest));

            Failure::WrongUsage(format!(
                "\"{name}\" cannot be an event of {}. Its name begins with what changes, then says \
                 what happened, like {example}Cancelled.",
                files.name
            ))
        })
}

fn begins_with(event: &Words, aggregate: &str) -> bool {
    Words::parse(aggregate).is_some_and(|aggregate| event.after(&aggregate).is_some())
}

impl NewEvent<'_> {
    fn changes(&self) -> Changes {
        let text = include_str!("event/event.php.stub")
            .replace("{Domain}", self.domain)
            .replace("{identifier}", self.identifier)
            .replace("{Event}", self.name)
            .replace("{Name}", self.aggregate)
            .replace("{name}", &words::variable(self.aggregate));

        Changes {
            new: BTreeMap::from([(self.file(), text)]),
            changed: Vec::new(),
        }
    }

    fn file(&self) -> String {
        format!("src/{}/Domain/Events/{}.php", self.domain, self.name)
    }

    fn answer(&self) -> String {
        let name = self.name;

        format!(
            "{} is written. Add what was true at that moment, like a price, but no personal data.\n\
             In {}, add: use App\\{}\\Domain\\Events\\{name};\n\
             Then record it in the method that makes the change: $this->record(new \
             {name}($this->id));\n\
             An action must listen to it, or the API does not start. Write in \
             src/<Domain>/EntryPoints/<Name>Listeners.php: Listen::to('{name}', \
             <Action>::class);\n",
            self.file(),
            self.aggregate_file,
            self.domain,
        )
    }
}
