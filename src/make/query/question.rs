use std::cmp::Reverse;

use crate::check::php_code::short_name;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::aggregate;
use crate::make::domain_files::DomainFiles;
use crate::make::forbidden_names::{is_an_empty_word, is_refused_in_an_address};
use crate::make::routes::Routes;
use crate::make::words::{self, Words};
use crate::project::php_file::PhpFile;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `getInvoiceHistory` shows the history of one invoice.
    One,
    /// `listUnpaidInvoices` shows some invoices.
    List,
}

impl Kind {
    pub(super) fn contract(self) -> &'static str {
        match self {
            Self::One => include_str!("one.contract.stub"),
            Self::List => include_str!("list.contract.stub"),
        }
    }

    pub(super) fn sql(self) -> &'static str {
        match self {
            Self::One => include_str!("one.sql.stub"),
            Self::List => include_str!("list.sql.stub"),
        }
    }

    /// `delete-invoices` begins with a verb, and `list-price` is only a name.
    fn verb(self, subject: &str) -> &str {
        match self {
            Self::One => subject,
            Self::List => subject.split('-').next().unwrap_or(subject),
        }
    }
}

/// What the name of a new method asks.
pub(super) struct Question {
    pub(super) kind: Kind,
    /// The short name of the class.
    pub(super) aggregate: String,
    pub(super) path: String,
}

/// The words of the name, as an address writes them.
struct Asked {
    kind: Kind,
    words: String,
}

/// `history` about an `Invoice`, or `unpaid` about several.
struct Subject<'domain> {
    aggregate: &'domain str,
    words: String,
}

impl Question {
    pub(super) fn read(name: &str, domain: &DomainFiles) -> Result<Self, Failure> {
        refuse_an_empty_word(name)?;
        let routes = Routes::of(domain)?;
        let names = aggregate::names(domain);
        let mut aggregates: Vec<_> = names.iter().map(|name| short_name(name)).collect();
        // `getOrderItemHistory` is about an `OrderItem`, not about an `Order`.
        aggregates.sort_by_key(|name| Reverse(name.len()));

        let asked = Asked::read(name);
        let subject = asked.as_ref().and_then(|asked| {
            let mut aggregates = aggregates.iter();

            aggregates.find_map(|aggregate| asked.about(aggregate, &routes))
        });
        refuse_an_unread_file(domain, |file| {
            subject.is_none() || name.contains(file) || name.contains(&words::plural(file))
        })?;

        match asked.zip(subject) {
            Some((_, subject)) if subject.words.is_empty() => {
                Err(not_understood(name, &domain.name, subject.aggregate))
            }
            Some((asked, subject)) => {
                refuse_a_word_of_the_address(name, asked.kind.verb(&subject.words))?;
                Self::about(&asked, &subject, &routes)
            }
            None => {
                let example = aggregates.last().copied().unwrap_or("Invoice");

                Err(not_understood(name, &domain.name, example))
            }
        }
    }

    fn about(asked: &Asked, subject: &Subject<'_>, routes: &Routes<'_>) -> Result<Self, Failure> {
        let address = routes.address_of_one(subject.aggregate)?;

        Ok(Self {
            kind: asked.kind,
            aggregate: subject.aggregate.to_owned(),
            path: match asked.kind {
                Kind::One => format!("{}/{}", address.path, subject.words),
                Kind::List => address.beside(&asked.words),
            },
        })
    }
}

impl Asked {
    fn read(name: &str) -> Option<Self> {
        let (kind, rest) = match name.strip_prefix("get") {
            Some(rest) => (Kind::One, rest),
            None => (Kind::List, name.strip_prefix("list")?),
        };

        Some(Self {
            kind,
            words: Words::parse(rest)?.kebab_case(),
        })
    }

    fn about<'domain>(
        &self,
        aggregate: &'domain str,
        routes: &Routes<'_>,
    ) -> Option<Subject<'domain>> {
        let subject = match self.kind {
            Kind::One => after(&self.words, &Words::parse(aggregate)?.kebab_case()),
            Kind::List => before(&self.words, &words::address(aggregate)).or_else(|| {
                let address = routes.address_of_one(aggregate).ok()?;

                before(&self.words, address.several())
            }),
        };

        subject.map(|words| Subject {
            aggregate,
            words: words.to_owned(),
        })
    }
}

/// `history` is after `invoice` in `invoice-history`, and nothing is after it in `invoice`.
fn after<'words>(words: &'words str, start: &str) -> Option<&'words str> {
    let rest = words.strip_prefix(start)?;

    rest.is_empty()
        .then_some(rest)
        .or_else(|| rest.strip_prefix('-'))
}

fn before<'words>(words: &'words str, end: &str) -> Option<&'words str> {
    let rest = words.strip_suffix(end)?;

    rest.is_empty()
        .then_some(rest)
        .or_else(|| rest.strip_suffix('-'))
}

fn refuse_a_word_of_the_address(name: &str, verb: &str) -> Result<(), Failure> {
    if is_refused_in_an_address(verb) {
        return Err(Failure::WrongUsage(format!(
            "An address never says \"{verb}\", so {name} is not written. Name what the client \
             sees, like getInvoiceHistory."
        )));
    }

    Ok(())
}

fn refuse_an_empty_word(name: &str) -> Result<(), Failure> {
    let words = Words::parse(&words::capitalized(name));
    let empty = words
        .iter()
        .flat_map(Words::iter)
        .find(|word| is_an_empty_word(word));

    empty.map_or(Ok(()), |word| {
        Err(Failure::WrongUsage(format!(
            "The word {word} does not say what to read. Give another name."
        )))
    })
}

fn refuse_an_unread_file(
    domain: &DomainFiles,
    can_have_it: impl Fn(&str) -> bool,
) -> Result<(), Failure> {
    domain
        .in_layer(Layer::Domain)
        .filter(|file| can_have_it(file.name()))
        .try_for_each(PhpFile::refuse_an_error)
}

fn not_understood(name: &str, domain: &str, example: &str) -> Failure {
    Failure::WrongUsage(format!(
        "\"{name}\" does not say what to read in {domain}. For one thing, write it like \
         get{example}History. For a list, write it like listNew{}.",
        words::plural(example)
    ))
}
