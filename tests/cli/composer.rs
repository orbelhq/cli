use std::fs;

use crate::sandbox::{Sandbox, text};

/// It notes what it runs, then gives it to the fake one.
const FRANKENPHP: &str = "#!/bin/sh\necho \"$*\" >> log\nexec vendor/bin/fake \"$@\"\n";

fn programs_that_php_ran(composer: &str) -> String {
    let project = Sandbox::with_program("4.0.0", "");
    fs::rename(
        project.path("vendor/bin/frankenphp"),
        project.path("vendor/bin/fake"),
    )
    .unwrap();
    project.write_program("vendor/bin/frankenphp", FRANKENPHP);
    project.write_program("vendor/bin/composer", composer);
    project.write(
        "src/Orders/Domain/Order.php",
        "<?php namespace App\\Orders\\Domain; final class Order {}",
    );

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
