mod calls;
mod class_index;
mod clock;
mod events;
mod formatting;
mod functions;
mod input_output;
mod literals;
pub(crate) mod name_scope;
mod origin;
pub(crate) mod parser;
pub(crate) mod php_code;
mod php_stan;
mod published;
mod randomness;
mod reference_collector;
pub(crate) mod refusals;
pub(crate) mod rules;
pub(crate) mod source_file;
pub(crate) mod source_tree;
mod tables;
mod tests;
mod tool;
mod violation;
mod vulnerabilities;

use std::path::Path;
use std::{env, fs};

use class_index::ClassIndex;
use php_code::PhpCode;
use source_file::SourceFile;
use source_tree::SourceTree;
use violation::Diagnostic;

use crate::failure::Failure;
use crate::print;
use crate::project::Project;
use crate::project::approval::Approval;
use crate::project::approval::fingerprint::Fingerprint;

/// The person reads each answer as soon as it is known.
pub(crate) fn check(project: &Project) -> Result<(), Failure> {
    print(&format(project)?)?;
    print(layers(project)?)?;
    print(php_stan::check(project)?)?;
    tests::run(project)?;
    print(&vulnerabilities::check(project)?)?;

    if let Some(last) = Approval::last(project)? {
        let now = Approval::of(project, &Fingerprint::of(&project.root)?)?;
        let reminders = published(project, &last, &now)?;
        print(&format!("compatibility: OK\n{reminders}"))?;
    }

    print("check: OK\n")
}

/// An approval cannot rest on a list that Composer did not give.
pub(crate) fn before_an_approval(project: &Project) -> Result<(), Failure> {
    print(layers(project)?)?;
    print(php_stan::check(project)?)?;
    tests::run(project)?;
    print(&vulnerabilities::require_none(project)?)
}

/// It can change the files, so it comes before everything that reads them.
pub(crate) fn format(project: &Project) -> Result<String, Failure> {
    formatting::check(project)
}

/// GitHub and GitLab give this variable.
fn is_in_a_ci() -> bool {
    env::var_os("CI").is_some_and(|value| !value.is_empty() && value != "false")
}

/// Refuses what breaks a version that was approved, and gives what a person can remove.
pub(crate) fn published(
    project: &Project,
    last: &Approval,
    now: &Approval,
) -> Result<String, Failure> {
    let compatibility = published::compare(&project.root, last, now)?;

    if !compatibility.broken.is_empty() {
        return Err(Failure::refused(report(compatibility.broken)));
    }
    if compatibility.reminders.is_empty() {
        return Ok(String::new());
    }

    Ok(report(compatibility.reminders) + "\n")
}

fn layers(project: &Project) -> Result<&'static str, Failure> {
    let tree = SourceTree::read(&project.root)?;
    let mut diagnostics = tree.diagnostics;
    let files = parse_each(&project.root, tree.files)?;
    let classes = ClassIndex::new(files.iter().map(|(_, code)| code));

    for (file, code) in &files {
        diagnostics.extend(rules::check(file, code, &classes));
    }

    diagnostics.extend(events::check(&files));
    diagnostics.extend(tables::check(&project.root, &files, &classes)?);
    diagnostics.extend(rules_of_the_tests(&project.root)?);

    if diagnostics.is_empty() {
        return Ok("layers: OK\n");
    }

    Err(Failure::refused(report(diagnostics)))
}

fn rules_of_the_tests(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
    let mut diagnostics = Vec::new();

    for path in source_tree::php_files(&root.join("tests"))? {
        let path = path.strip_prefix(root).unwrap_or(&path).to_string_lossy();
        diagnostics.extend(rules::check_test(&path, &parse(root, &path)?));
    }

    Ok(diagnostics)
}

fn parse_each(root: &Path, files: Vec<SourceFile>) -> Result<Vec<(SourceFile, PhpCode)>, Failure> {
    files
        .into_iter()
        .map(|file| parse(root, &file.path).map(|code| (file, code)))
        .collect()
}

/// PHP runs a file in another encoding than UTF-8, so it is read too.
fn parse(root: &Path, path: &str) -> Result<PhpCode, Failure> {
    let source =
        fs::read(root.join(path)).map_err(Failure::during(format!("Cannot read {path}")))?;

    Ok(parser::parse(&String::from_utf8_lossy(&source)))
}

fn report(mut diagnostics: Vec<Diagnostic>) -> String {
    diagnostics.sort();
    let lines: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();

    lines.join("\n")
}
