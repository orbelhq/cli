use std::fs;
use std::os::unix::fs::symlink;

use super::{SESSIONS, make_domain, project};
use crate::sandbox::Sandbox;

const FORBIDDEN_NAMES: [(&[&str], &str); 18] = [
    (&["invoice"], "first a capital letter"),
    (&["../Invoice"], "letters and digits"),
    (&["Invoices"], "\"Invoices\" looks like several"),
    (&["Class"], "PHP keeps the word Class"),
    (&["OrderManager"], "The word Manager does not say"),
    (&["MANAGER"], "The word MANAGER does not say"),
    (&["Datum", "--plural", "Data"], "The word Data does not say"),
    (&["Owner"], "another class named Owner"),
    (&["OwnerId"], "another class named OwnerId"),
    (&["OWNER"], "another class named OWNER"),
    (&["AggregateRoot"], "another class named AggregateRoot"),
    (&["SqliteThing"], "keeps the word sqlite_things"),
    (&["Order", "--plural", "Order"], "keeps the word order"),
    (&["Group"], "A database keeps the word groups"),
    (
        &["Value", "--plural", "Shared"],
        "src/Shared/ holds only Domain/",
    ),
    (
        &["Person", "--plural", "people"],
        "\"people\" cannot be a name",
    ),
    (&["Invoice", "--plural"], "Write one of these lines:"),
    (&[], "Write one of these lines:"),
];

/// Nothing is there but what the project already had.
fn assert_nothing_is_written(project: &Sandbox) {
    let hidden = fs::read_dir(project.path(".")).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".orbel-")
    });

    assert!(!hidden, "the prepared files stayed");
    assert!(!project.path("src/Invoices").exists());
    assert_eq!(project.migrations().len(), 1);
}

#[test]
fn refuses_a_name_that_cannot_work() {
    let project = project();

    for (words, reason) in FORBIDDEN_NAMES {
        let (code, answer) = make_domain(&project, words);

        assert_eq!(code, 2, "{words:?}: {answer}");
        assert!(answer.contains(reason), "{words:?}: {answer}");
    }
    assert_nothing_is_written(&project);
}

#[test]
fn accepts_a_table_of_fifty_characters_and_refuses_one_more() {
    let project = project();
    let longest = format!("I{}", "n".repeat(48));

    assert_eq!(make_domain(&project, &[&format!("{longest}n")]).0, 2);
    assert_eq!(make_domain(&project, &[&longest]).0, 0);

    let too_long = "I".repeat(51);
    let (code, answer) = make_domain(&project, &[&too_long, "--plural", "Items"]);
    assert_eq!(code, 2);
    assert!(answer.contains("50 characters at most"), "{answer}");
}

#[test]
fn refuses_a_name_that_orbel_uses() {
    let project = project();
    project.write(
        "vendor/orbel/framework/src/Persistence/Migration/stubs/create_api_keys.sql",
        "",
    );

    for (name, table) in [
        ("ApiKey", "api_keys"),
        ("Session", "sessions"),
        ("Device", "devices"),
        ("Migration", "migrations"),
        ("Otp", "otps"),
        ("RecoveryCode", "recovery_codes"),
    ] {
        let (code, answer) = make_domain(&project, &[name]);

        assert_eq!(code, 1);
        assert!(answer.starts_with(&format!("Orbel already uses the name {table}")));
    }
    assert_nothing_is_written(&project);
}

#[test]
fn leaves_the_users_to_the_command_that_writes_them() {
    let project = project();

    for words in [&["User"][..], &["User", "--plural", "Members"]] {
        let (code, answer) = make_domain(&project, words);

        assert_eq!(code, 1);
        assert!(answer.ends_with("Run: orbel add auth\n"), "{answer}");
    }
    assert_nothing_is_written(&project);
}

#[test]
fn names_the_users_that_are_already_there() {
    let project = project();
    project.write("src/Users/Application/Team/CreateUser.php", "<?php");

    assert_eq!(
        make_domain(&project, &["User"]).1,
        "src/Users is already there, so nothing was written.\n"
    );
    assert_eq!(
        make_domain(&project, &["User", "--plural", "Members"]).1,
        "The project already has CreateUser, in src/Users/Application/Team/CreateUser.php, so \
         nothing was written. Give another name.\n"
    );
}

#[test]
fn a_second_time_writes_nothing() {
    let project = project();
    make_domain(&project, &["Invoice"]);
    project.write("src/Invoices/Domain/Invoice.php", "<?php // Mine.");

    let (code, answer) = make_domain(&project, &["Invoice"]);

    assert_eq!(
        (code, answer.as_str()),
        (
            1,
            "src/Invoices is already there, so nothing was written.\n"
        )
    );
    assert_eq!(
        project.read("src/Invoices/Domain/Invoice.php"),
        "<?php // Mine."
    );
    assert_eq!(project.migrations().len(), 2);
}

#[test]
fn keeps_the_table_and_the_tests_that_are_already_there() {
    for (file, reason) in [
        ("tests/Invoices/Mine.php", "tests/Invoices is already there"),
        (
            "migrations/20260101_000000_create_invoices.sql",
            "The table invoices is already in",
        ),
    ] {
        let project = project();
        project.write(file, "Mine.");

        let (code, answer) = make_domain(&project, &["Invoice"]);

        assert_eq!(code, 1);
        assert!(answer.starts_with(reason), "{answer}");
        assert!(!project.path("src/Invoices").exists());
        assert_eq!(project.read(file), "Mine.");
    }
}

#[test]
fn never_writes_through_a_link() {
    for folder in ["src", "tests", "migrations"] {
        let project = Sandbox::with_program("4.0.0", "");
        fs::create_dir(project.path("elsewhere")).unwrap();
        if project.path(folder).exists() {
            fs::rename(project.path(folder), project.path("before")).unwrap();
        }
        symlink(project.path("elsewhere"), project.path(folder)).unwrap();

        let (code, answer) = make_domain(&project, &["Invoice"]);

        assert_eq!(code, 1, "{folder}");
        assert!(answer.contains(" link"), "{answer}");
        assert_eq!(fs::read_dir(project.path("elsewhere")).unwrap().count(), 0);
    }
}

#[test]
fn takes_everything_back_when_a_folder_cannot_be_written() {
    let project = project();
    project.write("tests", "Not a folder.");

    let (code, answer) = make_domain(&project, &["Invoice"]);

    assert_eq!(code, 1);
    assert!(answer.contains("Cannot write tests/Invoices"), "{answer}");
    assert_nothing_is_written(&project);
    assert!(project.path(SESSIONS).exists());
}
