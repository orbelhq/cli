use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::check::php_code::short_name;
use crate::failure::Failure;
use crate::project::approval::Approval;
use crate::routes::address::{Address, Fact, addresses_of};

/// What opens, closes or changes for a caller, in plain words.
pub(super) fn describe(last: Option<&Approval>, now: &Approval) -> Result<String, Failure> {
    let addresses = addresses_of(&now.api()?);
    let Some(last) = last else {
        let opened = section(
            "Opens",
            &addresses
                .iter()
                .flat_map(Address::lines)
                .collect::<Vec<_>>(),
        );

        return Ok(format!(
            "\nNothing was approved before, so everything is new.\n{opened}"
        ));
    };
    let approved = addresses_of(&last.api()?);
    let changed_guards = changed_guards(&last.guards()?, &now.guards()?);
    let changes: Vec<String> = changed_addresses(&approved, &addresses)
        .into_iter()
        .chain(changed_guards)
        .collect();
    let sections = [
        section("Opens", &lines_of_new(&approved, &addresses)),
        section("Closes", &lines_of_new(&addresses, &approved)),
        section("Changes", &changes),
    ]
    .concat();

    if sections.is_empty() {
        return Ok("\nNo access and no limit changed. The code did.\n".to_owned());
    }

    Ok(sections)
}

fn section(title: &str, lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }

    format!("\n{title}\n{}\n", lines.join("\n"))
}

fn lines_of_new(known: &[Address], addresses: &[Address]) -> Vec<String> {
    let known = by_place(known);

    addresses
        .iter()
        .filter(|address| !known.contains_key(&address.place()))
        .flat_map(Address::lines)
        .collect()
}

fn changed_addresses(approved: &[Address], addresses: &[Address]) -> Vec<String> {
    let approved = by_place(approved);

    addresses
        .iter()
        .filter_map(|now| Some((approved.get(&now.place())?, now)))
        .flat_map(|(before, now)| changes_between(before, now))
        .collect()
}

fn changes_between(before: &Address, now: &Address) -> Vec<String> {
    let text_of = if have_two_classes_of_one_name(before, now) {
        |fact: &Fact| fact.exact.clone()
    } else {
        |fact: &Fact| fact.text.clone()
    };
    let mut lines = Vec::new();

    if before.access.exact != now.access.exact {
        lines.push(format!("  - before: {}", text_of(&before.access)));
        lines.push(format!("  - now: {}", text_of(&now.access)));
    }

    let removed = limits_only_in(before, now);
    let added = limits_only_in(now, before);
    lines.extend(removed.map(|limit| format!("  - removed: {}", text_of(limit))));
    lines.extend(added.map(|limit| format!("  - added: {}", text_of(limit))));

    if !lines.is_empty() {
        lines.insert(0, format!("- {}", now.name));
    }

    lines
}

fn have_two_classes_of_one_name(before: &Address, now: &Address) -> bool {
    let classes: BTreeSet<&String> = before.classes.union(&now.classes).collect();
    let short_names: BTreeSet<&str> = classes.iter().map(|class| short_name(class)).collect();

    short_names.len() < classes.len()
}

fn limits_only_in<'facts>(
    address: &'facts Address,
    other: &'facts Address,
) -> impl Iterator<Item = &'facts Fact> {
    let others: HashSet<&str> = other.limits.iter().map(|fact| &*fact.exact).collect();

    address
        .limits
        .iter()
        .filter(move |fact| !others.contains(&*fact.exact))
}

fn changed_guards(
    before: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
) -> Vec<String> {
    now.iter()
        .filter(|(file, code)| before.get(*file).is_some_and(|before| before != *code))
        .map(|(file, _)| format!("- {file} changed: read again who it lets in"))
        .collect()
}

fn by_place(addresses: &[Address]) -> BTreeMap<String, &Address> {
    addresses
        .iter()
        .map(|address| (address.place(), address))
        .collect()
}
