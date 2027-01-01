use std::collections::BTreeMap;
use std::fmt::{self, Display};

use crate::check::php_code::short_name;
use crate::check::refusals::Refusal;
use crate::routes::address::Address;
use crate::routes::summary::{Listener, Schedule};
use crate::routes::words;

/// The lines of each domain, then those of Orbel and of its packages.
#[derive(Default)]
pub(super) struct Groups {
    domains: BTreeMap<String, Vec<String>>,
    added_by_orbel: Vec<String>,
}

impl Groups {
    pub(super) fn are_empty(&self) -> bool {
        self.domains.is_empty() && self.added_by_orbel.is_empty()
    }

    pub(super) fn add_addresses(&mut self, addresses: &[Address]) {
        for address in addresses {
            let tool = address
                .tool
                .iter()
                .map(|sentence| format!("  - an AI can use it: {}", on_one_line(sentence)));

            self.lines_of(address.domain.as_deref())
                .extend(address.lines().into_iter().chain(tool));
        }
    }

    pub(super) fn add_refusals(&mut self, refusals: &[Refusal]) {
        for refusal in refusals {
            self.lines_of(Some(&refusal.domain)).push(describe(refusal));
        }
    }

    pub(super) fn add_listeners(&mut self, listeners: &[Listener]) {
        for listener in listeners {
            self.lines_of(listener.domain.as_deref()).push(format!(
                "- after {}: {}",
                short_name(&listener.event),
                short_name(&listener.action)
            ));
        }
    }

    pub(super) fn add_schedules(&mut self, schedules: &[Schedule]) {
        for schedule in schedules {
            self.lines_of(schedule.domain.as_deref()).push(format!(
                "- {}: {}",
                schedule.when,
                short_name(&schedule.action)
            ));
        }
    }

    fn lines_of(&mut self, domain: Option<&str>) -> &mut Vec<String> {
        match domain {
            Some(domain) => self.domains.entry(domain.to_owned()).or_default(),
            None => &mut self.added_by_orbel,
        }
    }
}

impl Display for Groups {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let added = (!self.added_by_orbel.is_empty()).then_some(&self.added_by_orbel);
        let groups: Vec<String> = self
            .domains
            .iter()
            .map(|(domain, lines)| (domain.as_str(), lines))
            .chain(added.map(|lines| ("Added by Orbel", lines)))
            .map(|(title, lines)| format!("{title}\n{}\n", lines.join("\n")))
            .collect();

        formatter.write_str(&groups.join("\n"))
    }
}

fn describe(refusal: &Refusal) -> String {
    let Refusal {
        code,
        sentence,
        unique_columns,
        ..
    } = refusal;

    if !unique_columns.is_empty() {
        let columns = words::group_of(unique_columns);

        return format!("- one row only for each {columns} ({code})");
    }

    match sentence {
        Some(sentence) => format!("- refuses: {} ({code})", on_one_line(sentence)),
        None => format!("- refuses: {code}"),
    }
}

fn on_one_line(sentence: &str) -> String {
    let lines: Vec<&str> = sentence.lines().map(str::trim).collect();

    lines.join(" ")
}
