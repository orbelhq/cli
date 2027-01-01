mod copy;
mod copy_failures;
mod failures;
mod methods;
mod refusals;
mod sign_in_methods_file;

use crate::add_store::add;
use crate::sandbox::Sandbox;

pub(crate) const CORE_TABLES: [&str; 6] = [
    "user_sessions",
    "session_revocations",
    "session_store",
    "pending_sign_ins",
    "mfa_enrollments",
    "background_jobs",
];
pub(crate) const COMPOSER: &str = r#"#!/bin/sh
echo "composer $*" >> composer.log
echo 'Installing.'
mkdir -p vendor/orbel && cp -R registry/auth vendor/orbel/auth
echo '{"require": {"orbel/framework": "4", "orbel/auth": "4"}}' > composer.json
mkdir -p vendor/composer
echo '{"packages": [{"name": "orbel/auth", "version": "v4.0.1"}]}' > vendor/composer/installed.json
"#;
const USER: &str = "<?php\nnamespace App\\Users\\Domain;\nuse App\\Users\\Domain\\Role;\n";
const SIGN_IN_METHODS: &str = "<?php\n\nuse Orbel\\SignIn\\SignInMethod;\n";
const USER_TEST: &str = "<?php\nnamespace App\\Tests\\Users;\nuse App\\Users\\Domain\\User;\n";
pub(crate) const FILES_OF_THE_PACKAGE: [(&str, &str); 13] = [
    ("create_otps.sql", "CREATE TABLE otps (id TEXT);\n"),
    (
        "project/migrations/create_users.sql",
        "CREATE TABLE users (id TEXT);\n",
    ),
    ("project/src/Users/Domain/User.php", USER),
    (
        "create_authenticators.sql",
        "CREATE TABLE authenticators (id TEXT);\n",
    ),
    (
        "create_recovery_codes.sql",
        "CREATE TABLE recovery_codes (id TEXT);\n",
    ),
    ("create_passkeys.sql", "CREATE TABLE passkeys (id TEXT);\n"),
    (
        "create_passkey_challenges.sql",
        "CREATE TABLE passkey_challenges (id TEXT);\n",
    ),
    ("create_pins.sql", "CREATE TABLE pins (id TEXT);\n"),
    (
        "create_user_phones.sql",
        "CREATE TABLE user_phones (id TEXT);\n",
    ),
    (
        "create_account_links.sql",
        "CREATE TABLE account_links (id TEXT);\n",
    ),
    (
        "create_id_token_nonces.sql",
        "CREATE TABLE id_token_nonces (id TEXT);\n",
    ),
    (
        "project/src/Users/EntryPoints/SignInMethods.php",
        SIGN_IN_METHODS,
    ),
    ("project/tests/Users/UserTest.php", USER_TEST),
];

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write_program("vendor/bin/composer", COMPOSER);

    for table in CORE_TABLES {
        project.write(
            &format!("vendor/orbel/framework/src/Persistence/Migration/stubs/create_{table}.sql"),
            &format!("CREATE TABLE {table} (id TEXT);\n"),
        );
    }
    for (file, text) in FILES_OF_THE_PACKAGE {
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
        "composer require --no-interaction orbel/auth:^4.0@beta\n"
    );
    assert_eq!(project.read("src/Users/Domain/User.php"), USER);
    assert_eq!(project.read("tests/Users/UserTest.php"), USER_TEST);
    let mut expected = [&CORE_TABLES[..], &["otps", "users"]].concat();
    expected.sort_unstable();
    assert_eq!(tables(&project), expected);
    let names = project.root.read_dir().unwrap();
    let mut names = names.map(|entry| entry.unwrap().file_name());
    assert!(!names.any(|name| name.to_string_lossy().starts_with(".orbel")));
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
fn keeps_and_names_the_tables_that_the_project_already_has() {
    for table in ["users", "otps", "user_sessions", "background_jobs"] {
        let project = project();
        let mine = format!("migrations/20260101_000000_create_{table}.sql");
        project.write(&mine, "-- Mine.");

        let (code, answer) = add(&project, &["auth"]);

        assert_eq!(code, 0);
        assert!(answer.contains(&format!(
            "The table {table} is already in {mine}, so this file stays as it is."
        )));
        assert_eq!(project.read(&mine), "-- Mine.");
        assert_eq!(tables(&project).len(), CORE_TABLES.len() + 2);
    }
}

#[test]
fn does_not_install_the_package_twice() {
    let project = project();
    let installed = project.in_the_project("composer", &[]).status();
    assert!(installed.unwrap().success());

    assert_eq!(add(&project, &["auth"]).0, 0);

    assert_eq!(project.read("composer.log").lines().count(), 1);
}

#[test]
fn installs_a_package_that_is_only_half_there() {
    let folder_only = project();
    folder_only.write("vendor/orbel/auth/README.md", "Old.");
    let line_only = project();
    line_only.write(
        "composer.json",
        r#"{"require": {"orbel/framework": "4", "orbel/auth": "4"}}"#,
    );

    for project in [folder_only, line_only] {
        add(&project, &["auth"]);

        assert_eq!(project.read("composer.log").lines().count(), 1);
    }
}

#[test]
fn notes_the_version_of_the_copied_code_beside_the_others() {
    let project = project();
    project.write(
        "copied-code.json",
        r#"{"src/Billing": {"package": "a/b", "by": "me"}}"#,
    );

    let (_, answer) = add(&project, &["auth", "--domain", "Iam"]);

    assert!(
        answer.contains(
            "copied-code.json is written: src/Iam comes from orbel/auth 4.0.1.\nNow start"
        )
    );
    assert_eq!(
        project.read("copied-code.json"),
        r#"{
  "src/Billing": {
    "by": "me",
    "package": "a/b"
  },
  "src/Iam": {
    "package": "orbel/auth",
    "version": "4.0.1"
  }
}
"#
    );
}

#[test]
fn works_from_a_folder_of_the_project() {
    let project = project();
    let mut command = project.orbel(&["add", "auth"]);

    let status = command.current_dir(project.path("src/Orders")).status();

    assert!(status.unwrap().success());
    assert!(project.path("src/Users/Domain/User.php").exists());
}
