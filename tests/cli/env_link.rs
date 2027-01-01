use std::os::unix::fs::symlink;

use crate::sandbox::{Sandbox, stop, wait_until};

const SCRIPT: &str = "echo \"$1 $PORT\" >> launches; [ \"$1\" = migrate ] || exec sleep 60";

/// The second folder holds the file that `.env` leads to.
fn project_with_a_link() -> (Sandbox, Sandbox) {
    let project = Sandbox::with_program("4.0.0", SCRIPT);
    let elsewhere = Sandbox::with_program("4.0.0", "");
    symlink(elsewhere.path("shared.env"), project.path(".env")).unwrap();

    (project, elsewhere)
}

#[test]
fn never_writes_through_a_link_that_leaves_the_project() {
    let (project, elsewhere) = project_with_a_link();
    elsewhere.write("shared.env", "AUTH_KEY=mine\n");

    let answer = project.failed_start();

    assert_eq!(elsewhere.read("shared.env"), "AUTH_KEY=mine\n");
    assert!(answer.contains("in a terminal: ENCRYPTION_KEY, WEBHOOK_SENDING_KEY."));
    assert!(!answer.contains("ENCRYPTION_KEY="));
    assert!(!project.read(".orbel/start.log").contains("ENCRYPTION_KEY="));
}

#[test]
fn never_creates_the_missing_file_of_a_link() {
    let (project, elsewhere) = project_with_a_link();

    let answer = project.failed_start();

    assert!(!elsewhere.path("shared.env").exists());
    assert!(
        answer.contains("AUTH_KEY, ENCRYPTION_KEY, ENVIRONMENT, OPENAPI, WEBHOOK_SENDING_KEY.")
    );
}

#[test]
fn reads_a_complete_file_through_a_link() {
    let (project, elsewhere) = project_with_a_link();
    elsewhere.write(
        "shared.env",
        "AUTH_KEY=mine\nENCRYPTION_KEY=mine\nWEBHOOK_SENDING_KEY=mine\nPORT=21600\n",
    );

    stop(project.start("launches", 3));

    assert!(project.read("launches").contains("serve 21600"));
}

#[test]
fn completes_a_file_of_the_project_through_a_link() {
    let project = Sandbox::with_program("4.0.0", SCRIPT);
    project.write("config/local.env", "PORT=21700\n");
    symlink("config/local.env", project.path(".env")).unwrap();

    stop(project.start("launches", 3));

    assert!(project.read("config/local.env").contains("ENCRYPTION_KEY="));
}

#[test]
fn a_terminal_shows_the_missing_lines() {
    let (project, elsewhere) = project_with_a_link();
    elsewhere.write("shared.env", "AUTH_KEY=mine\n");

    let screen = project.screen_of_orbel("start");

    assert!(
        screen
            .lines()
            .any(|line| line.starts_with("ENCRYPTION_KEY=")),
        "{screen:?}"
    );
    assert!(!project.read(".orbel/start.log").contains("ENCRYPTION_KEY="));
}

#[test]
fn starts_again_when_the_line_is_added_to_the_linked_file() {
    let (project, elsewhere) = project_with_a_link();
    let complete = "AUTH_KEY=mine\nENCRYPTION_KEY=mine\nWEBHOOK_SENDING_KEY=mine\nPORT=21800\n";
    elsewhere.write("shared.env", complete);
    let start = project.start("launches", 3);

    elsewhere.write("shared.env", &complete.replace("21800", "21850"));
    wait_until("the API starts with the new port", || {
        project.read("launches").contains("serve 21850")
    });

    stop(start);
}
