use std::fs;
use std::os::unix::fs::symlink;

use crate::sandbox::{Sandbox, text};

const MODEL: &str =
    "CREATE TABLE background_jobs (id INT);\nCREATE INDEX due ON background_jobs (id);\n";

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(
        "vendor/orbel/framework/migrations/create_background_jobs.sql",
        MODEL,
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
    assert_eq!(project.read(&format!("migrations/{}", names[0])), MODEL);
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
fn never_takes_the_name_of_a_table_of_the_project() {
    let project = project();
    let mine = "20260101_000000_create_shop.sql";
    project.write(
        &format!("migrations/{mine}"),
        "CREATE TABLE orders (id INT); CREATE TABLE Background_Jobs (id INT);",
    );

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
fn writes_nothing_when_the_project_keeps_the_migrations_of_one_database() {
    let project = project();
    project.write("migrations/postgresql/20260101_000000_create_shop.sql", "");

    let (code, answer) = add(&project, "jobs");

    assert_eq!(code, 1);
    assert!(answer.contains("migrations/postgresql"));
    assert_eq!(migrations(&project), ["postgresql"]);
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

#[test]
fn a_file_that_nobody_can_read_stops_the_command() {
    let project = project();
    let mine = "20260101_000000_create_shop.sql";
    project.write(
        &format!("migrations/{mine}"),
        "INSERT INTO notes VALUES ('it",
    );

    let (code, answer) = add(&project, "jobs");

    assert_eq!(code, 1);
    assert!(answer.contains(&format!("may be in migrations/{mine}")));
    assert_eq!(migrations(&project), [mine]);
}

#[test]
fn reads_only_the_migrations() {
    let project = project();
    project.write("migrations/notes.md", "It's not SQL.");

    assert_eq!(add(&project, "jobs").0, 0);
}
