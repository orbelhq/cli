use super::tool::Tool;
use crate::failure::Failure;
use crate::project::Project;

const PHP_STAN: Tool = Tool {
    name: "PHPStan",
    program: "phpstan",
    packages: "phpstan/phpstan phpstan/phpstan-strict-rules",
    settings: "phpstan.neon",
};

/// PHP stops it at 128 MB, in the middle of a project of about a thousand files.
const MEMORY_LIMIT: &str = "--memory-limit=1G";

pub(super) fn check(project: &Project) -> Result<&'static str, Failure> {
    let words = [
        "analyse",
        "--no-progress",
        "--no-interaction",
        "--error-format=raw",
        MEMORY_LIMIT,
    ];
    let answer = PHP_STAN.run(project, &words)?;

    if answer.status.success() {
        return Ok("PHPStan: OK\n");
    }

    let errors = answer.text.trim();
    if errors.is_empty() {
        return Err(PHP_STAN.failure(&format!("analyse {MEMORY_LIMIT}")));
    }

    let root = format!("{}/", project.root.display());

    Err(Failure::refused(errors.replace(&root, "")))
}
