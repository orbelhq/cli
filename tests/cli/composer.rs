use std::fs;

use crate::sandbox::{Sandbox, text};

/// It notes what it runs, then gives it to the fake one.
const FRANKENPHP: &str = "#!/bin/sh\necho \"$*\" >> log\nexec vendor/bin/fake \"$@\"\n";
const ORDER: &str = "<?php namespace App\\Orders\\Domain; final class Order {}";

fn programs_that_php_ran(composer: &str) -> String {
    let project = Sandbox::with_program("4.0.0", "");
    fs::rename(
        project.path("vendor/bin/frankenphp"),
        project.path("vendor/bin/fake"),
    )
    .unwrap();
    project.write_program("vendor/bin/frankenphp", FRANKENPHP);
    project.write_program("vendor/bin/composer", composer);
    project.write("src/Orders/Domain/Order.php", ORDER);

    let output = project.orbel(&["check"]).output().unwrap();

    assert!(
        text(&output.stdout).contains("known vulnerabilities: none\n"),
        "{}",
        text(&output.stderr)
    );

    project.read("log")
}

#[test]
fn composer_runs_with_the_php_of_the_server() {
    let programs = programs_that_php_ran("#!/usr/bin/env php\necho '{\"advisories\": []}'\n");

    assert!(
        programs.contains("vendor/bin/composer audit "),
        "{programs}"
    );
}

#[test]
fn a_script_of_the_terminal_named_composer_runs_alone() {
    let programs = programs_that_php_ran("#!/bin/sh\necho '{\"advisories\": []}'\n");

    assert!(!programs.contains("composer"), "{programs}");
}

#[test]
fn says_where_to_find_composer() {
    let project = Sandbox::with_program("4.0.0", "");

    let output = project
        .orbel(&["update"])
        .env("PATH", project.path("no-program"))
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "Composer is missing. Install it from https://getcomposer.org/download/, then try again.\n"
    );
}

fn updates_from(folder: &str, path: &str) {
    let project = Sandbox::with_program("4.0.0", "");
    project.write("src/first/composer", "");
    project.write_program("src/second/composer", "#!/bin/sh\necho 'the good one'\n");

    let output = project
        .orbel(&["update"])
        .current_dir(project.path(folder))
        .env("PATH", path)
        .output()
        .unwrap();

    assert!(text(&output.stdout).contains("the good one"), "{output:?}");
}

#[test]
fn leaves_a_composer_that_nobody_can_run() {
    updates_from(".", "src/first:src/second:/usr/bin:/bin");
}

#[test]
fn finds_composer_from_a_folder_inside_the_project() {
    updates_from("src", "second:/usr/bin:/bin");
}

#[test]
fn advises_a_composer_that_runs_with_the_php_of_the_server() {
    let project = Sandbox::with_program("4.0.0", "");
    project.write_program("docs/my tools/composer", "#!/usr/bin/env php\n");
    project.write("src/Orders/Domain/Order.php", ORDER);
    fs::remove_file(project.path("vendor/bin/phpunit")).unwrap();
    let folder = project.path("docs/my tools");

    let output = project
        .orbel(&["check"])
        .env(
            "PATH",
            format!(
                "{}:{}:/usr/bin:/bin",
                folder.display(),
                project.path("vendor/bin").display()
            ),
        )
        .output()
        .unwrap();

    assert_eq!(
        text(&output.stderr),
        format!(
            "PHPUnit is missing in this project. Run: frankenphp php-cli '{}/composer' require \
             --dev phpunit/phpunit\n",
            folder.display()
        )
    );
}
