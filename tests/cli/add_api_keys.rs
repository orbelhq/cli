use std::fs;

use crate::add_store::{EXAMPLE, add};
use crate::sandbox::Sandbox;

const TABLES: [&str; 2] = ["api_keys", "signature_nonces"];

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(".env.example", EXAMPLE);

    for table in TABLES {
        project.write(
            &format!("vendor/orbel/framework/src/Persistence/Migration/stubs/create_{table}.sql"),
            &format!("CREATE TABLE {table} (id TEXT);\n"),
        );
    }

    project
}

fn migrations(project: &Sandbox) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(project.path("migrations"))
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();

    names
}

fn assert_has_both_tables(project: &Sandbox) {
    let names = migrations(project);

    assert_eq!(names.len(), TABLES.len(), "{names:?}");
    for (name, table) in names.iter().zip(TABLES) {
        assert!(name.ends_with(&format!("_create_{table}.sql")), "{name}");
    }
}

#[test]
fn writes_the_two_tables_and_a_prefix_that_the_core_accepts() {
    let project = project();

    let (code, answer) = add(&project, &["api-keys"]);

    let folder = project.root.file_name().unwrap().to_string_lossy();
    let letters: String = folder.replace('-', "").chars().take(20).collect();
    let line = format!("API_KEY_PREFIX={letters}");
    assert_eq!(code, 0);
    assert!(answer.starts_with(&format!("{line} is in .env.example.")));
    assert_eq!(answer.matches("is written.").count(), 2);
    assert_eq!(project.read(".env.example"), format!("{EXAMPLE}{line}\n"));
    assert_has_both_tables(&project);
}

#[test]
fn a_second_time_writes_nothing() {
    let project = project();
    add(&project, &["api-keys"]);
    let example = project.read(".env.example");

    let (code, answer) = add(&project, &["api-keys"]);

    assert_eq!(code, 1);
    assert!(answer.contains(".env.example already says API_KEY_PREFIX="));
    assert_eq!(project.read(".env.example"), example);
    assert_has_both_tables(&project);
}

#[test]
fn keeps_the_prefix_that_the_person_chose() {
    for (file, text) in [
        (".env.example", "API_KEY_PREFIX=acme\n"),
        (".env", "API_KEY_PREFIX=acme\n"),
    ] {
        let project = project();
        project.write(file, text);

        assert_eq!(add(&project, &["api-keys"]).0, 0, "{file}");

        assert_eq!(project.read(file), text);
        assert!(
            project
                .read(".env.example")
                .contains("API_KEY_PREFIX=acme\n")
        );
        assert_has_both_tables(&project);
    }
}

#[test]
fn finishes_what_an_interrupted_run_began() {
    let project = project();
    project.write(".env.example", "API_KEY_PREFIX=acme\n");
    let first = "migrations/20260101_000000_create_api_keys.sql";
    project.write(first, "-- Mine.");

    let (code, answer) = add(&project, &["api-keys"]);

    assert_eq!(code, 0);
    assert_eq!(answer.matches("is written.").count(), 1);
    assert!(!answer.contains(".env.example"));
    assert_eq!(project.read(first), "-- Mine.");
    assert_has_both_tables(&project);
}

#[test]
fn gives_a_prefix_to_a_project_that_has_the_tables() {
    let project = project();
    add(&project, &["api-keys"]);
    project.write(".env.example", EXAMPLE);

    let (code, answer) = add(&project, &["api-keys"]);

    assert_eq!(code, 0);
    assert!(!answer.contains("is written."));
    assert!(project.read(".env.example").contains("API_KEY_PREFIX="));
    assert_has_both_tables(&project);
}

#[test]
fn a_machine_can_have_its_own_prefix() {
    let project = project();
    project.write(".env.example", "API_KEY_PREFIX=acme\n");
    project.write(".env", "API_KEY_PREFIX=acmelocal\n");

    assert_eq!(add(&project, &["api-keys"]).0, 0);

    assert_eq!(project.read(".env.example"), "API_KEY_PREFIX=acme\n");
    assert_has_both_tables(&project);
}

#[test]
fn writes_nothing_beside_a_prefix_that_the_core_refuses() {
    let good = "API_KEY_PREFIX=acme\n";

    for (example, local, value) in [
        ("", "API_KEY_PREFIX=Acme-Shop\n", "Acme-Shop"),
        ("", "API_KEY_PREFIX=\n", ""),
        (good, "API_KEY_PREFIX=Bad\n", "Bad"),
        ("API_KEY_PREFIX=Bad\n", good, "Bad"),
    ] {
        let project = project();
        project.write(".env.example", example);
        project.write(".env", local);

        let (code, answer) = add(&project, &["api-keys"]);

        let refusal = format!(
            "API_KEY_PREFIX is \"{value}\". \
             Write 2 to 20 lowercase letters or digits, first a letter."
        );
        assert_eq!(code, 1);
        assert!(answer.contains(&refusal), "{answer}");
        assert_eq!(project.read(".env.example"), example);
        assert_eq!(migrations(&project), Vec::<String>::new());
    }
}

#[test]
fn takes_no_option() {
    let (code, answer) = add(&project(), &["api-keys", "--store", "redis"]);

    assert_eq!(code, 2);
    assert!(answer.contains("\norbel add api-keys\n"));
}
