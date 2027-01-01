use std::fs;

use crate::add_mcp::install;
use crate::sandbox::{Sandbox, text};

const SHOWS_WHAT_IT_RECEIVES: &str =
    "echo \"$@\"; echo \"$DATABASE_URL $PORT\"; echo wrong >&2; exit 3";

#[test]
fn the_program_receives_the_arguments_and_the_settings() {
    let project = Sandbox::with_program("4.0.0", SHOWS_WHAT_IT_RECEIVES);
    project.write(".env", "DATABASE_URL=sqlite:data/app.db\nPORT=8000\n");

    let output = project
        .orbel(&["run", "CreateUser", "name=Ada Lovelace"])
        .env("PORT", "9000")
        .output()
        .unwrap();

    assert_eq!(
        text(&output.stdout),
        "run CreateUser name=Ada Lovelace\nsqlite:data/app.db 9000\n"
    );
    assert_eq!(text(&output.stderr), "wrong\n");
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn a_command_runs_before_the_person_writes_the_address_for_an_ai() {
    let project = Sandbox::with_program("4.0.0", "echo \"$PUBLIC_URL\"");
    install(&project, &["jwt", "mcp"]);

    for (settings, address) in [
        ("PUBLIC_URL=\n", "http://localhost:8000\n"),
        ("PUBLIC_URL=\nPORT=3000\n", "http://localhost:3000\n"),
        (
            "PUBLIC_URL=https://a.example.com\n",
            "https://a.example.com\n",
        ),
    ] {
        project.write(".env", settings);

        let output = project.orbel(&["jobs"]).output().unwrap();

        assert_eq!(text(&output.stdout), address);
    }
}

#[test]
fn the_project_is_found_from_a_folder_inside_it() {
    let project = Sandbox::with_program("4.0.0", "pwd");

    let output = project
        .orbel(&["jobs"])
        .current_dir(project.path("src/Orders"))
        .output()
        .unwrap();

    assert_eq!(
        text(&output.stdout).trim(),
        fs::canonicalize(&project.root).unwrap().to_string_lossy()
    );
}

#[test]
fn only_start_creates_the_settings_and_the_database() {
    let project = Sandbox::with_program("4.0.0", "exit 0");
    project.write(".env.example", "DATABASE_URL=sqlite:data/app.db\n");

    assert!(project.orbel(&["migrate"]).status().unwrap().success());

    assert!(!project.path(".env").exists());
    assert!(!project.path("data").exists());
}

#[test]
fn the_tests_do_not_receive_the_settings_of_the_machine() {
    let project = Sandbox::with_program("4.0.0", "exit 0");
    project.write("vendor/bin/phpunit", "echo \"$1 [$DATABASE_URL]\"");
    project.write(".env", "DATABASE_URL=sqlite:data/app.db\n");

    let output = project.orbel(&["test", "--filter=Order"]).output().unwrap();

    assert_eq!(text(&output.stdout), "--filter=Order []\n");
}

#[test]
fn the_tests_run_with_apcu() {
    let project = Sandbox::with_program("4.0.0", "exit 0");
    project.write("vendor/bin/phpunit", "echo \"$PHP_SETTING\"");

    let output = project.orbel(&["test"]).output().unwrap();

    assert_eq!(text(&output.stdout), "apc.enable_cli=2\n");
}

#[test]
fn a_command_that_cannot_run_says_what_to_do() {
    let newer = Sandbox::with_program("4.1.0", "exit 0");
    let older = Sandbox::with_program("3.7.0", "exit 0");
    let bare = Sandbox::with_program("4.0.0", "exit 0");
    let elsewhere = Sandbox::with_program("4.0.0", "exit 0");
    fs::remove_dir_all(bare.path("vendor")).unwrap();
    fs::remove_file(elsewhere.path("composer.json")).unwrap();

    for (project, advice) in [
        (newer, "orbel self-update"),
        (older, "orbel update"),
        (bare, "composer install"),
        (elsewhere, "not in an Orbel project"),
    ] {
        let output = project.orbel(&["jobs"]).output().unwrap();

        assert_eq!(output.status.code(), Some(1));
        assert!(
            text(&output.stderr).contains(advice),
            "{}",
            text(&output.stderr)
        );
    }
}

#[test]
fn a_missing_tool_is_named_with_its_version_and_its_address() {
    let project = Sandbox::with_program("4.0.0", "exit 0");

    let output = project
        .orbel(&["jobs"])
        .env("PATH", "/nowhere")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    for part in [
        "FrankenPHP",
        "1.14",
        "https://github.com/php/frankenphp/releases",
    ] {
        assert!(text(&output.stderr).contains(part), "{part}");
    }
}

#[test]
fn orbel_alone_shows_the_commands_anywhere() {
    let project = Sandbox::with_program("9.0.0", "exit 0");

    let output = project.orbel(&[]).output().unwrap();

    assert!(output.status.success());
    assert!(text(&output.stdout).starts_with("orbel new "));
}
