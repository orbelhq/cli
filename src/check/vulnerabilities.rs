mod advisory;
mod copies;

use std::env;
use std::path::Path;

use advisory::{Advisory, KnownList};

use super::report;
use super::violation::{Diagnostic, Violation};
use crate::composer;
use crate::failure::Failure;
use crate::project::copied_code::CopiedCode;
use crate::project::{ORBEL, Project};

const LOCK_FILE: &str = "composer.lock";

/// A machine can be without a network, and the other checks still serve there. A CI refuses.
pub(super) fn check(project: &Project) -> Result<String, Failure> {
    let found = search(project)?;

    match &found.command_without_a_list {
        Some(command) if found.refused.is_empty() && !is_in_a_ci() => Ok(format!(
            "known vulnerabilities: not checked, because Composer did not give their list. To see \
             why, run: {command}\n"
        )),
        _ => refuse(found),
    }
}

pub(super) fn require_none(project: &Project) -> Result<String, Failure> {
    refuse(search(project)?)
}

fn refuse(found: Found) -> Result<String, Failure> {
    if !found.refused.is_empty() {
        return Err(Failure::refused(report(found.refused)));
    }
    if let Some(command) = found.command_without_a_list {
        return Err(Failure::refused(format!(
            "Composer did not give the list of the known vulnerabilities, so nothing is sure. To \
             see why, run: {command}"
        )));
    }

    Ok(match found.ignored {
        0 => "known vulnerabilities: none\n".to_owned(),
        ignored => {
            format!("known vulnerabilities: {ignored} ignored by the settings of Composer\n")
        }
    })
}

/// GitHub and GitLab give this variable.
fn is_in_a_ci() -> bool {
    env::var_os("CI").is_some_and(|value| !value.is_empty() && value != "false")
}

#[derive(Default)]
struct Found {
    refused: Vec<Diagnostic>,
    ignored: usize,
    /// Composer failed, and this command shows its error.
    command_without_a_list: Option<String>,
}

fn search(project: &Project) -> Result<Found, Failure> {
    let copied_code = CopiedCode::read(&project.root)?;
    let copies = copied_code.copies()?;
    let Some(list) = audit(&project.root)? else {
        return Ok(Found {
            command_without_a_list: Some("composer audit --locked".to_owned()),
            ..Found::default()
        });
    };
    let mut found = copies::search(project, &copies)?;
    let versions = project.versions_in_the_lock()?;

    for advisory in list.advisories {
        if !copied_code.holds_the_package(&advisory.package) {
            let version = versions.get(&advisory.package).map(String::as_str);
            found
                .refused
                .push(vulnerable_package(&advisory, version.unwrap_or_default()));
        }
    }

    found.ignored += list.ignored;

    Ok(found)
}

/// Nothing comes back when Composer gives no list.
fn audit(folder: &Path) -> Result<Option<KnownList>, Failure> {
    let words = [
        "audit",
        "--locked",
        "--abandoned=ignore",
        "--format=json",
        "--no-interaction",
    ];

    Ok(composer::answer(folder, &words)?.and_then(|answer| KnownList::read(&answer)))
}

fn vulnerable_package(advisory: &Advisory, version: &str) -> Diagnostic {
    let package = &advisory.package;
    let advice = if package.starts_with(ORBEL) {
        "orbel update".to_owned()
    } else {
        format!("composer update {package} --with-all-dependencies")
    };

    Violation::new(
        "X10",
        format!("{package} {version} has a known vulnerability: {advisory}"),
        format!("Run: {advice}"),
    )
    .at(LOCK_FILE, None)
}
