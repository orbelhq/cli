mod calls;
mod class_index;
mod clock;
mod input_output;
mod literals;
mod name_scope;
mod origin;
pub(crate) mod parser;
pub(crate) mod php_code;
mod randomness;
mod reference_collector;
pub(crate) mod refusals;
mod rules;
mod source_file;
mod source_tree;
mod tables;
mod violation;

use std::fs;
use std::path::Path;

use class_index::ClassIndex;
use php_code::PhpCode;
use source_file::SourceFile;
use source_tree::SourceTree;
use violation::Diagnostic;

use crate::failure::Failure;
use crate::project::Project;

pub(crate) fn check(project: &Project) -> Result<String, Failure> {
    let tree = SourceTree::read(&project.root)?;
    let mut diagnostics = tree.diagnostics;
    let files = parse_each(&project.root, tree.files)?;
    let classes = ClassIndex::new(files.iter().map(|(_, code)| code));

    for (file, code) in &files {
        diagnostics.extend(rules::check(file, code, &classes));
    }

    diagnostics.extend(tables::check(&project.root, &files, &classes)?);

    if diagnostics.is_empty() {
        return Ok("layers: OK\n".to_owned());
    }

    Err(Failure::refused(report(diagnostics)))
}

fn parse_each(root: &Path, files: Vec<SourceFile>) -> Result<Vec<(SourceFile, PhpCode)>, Failure> {
    files
        .into_iter()
        .map(|file| parse(root, &file).map(|code| (file, code)))
        .collect()
}

/// PHP runs a file in another encoding than UTF-8, so it is read too.
fn parse(root: &Path, file: &SourceFile) -> Result<PhpCode, Failure> {
    let source = fs::read(root.join(&file.path))
        .map_err(Failure::during(format!("Cannot read {}", file.path)))?;

    Ok(parser::parse(&String::from_utf8_lossy(&source)))
}

fn report(mut diagnostics: Vec<Diagnostic>) -> String {
    diagnostics.sort();
    let lines: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();

    lines.join("\n")
}
