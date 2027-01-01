use serde_json::Value;

use super::source_tree::php_files;
use super::tool::Tool;
use super::violation::{Diagnostic, Violation};
use super::{is_in_a_ci, parse, report, rules};
use crate::failure::Failure;
use crate::project::Project;

const PHP_CS_FIXER: Tool = Tool {
    name: "PHP-CS-Fixer",
    program: "php-cs-fixer",
    packages: "php-cs-fixer/shim",
    settings: ".php-cs-fixer.php",
};
/// It only adds the files to correct: a file that it cannot read has another code.
const FILES_TO_CORRECT: i32 = 8;

/// A machine corrects the files. A CI changes nothing, so it refuses them.
pub(super) fn check(project: &Project) -> Result<String, Failure> {
    let files = files_to_correct(project)?;

    if files.is_empty() {
        return Ok("formatting: OK\n".to_owned());
    }
    if is_in_a_ci() {
        return Err(Failure::refused(report(
            files.iter().map(|file| not_formatted(file)).collect(),
        )));
    }

    let correction = PHP_CS_FIXER.run(project, &["fix", "--no-interaction"])?;
    if !correction.status.success() {
        return Err(PHP_CS_FIXER.failure("fix"));
    }

    Ok(format!(
        "{}: formatted\nformatting: OK\n",
        files.join(": formatted\n")
    ))
}

fn files_to_correct(project: &Project) -> Result<Vec<String>, Failure> {
    let words = ["fix", "--dry-run", "--format=json", "--no-interaction"];
    let answer = PHP_CS_FIXER.run(project, &words)?;

    matches!(answer.status.code(), Some(0 | FILES_TO_CORRECT))
        .then(|| names_in(&answer.text))
        .flatten()
        .map_or_else(|| Err(why_it_failed(project)?), Ok)
}

fn names_in(answer: &str) -> Option<Vec<String>> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let mut names: Vec<String> = answer
        .get("files")?
        .as_array()?
        .iter()
        .map(|file| file.get("name")?.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    names.sort();

    Some(names)
}

/// The tool names the file that PHP cannot read, and not the error.
fn why_it_failed(project: &Project) -> Result<Failure, Failure> {
    let mut errors = Vec::new();

    for folder in ["src", "public", "tests"] {
        for file in php_files(&project.root.join(folder))? {
            let path = file.strip_prefix(&project.root).unwrap_or(&file);
            let path = path.to_string_lossy();
            errors.extend(rules::syntax_errors(&path, &parse(&project.root, &path)?));
        }
    }

    Ok(if errors.is_empty() {
        PHP_CS_FIXER.failure("fix --dry-run")
    } else {
        Failure::refused(report(errors))
    })
}

fn not_formatted(file: &str) -> Diagnostic {
    Violation::new(
        "A5",
        "this file is not formatted",
        "Run: orbel check on your machine, then commit what it corrected",
    )
    .at(file, None)
}
