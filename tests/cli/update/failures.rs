use std::fs;
use std::os::unix::fs::symlink;
use std::process::Stdio;

use super::{install_next, packages, project};
use crate::sandbox::{Sandbox, end_with, text, wait_until};

fn replace_by_a_link(project: &Sandbox, name: &str) {
    fs::rename(project.path(name), project.path("moved")).unwrap();
    symlink(project.path("moved"), project.path(name)).unwrap();
}

#[test]
fn composer_says_why_nothing_more_was_done() {
    let project = project();
    project.write("refused", "");

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 1);
    assert_eq!(
        answer,
        "Composer stopped before the end. Correct what it says above, then run again: orbel \
         update\n"
    );
    assert_eq!(project.migrations().len(), 1);
    assert!(!project.path("AGENTS.md").exists());
}

#[test]
fn a_version_newer_than_the_command_sends_to_self_update() {
    let project = project();
    install_next(&project, "4.1.0");

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 1);
    assert!(answer.contains("goes from 4.0.0 to 4.1.0.\n"), "{answer}");
    assert!(
        answer.ends_with("Run: orbel self-update\nThen run again: orbel update\n"),
        "{answer}"
    );
}

#[test]
fn an_older_project_learns_which_line_keeps_it_there() {
    let project = project();
    let older = packages(&[("orbel/framework", "3.7.0")]);
    project.write("composer.lock", &older);
    install_next(&project, "3.7.1");

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 1);
    assert!(
        answer.ends_with(
            "This project still uses Orbel 3.7.1. Write ^4.0 for orbel/framework in \
             composer.json.\nThen run again: orbel update\n"
        ),
        "{answer}"
    );
    assert_eq!(project.migrations().len(), 1);
}

#[test]
fn what_is_done_is_said_before_a_failure() {
    let project = project();
    fs::create_dir(project.path(".agents")).unwrap();
    replace_by_a_link(&project, ".agents");

    let (code, answer) = project.answer(&["update"]);

    assert_eq!(code, 1);
    assert!(answer.contains("goes from 4.0.0 to 4.0.2.\n"), "{answer}");
    assert!(
        answer.contains("_create_rate_limits.sql is written."),
        "{answer}"
    );
}

#[test]
fn a_link_is_refused_before_composer_starts() {
    for name in ["migrations", "vendor"] {
        let project = project();
        replace_by_a_link(&project, name);

        let (code, answer) = project.answer(&["update"]);

        assert_eq!(code, 1);
        assert!(answer.starts_with(name), "{answer}");
        assert!(!project.path("composer.log").exists());
    }
}

#[test]
fn composer_ends_its_work_before_an_interrupted_update_stops() {
    let project = project();
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\ntrap 'sleep 0.5; echo done > stopped; exit 1' TERM\n\
         echo on > started\nwhile :; do sleep 0.1; done\n",
    );
    let update = project
        .orbel(&["update"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("composer starts", || project.path("started").exists());

    let output = end_with("-INT", update);

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).ends_with("Stopped. To finish, run again: orbel update\n"));
    assert_eq!(project.read("stopped"), "done\n");
}
