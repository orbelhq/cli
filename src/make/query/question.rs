use std::cmp::Reverse;

use crate::check::php_code::short_name;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::aggregate;
use crate::make::domain_files::DomainFiles;
use crate::make::forbidden_names::is_an_empty_word;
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
}

/// What the name of a new method asks.
pub(super) struct Question {
    pub(super) kind: Kind,
    /// The short name of the class.
    pub(super) aggregate: String,
    pub(super) path: String,
}

impl Question {
    pub(super) fn read(name: &str, domain: &DomainFiles) -> Result<Self, Failure> {
        refuse_an_empty_word(name)?;
        refuse_an_unread_file(domain, |file| name.contains(file))?;
        let routes = Routes::of(domain)?;
        let names = aggregate::names(domain);
        let mut aggregates: Vec<_> = names.iter().map(|name| short_name(name)).collect();
        // `getOrderItemHistory` is about an `OrderItem`, not about an `Order`.
        aggregates.sort_by_key(|name| Reverse(name.len()));

        for aggregate in &aggregates {
            if let Some(question) = Self::about(aggregate, name, &routes)? {
                return Ok(question);
            }
        }
        refuse_an_unread_file(domain, |_| true)?;

        Err(not_understood(name, &domain.name, &aggregates))
    }

    fn about(aggregate: &str, name: &str, routes: &Routes<'_>) -> Result<Option<Self>, Failure> {
        if let Some(subject) = subject_of_one(aggregate, name) {
            let address = routes.address_of_one(aggregate)?;

            return Ok(Some(Self {
                kind: Kind::One,
                aggregate: aggregate.to_owned(),
                path: format!("{}/{}", address.path, subject.kebab_case()),
            }));
        }
        let address = routes.address_of_one(aggregate).ok();
        let list = name
            .strip_prefix("list")
            .and_then(Words::parse)
            .map(|words| words.kebab_case());

        Ok(address.zip(list).and_then(|(address, list)| {
            list.strip_suffix(address.several())?.strip_suffix('-')?;

            Some(Self {
                kind: Kind::List,
                aggregate: aggregate.to_owned(),
                path: address.beside(&list),
            })
        }))
    }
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

/// `History`, for the invoice of `getInvoiceHistory`.
fn subject_of_one(aggregate: &str, name: &str) -> Option<Words> {
    Words::parse(name.strip_prefix("get")?.strip_prefix(aggregate)?)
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

fn not_understood(name: &str, domain: &str, aggregates: &[&str]) -> Failure {
    let example = aggregates.last().copied().unwrap_or("Invoice");

    Failure::WrongUsage(format!(
        "\"{name}\" does not say what to read in {domain}. For one thing, write it like \
         get{example}History. For a list, write it like listNew{}.",
        words::plural(example)
    ))
}
