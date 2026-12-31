use std::fs;
use std::os::unix::fs::symlink;

use crate::sandbox::{Sandbox, text};

const STUB: &str =
    "CREATE TABLE background_jobs (id INT);\nCREATE INDEX due ON background_jobs (id);\n";

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(
        "vendor/orbel/framework/src/Persistence/Migration/stubs/create_background_jobs.sql",
        STUB,
    );

    project
}

/// The exit code, then what the command says.
fn add(project: &Sandbox, name: &str) -> (i32, String) {
    let output = project.orbel(&["add", name]).output().unwrap();

    (
        output.status.code().unwrap(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

fn migrations(project: &Sandbox) -> Vec<String> {
    fs::read_dir(project.path("migrations"))
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn copies_the_migration_of_the_installed_core_with_the_date_before_its_name() {
    let project = project();

    let (code, answer) = add(&project, "jobs");

    let names = migrations(&project);
    let (date, name) = names[0].split_at("20261229_203000".len());
    assert_eq!((code, name), (0, "_create_background_jobs.sql"));
    assert!(date.starts_with("20") && date.as_bytes()[8] == b'_');
    assert_eq!(project.read(&format!("migrations/{}", names[0])), STUB);
    assert!(answer.contains(&names[0]));
}

#[test]
fn a_second_time_writes_nothing() {
    let project = project();
    add(&project, "jobs");

    let (code, answer) = add(&project, "jobs");

    assert_eq!(code, 1);
    assert!(answer.contains("The table background_jobs is already in migrations/20"));
    assert_eq!(migrations(&project).len(), 1);
}

#[test]
fn never_adds_a_second_file_for_a_table_of_the_project() {
    let project = project();
    let mine = "20260101_000000_create_background_jobs.sql";
    project.write(&format!("migrations/{mine}"), "-- Mine.");

    let (code, answer) = add(&project, "jobs");

    assert_eq!(code, 1);
    assert!(answer.contains(&format!("already in migrations/{mine}")));
    assert_eq!(migrations(&project), [mine]);
}

#[test]
fn a_core_without_this_table_is_too_old() {
    let (code, answer) = add(&project(), "feature-flags");

    assert_eq!(code, 1);
    assert!(answer.contains("Run: orbel update"));
}

#[test]
fn adds_the_table_of_each_part_that_has_only_one() {
    for (part, table) in [
        ("feature-flags", "feature_flags"),
        ("files", "stored_files"),
        ("webhooks", "received_webhooks"),
        ("push", "push_devices"),
    ] {
        let project = project();
        let stub = format!("CREATE TABLE {table} (id TEXT);\n");
        project.write(
            &format!("vendor/orbel/framework/src/Persistence/Migration/stubs/create_{table}.sql"),
            &stub,
        );

        assert_eq!(add(&project, part).0, 0, "{part}");

        let names = migrations(&project);
        assert_eq!(names.len(), 1, "{part}");
        assert!(names[0].ends_with(&format!("_create_{table}.sql")));
        assert_eq!(project.read(&format!("migrations/{}", names[0])), stub);
    }
}

#[test]
fn a_project_for_one_database_receives_the_file_in_the_folder_of_this_database() {
    for database in ["postgresql", "mysql", "sqlite"] {
        let project = project();
        let folder = format!("migrations/{database}");
        project.write(&format!("{folder}/20260101_000000_create_shop.sql"), "");

        let (code, answer) = add(&project, "jobs");

        assert_eq!(code, 0);
        assert!(answer.starts_with(&format!("{folder}/20")));
        assert_eq!(migrations(&project), [database]);
    }
}

#[test]
fn finds_the_file_of_a_table_outside_the_folder_of_the_database() {
    let project = project();
    let mine = "migrations/20260101_000000_create_background_jobs.sql";
    project.write(mine, "");
    fs::create_dir(project.path("migrations/sqlite")).unwrap();

    let (code, answer) = add(&project, "jobs");

    assert_eq!(code, 1);
    assert!(answer.contains(mine));
}

#[test]
fn never_writes_through_a_link() {
    let project = project();
    let elsewhere = Sandbox::with_program("4.0.0", "");
    fs::create_dir(elsewhere.path("migrations")).unwrap();
    symlink(elsewhere.path("migrations"), project.path("migrations")).unwrap();

    assert_eq!(add(&project, "jobs").0, 1);
    assert_eq!(migrations(&elsewhere), [""; 0]);
}

#[test]
fn sends_a_docker_service_to_its_command() {
    let (code, answer) = add(&project(), "redis");

    assert_eq!(code, 2);
    assert!(answer.contains("Run: orbel docker add redis"));
}

#[test]
fn an_unknown_name_gives_the_names_that_exist() {
    let (code, answer) = add(&project(), "queue");

    assert_eq!(code, 2);
    assert!(answer.contains("orbel add jobs\norbel add feature-flags"));
}
