use std::ffi::OsStr;
use std::path::Path;

use super::aggregate;
use crate::check::php_code::short_name;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::domain_files::DomainFiles;
use crate::make::words::Words;
use crate::project::php_file::PhpFile;

/// H1 refuses these words in an address, and H2 keeps `search` for a search.
const WORDS_THAT_NO_ADDRESS_SAYS: [&str; 7] = [
    "create", "read", "get", "list", "update", "delete", "search",
];

/// `CancelInvoice` asks an `Invoice` to `cancel`.
pub(super) struct Gesture {
    words: Words,
    /// The complete name of the class.
    pub(super) aggregate: String,
}

impl Gesture {
    pub(super) fn of(action: &str, domain: &DomainFiles) -> Result<Self, Failure> {
        let gesture = Self::read(action, domain)?;
        let first = gesture.words.iter().next().map(|word| word.to_lowercase());

        match first {
            None => Err(Failure::WrongUsage(format!(
                "{action} does not say what happens. Begin with a verb, like: orbel make action \
                 Cancel{action} --domain {}",
                domain.name
            ))),
            Some(word) if WORDS_THAT_NO_ADDRESS_SAYS.contains(&word.as_str()) => {
                Err(Failure::WrongUsage(format!(
                    "An address never says \"{word}\", so {action} is not written. Name what your \
                     business does, like CancelInvoice."
                )))
            }
            Some(_) => Ok(gesture),
        }
    }

    fn read(action: &str, domain: &DomainFiles) -> Result<Self, Failure> {
        let words = Words::parse(action).ok_or_else(|| wrong_name(action))?;
        let aggregates = aggregate::names(domain);
        // `CancelOrderItem` changes an `OrderItem`, not an `Item`.
        let named = aggregates
            .iter()
            .filter_map(|name| Self::on(name, &words))
            .min_by_key(|gesture| gesture.words.iter().count());

        refuse_an_unread_file(domain, |file| named.is_none() || is_named(file, &words))?;

        match (named, aggregates.as_slice()) {
            (Some(gesture), _) => Ok(gesture),
            (None, [aggregate]) => Ok(Self {
                words,
                aggregate: aggregate.clone(),
            }),
            (None, []) => Err(Failure::refused(format!(
                "No class of src/{}/Domain extends AggregateRoot, so nothing was written.",
                domain.name
            ))),
            (None, several) => Err(undecided(domain, several)),
        }
    }

    fn on(aggregate: &str, action: &Words) -> Option<Self> {
        let words = action.before(&Words::parse(short_name(aggregate))?)?;

        Some(Self {
            words,
            aggregate: aggregate.to_owned(),
        })
    }

    pub(super) fn method(&self) -> String {
        self.words.camel_case()
    }

    /// The last word of the address.
    pub(super) fn address(&self) -> String {
        self.words.kebab_case()
    }
}

/// The aggregate that changes can be in a file that PHP cannot read.
fn refuse_an_unread_file(
    domain: &DomainFiles,
    can_have_it: impl Fn(&PhpFile) -> bool,
) -> Result<(), Failure> {
    domain
        .in_layer(Layer::Domain)
        .filter(|file| can_have_it(file))
        .try_for_each(PhpFile::refuse_an_error)
}

fn is_named(file: &PhpFile, action: &Words) -> bool {
    let name = Path::new(&file.path).file_stem().and_then(OsStr::to_str);

    name.and_then(Words::parse)
        .is_some_and(|name| action.before(&name).is_some())
}

fn wrong_name(action: &str) -> Failure {
    Failure::WrongUsage(format!(
        "\"{action}\" cannot be a name here. Write it like CancelInvoice: letters and digits, \
         first a capital letter."
    ))
}

fn undecided(domain: &DomainFiles, aggregates: &[String]) -> Failure {
    let names: Vec<_> = aggregates.iter().map(|name| short_name(name)).collect();
    let example = names.first().copied().unwrap_or_default();

    Failure::refused(format!(
        "{} holds {}, so nothing was written. End the name with the one that changes, like: \
         orbel make action Cancel{example} --domain {}",
        domain.name,
        names.join(" and "),
        domain.name
    ))
}
