mod silenced_tools;
mod sizes;
mod tests_of_the_project;
mod vulnerabilities;

use std::fs;

use crate::sandbox::{Sandbox, refusal_or_answer, text};

/// It finds one file, and corrects it when nothing says to change no file.
const PHP_CS_FIXER: &str = r#"
if [ -f corrected ]; then echo '{"files": []}'; exit; fi
echo '{"files": [{"name": "src/b.php"}, {"name": "src/a.php"}]}'
case "$*" in *--dry-run*) exit 8;; esac
touch corrected
"#;

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(
        "src/Orders/Domain/Order.php",
        "<?php namespace App\\Orders\\Domain; final class Order {}",
    );

    project
}

fn check_in_a_ci(project: &Sandbox) -> (Option<i32>, String) {
    refusal_or_answer(project.orbel(&["check"]).env("CI", "true"))
}

fn check_on_a_machine(project: &Sandbox) -> (Option<i32>, String) {
    refusal_or_answer(project.orbel(&["check"]).env_remove("CI"))
}

#[test]
fn a_machine_formats_the_code_and_names_the_files() {
    let project = project();
    project.write("vendor/bin/php-cs-fixer", PHP_CS_FIXER);

    let (code, first) = check_on_a_machine(&project);
    let (_, second) = check_on_a_machine(&project);

    assert_eq!(code, Some(0));
    assert!(
        first.starts_with(
            "src/a.php: formatted\nsrc/b.php: formatted\nformatting: OK\nlayers: OK\n"
        ),
        "{first}"
    );
    assert!(second.starts_with("formatting: OK\n"), "{second}");
}

#[test]
fn names_the_files_that_it_corrected_even_when_it_then_refuses_the_code() {
    let project = project();
    project.write("vendor/bin/php-cs-fixer", PHP_CS_FIXER);
    project.write("vendor/bin/phpstan", "echo wrong\nexit 1");

    let output = project.orbel(&["check"]).env_remove("CI").output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stdout),
        "src/a.php: formatted\nsrc/b.php: formatted\nformatting: OK\nlayers: OK\n"
    );
}

#[test]
fn a_ci_changes_no_file_and_refuses_the_code_that_is_not_formatted() {
    let project = project();
    project.write("vendor/bin/php-cs-fixer", PHP_CS_FIXER);

    let (code, refusal) = check_in_a_ci(&project);

    assert_eq!(code, Some(1));
    assert_eq!(
        refusal,
        "src/a.php: this file is not formatted. Run: orbel check on your machine, then commit \
         what it corrected. (A5)\n\
         src/b.php: this file is not formatted. Run: orbel check on your machine, then commit \
         what it corrected. (A5)\n"
    );
    assert!(!project.path("corrected").exists());
}

#[test]
fn gives_the_syntax_error_that_stops_the_formatting_even_in_a_test() {
    let project = project();
    project.write("vendor/bin/php-cs-fixer", "echo '{\"files\": []}'\nexit 4");
    project.write("tests/Orders/OrderTest.php", "<?php\n\nclass {");

    let (code, refusal) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(
        refusal.starts_with("tests/Orders/OrderTest.php:3: PHP cannot read this file: "),
        "{refusal}"
    );
}

#[test]
fn says_how_to_see_why_a_tool_failed() {
    let project = project();
    project.write("vendor/bin/phpstan", "exit 255");
    let (_, of_php_stan) = check_on_a_machine(&project);
    project.write("vendor/bin/php-cs-fixer", "exit 16");
    let (_, of_the_formatting) = check_on_a_machine(&project);

    assert_eq!(
        of_php_stan,
        "PHPStan could not check this project. To see why, run: frankenphp php-cli \
         vendor/bin/phpstan analyse --memory-limit=1G\n"
    );
    assert_eq!(
        of_the_formatting,
        "PHP-CS-Fixer could not check this project. To see why, run: frankenphp php-cli \
         vendor/bin/php-cs-fixer fix --dry-run\n"
    );
}

#[test]
fn refuses_when_the_correction_fails() {
    let project = project();
    project.write(
        "vendor/bin/php-cs-fixer",
        "echo '{\"files\": [{\"name\": \"src/a.php\"}]}'\n\
         case \"$*\" in *--dry-run*) exit 8;; esac\nexit 16",
    );

    let (code, refusal) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(
        refusal.ends_with("vendor/bin/php-cs-fixer fix\n"),
        "{refusal}"
    );
}

#[test]
fn gives_php_stan_enough_memory_for_a_large_project() {
    let project = project();
    project.write(
        "vendor/bin/phpstan",
        "case \"$*\" in *--memory-limit=1G*) exit 0;; esac\nexit 255",
    );

    assert_eq!(check_on_a_machine(&project).0, Some(0));
}

#[test]
fn gives_what_php_stan_refuses_with_the_path_in_the_project() {
    let project = project();
    project.write(
        "vendor/bin/phpstan",
        "echo \"$PWD/src/Orders/Domain/Order.php:12:Method total() should return int.\"\nexit 1",
    );

    let (code, refusal) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert_eq!(
        refusal,
        "src/Orders/Domain/Order.php:12:Method total() should return int.\n"
    );
}

#[test]
fn refuses_a_project_without_a_tool_or_its_settings() {
    let without = |file: &str| {
        let project = project();
        fs::remove_file(project.path(file)).unwrap();

        check_on_a_machine(&project)
    };

    let (code, tool) = without("vendor/bin/phpstan");
    let (_, settings) = without(".php-cs-fixer.php");

    assert_eq!(code, Some(1));
    assert_eq!(
        tool,
        "PHPStan is missing in this project. Run: composer require --dev phpstan/phpstan \
         phpstan/phpstan-strict-rules\n"
    );
    assert_eq!(
        settings,
        ".php-cs-fixer.php is missing, and PHP-CS-Fixer reads its settings there. Copy it from \
         https://github.com/orbelhq/php, then try again.\n"
    );
}
