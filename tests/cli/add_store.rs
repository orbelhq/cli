use std::os::unix::fs::symlink;
use std::process::Command;

use crate::sandbox::{Sandbox, text};

const EXAMPLE: &str = "# Your settings.\nPORT=8000\n";

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(".env.example", EXAMPLE);

    for table in ["idempotency_keys", "cache"] {
        project.write(
            &format!("vendor/orbel/framework/migrations/create_{table}.sql"),
            "CREATE TABLE example (id INT);\n",
        );
    }

    project
}

/// The exit code, then what the command says.
fn add(project: &Sandbox, words: &[&str]) -> (i32, String) {
    let output = project
        .orbel(&[&["add"], words].concat())
        .env_remove("REDIS_URL")
        .output()
        .unwrap();

    (
        output.status.code().unwrap(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

#[test]
fn writes_the_table_and_the_setting_of_each_part() {
    for (part, table, setting) in [
        ("idempotency", "idempotency_keys", "IDEMPOTENCY_STORE"),
        ("cache", "cache", "CACHE_STORE"),
    ] {
        let project = project();

        let (code, answer) = add(&project, &[part]);

        assert_eq!(code, 0);
        assert!(answer.contains(&format!("_create_{table}.sql is written.")));
        assert!(answer.contains(&format!("{setting}=database is in .env.example.")));
        assert!(!answer.contains("REDIS_URL"));
        assert_eq!(
            project.read(".env.example"),
            format!("{EXAMPLE}{setting}=database\n")
        );
    }
}

#[test]
fn redis_needs_no_table() {
    let project = project();

    let (code, answer) = add(&project, &["cache", "--store", "redis"]);

    assert_eq!(code, 0);
    assert!(answer.contains("REDIS_URL is missing."));
    assert!(!project.path("migrations").exists());
    assert_eq!(
        project.read(".env.example"),
        format!("{EXAMPLE}CACHE_STORE=redis\n")
    );
}

#[test]
fn an_empty_address_of_redis_is_missing() {
    for file in [".env", ".env.example"] {
        let project = project();
        project.write(file, "REDIS_URL=\n");

        let (_, answer) = add(&project, &["cache", "--store", "redis"]);

        assert!(answer.contains("REDIS_URL is missing."), "{file}");
    }
}

#[test]
fn does_not_ask_for_redis_when_the_project_has_its_address() {
    for file in [".env", ".env.example"] {
        let project = project();
        project.write(file, "REDIS_URL=redis://localhost:6379\n");

        let (code, answer) = add(&project, &["cache", "--store", "redis"]);

        assert_eq!(code, 0);
        assert!(!answer.contains("is missing"), "{file}");
    }
}

#[test]
fn never_changes_the_store_that_the_project_chose() {
    for (first, second) in [
        (&["cache"][..], &["cache"][..]),
        (&["cache"], &["cache", "--store", "redis"]),
        (&["cache", "--store", "redis"], &["cache"]),
    ] {
        let project = project();
        add(&project, first);
        let example = project.read(".env.example");
        let has_table = project.path("migrations").exists();

        let (code, answer) = add(&project, second);

        assert_eq!(code, 1);
        assert!(answer.contains(".env.example already says CACHE_STORE="));
        assert_eq!(project.read(".env.example"), example);
        assert_eq!(project.path("migrations").exists(), has_table);
    }
}

#[test]
fn refuses_when_the_machine_has_a_value_that_start_would_keep() {
    for value in ["redis", ""] {
        let project = project();
        project.write(".env", &format!("CACHE_STORE={value}\n"));

        let (code, answer) = add(&project, &["cache"]);

        assert_eq!(code, 1);
        assert!(answer.contains(&format!(".env already says CACHE_STORE={value}, so")));
        assert_eq!(project.read(".env.example"), EXAMPLE);
        assert!(!project.path("migrations").exists());
    }
}

#[test]
fn accepts_the_same_store_on_the_machine() {
    let project = project();
    project.write(".env", "CACHE_STORE=database\n");

    assert_eq!(add(&project, &["cache"]).0, 0);
    assert_eq!(
        project.read(".env.example"),
        format!("{EXAMPLE}CACHE_STORE=database\n")
    );
}

#[test]
fn an_empty_setting_of_the_example_receives_the_store() {
    let project = project();
    project.write(".env.example", "CACHE_STORE=\n");

    assert_eq!(add(&project, &["cache"]).0, 0);
    assert_eq!(project.read(".env.example"), "CACHE_STORE=database\n");
}

#[test]
fn never_takes_a_table_of_the_project_for_its_own() {
    let project = project();
    let mine = "migrations/20260101_000000_create_cache.sql";
    project.write(mine, "-- Mine.");

    let (code, answer) = add(&project, &["cache"]);

    assert_eq!(code, 1);
    assert!(answer.contains(&format!("The table cache is already in {mine}")));
    assert_eq!(project.read(".env.example"), EXAMPLE);
}

#[test]
fn a_second_run_writes_only_the_table_that_is_missing() {
    let project = project();
    let example = "CACHE_STORE=database\n";
    project.write(".env.example", example);

    let (code, answer) = add(&project, &["cache"]);

    assert_eq!(code, 0);
    assert!(answer.contains("_create_cache.sql is written."));
    assert!(!answer.contains("CACHE_STORE"));
    assert_eq!(project.read(".env.example"), example);
}

#[test]
fn the_same_command_finishes_what_was_stopped_halfway() {
    let project = project();
    project.write(
        ".env.example",
        &"# Too long for the limit of the first run.\n".repeat(100),
    );

    let stopped = Command::new("sh")
        .args(["-c", "ulimit -f 1; exec \"$0\" add cache"])
        .arg(env!("CARGO_BIN_EXE_orbel"))
        .current_dir(project.path(""))
        .status()
        .unwrap();

    assert!(!stopped.success());
    assert!(
        add(&project, &["cache"])
            .1
            .contains("_create_cache.sql is written.")
    );
}

#[test]
fn a_core_without_the_table_changes_no_setting() {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(".env.example", EXAMPLE);

    assert_eq!(add(&project, &["cache"]).0, 1);
    assert_eq!(project.read(".env.example"), EXAMPLE);
}

#[test]
fn writes_nothing_when_the_settings_are_a_link() {
    let project = Sandbox::with_program("4.0.0", "");
    let elsewhere = project_with_settings_elsewhere(&project);

    let (code, answer) = add(&project, &["cache", "--store", "redis"]);

    assert_eq!(code, 1);
    assert!(answer.contains(".env.example is a link"));
    assert_eq!(elsewhere.read(".env.example"), EXAMPLE);
}

fn project_with_settings_elsewhere(project: &Sandbox) -> Sandbox {
    let elsewhere = Sandbox::with_program("4.0.0", "");
    elsewhere.write(".env.example", EXAMPLE);
    symlink(elsewhere.path(".env.example"), project.path(".env.example")).unwrap();

    elsewhere
}

#[test]
fn an_unknown_store_gives_the_lines_to_write() {
    let project = project();

    for words in [
        &["cache", "--store", "files"][..],
        &["cache", "--store"],
        &["cache", "redis"],
        &["jobs", "--store", "redis"],
    ] {
        let (code, answer) = add(&project, words);

        assert_eq!(code, 2);
        assert!(answer.contains("orbel add cache --store redis"));
    }
}
