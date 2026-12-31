mod refusals;

use crate::add_store::add;
use crate::sandbox::Sandbox;

const CORE_TABLES: [&str; 6] = [
    "user_sessions",
    "session_revocations",
    "session_store",
    "pending_sign_ins",
    "mfa_enrollments",
    "background_jobs",
];
const COMPOSER: &str = r#"#!/bin/sh
echo "composer $*" >> composer.log
echo 'Installing.'
mkdir -p vendor/orbel && cp -R registry/auth vendor/orbel/auth
echo '{"require": {"orbel/framework": "4", "orbel/auth": "4"}}' > composer.json
"#;
const USER: &str = "<?php\nnamespace App\\Users\\Domain;\nuse App\\Users\\Domain\\Role;\n";
const USER_TEST: &str = "<?php\nnamespace App\\Tests\\Users;\nuse App\\Users\\Domain\\User;\n";

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write_program("vendor/bin/composer", COMPOSER);

    for table in CORE_TABLES {
        project.write(
            &format!("vendor/orbel/framework/src/Persistence/Migration/stubs/create_{table}.sql"),
            &format!("CREATE TABLE {table} (id TEXT);\n"),
        );
    }
    for (file, text) in [
        ("create_otps.sql", "CREATE TABLE otps (id TEXT);\n"),
        (
            "project/migrations/create_users.sql",
            "CREATE TABLE users (id TEXT);\n",
        ),
        ("project/src/Users/Domain/User.php", USER),
        ("project/src/Users/EntryPoints/SignInMethods.php", "<?php\n"),
        ("project/tests/Users/UserTest.php", USER_TEST),
    ] {
        project.write(&format!("registry/auth/stubs/{file}"), text);
    }

    project
}

fn tables(project: &Sandbox) -> Vec<String> {
    let names = project.migrations().into_iter();
    let mut tables: Vec<_> = names
        .filter_map(|name| Some(name.split_once("_create_")?.1.replace(".sql", "")))
        .collect();
    tables.sort();

    tables
}

#[test]
fn installs_the_package_and_writes_the_users() {
    let project = project();

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read("composer.log"),
        "composer require --no-interaction orbel/auth\n"
    );
    assert_eq!(project.read("src/Users/Domain/User.php"), USER);
    assert_eq!(project.read("tests/Users/UserTest.php"), USER_TEST);
    let mut expected = [&CORE_TABLES[..], &["otps", "users"]].concat();
    expected.sort_unstable();
    assert_eq!(tables(&project), expected);
    assert!(answer.starts_with("Installing.\nsrc/Users and tests/Users are written:"));
    assert!(answer.ends_with("orbel run CreateUser email=you@example.com role=admin\n"));
}

#[test]
fn gives_the_domain_the_name_that_the_person_chose() {
    let project = project();

    assert_eq!(add(&project, &["auth", "--domain", "Iam"]).0, 0);

    assert_eq!(
        project.read("src/Iam/Domain/User.php"),
        USER.replace("Users", "Iam")
    );
    assert_eq!(
        project.read("tests/Iam/UserTest.php"),
        USER_TEST.replace("Users", "Iam")
    );
    assert!(!project.path("src/Users").exists());
}

#[test]
fn keeps_the_tables_that_the_project_already_has() {
    let project = project();
    project.write(
        "migrations/20260101_000000_create_background_jobs.sql",
        "-- Mine.",
    );

    assert_eq!(add(&project, &["auth"]).0, 0);

    assert_eq!(tables(&project).len(), CORE_TABLES.len() + 2);
}

#[test]
fn does_not_install_the_package_twice() {
    let project = project();
    assert!(
        project
            .in_the_project("composer", &[])
            .status()
            .unwrap()
            .success()
    );

    assert_eq!(add(&project, &["auth"]).0, 0);

    assert_eq!(project.read("composer.log").lines().count(), 1);
}
