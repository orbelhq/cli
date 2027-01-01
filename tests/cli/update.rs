mod failures;

use crate::sandbox::Sandbox;

/// A fake `composer`, which installs what waits in `next`.
const COMPOSER: &str = r#"#!/bin/sh
echo "composer $*" >> composer.log
test -e refused && exit 2
cp -R next/. .
"#;
const STUBS: &str = "vendor/orbel/framework/src/Persistence/Migration/stubs";

fn packages(versions: &[(&str, &str)]) -> String {
    let packages: Vec<_> = versions
        .iter()
        .map(|(name, version)| format!(r#"{{"name": "{name}", "version": "{version}"}}"#))
        .collect();

    format!(r#"{{"packages": [{}]}}"#, packages.join(","))
}

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    let versions = [
        ("monolog/monolog", "3.0.0"),
        ("orbel/auth", "4.0.1"),
        ("orbel/framework", "4.0.0"),
    ];
    project.write_program("vendor/bin/composer", COMPOSER);
    project.write("vendor/composer/installed.json", &packages(&versions));
    project.write("migrations/20270101_000000_create_locks.sql", "-- Mine.\n");

    for (file, content) in [
        ("AGENTS.md", "Rules\n"),
        ("kernel.md", "What the core gives.\n"),
        ("reviewer.md", "Review.\n"),
        ("skills/add-rule/SKILL.md", "Add a rule.\n"),
    ] {
        project.write(&format!("vendor/orbel/framework/ai/{file}"), content);
    }
    for table in ["locks", "rate_limits"] {
        project.write(
            &format!("next/{STUBS}/every-project/create_{table}.sql"),
            "CREATE TABLE new (id TEXT);\n",
        );
    }
    project.write(&format!("next/{STUBS}/create_cache.sql"), "");
    install_next(&project, "4.0.2");

    project
}

fn install_next(project: &Sandbox, version: &str) {
    let versions = packages(&[
        ("monolog/monolog", "3.1.0"),
        ("orbel/auth", "4.0.1"),
        ("orbel/framework", version),
    ]);

    project.write("next/composer.lock", &versions);
    project.write("next/vendor/composer/installed.json", &versions);
}

#[test]
fn shows_the_versions_of_orbel_and_writes_what_is_missing() {
    let project = project();

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 0, "{answer}");
    let [_, rate_limits] = project.migrations().try_into().unwrap();
    assert!(
        rate_limits.ends_with("_create_rate_limits.sql"),
        "{rate_limits}"
    );
    assert_eq!(
        answer,
        format!(
            "orbel/auth is at 4.0.1.\n\
             orbel/framework goes from 4.0.0 to 4.0.2.\n\
             migrations/{rate_limits} is written. orbel start creates its table.\n\
             The files for AI tools: 5 added, 0 updated, 0 deleted.\n"
        )
    );
    assert_eq!(
        project.read("composer.log"),
        "composer update orbel/* --with-all-dependencies --no-interaction\n"
    );
}

#[test]
fn a_file_of_the_person_stays_as_it_is() {
    let project = project();

    project.answer(&["update"]);

    assert_eq!(
        project.read("migrations/20270101_000000_create_locks.sql"),
        "-- Mine.\n"
    );
}

#[test]
fn a_second_update_has_nothing_to_write() {
    let project = project();
    project.answer(&["update"]);

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer,
        "orbel/auth is at 4.0.1.\n\
         orbel/framework is at 4.0.2.\n\
         The files for AI tools: nothing to change.\n"
    );
    assert_eq!(project.migrations().len(), 2);
}

#[test]
fn an_older_project_reaches_a_version_that_the_command_knows() {
    let project = project();
    project.write("composer.lock", &packages(&[("orbel/framework", "3.7.0")]));

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 0, "{answer}");
}

#[test]
fn takes_no_word() {
    let (code, answer) = project().answer(&["update", "orbel/auth"]);

    assert_eq!(code, 2);
    assert_eq!(answer, "Write only: orbel update\n");
}
