use std::net::TcpListener;
use std::process::Child;

use crate::sandbox::{Sandbox, run, text, wait_until};

const WAITING_SCRIPT: &str = "echo \"$1 $PORT $METRICS_PORT $WORKER_METRICS_PORT\" >> launches\n\
    [ \"$1\" = migrate ] || exec sleep 60";

fn stop(mut start: Child) {
    run("kill", &["-TERM", &start.id().to_string()]);

    assert!(start.wait().unwrap().success());
}

fn launches(project: &Sandbox, command: &str) -> Vec<String> {
    project
        .read("launches")
        .lines()
        .filter(|line| line.starts_with(command))
        .map(str::to_owned)
        .collect()
}

#[test]
fn prepares_the_machine_then_starts_the_api_and_the_worker() {
    let project = Sandbox::with_program("4.0.0", WAITING_SCRIPT);
    project.write(
        ".env.example",
        "ENVIRONMENT=production\nDATABASE_URL=sqlite:data/app.db\nPORT=21000\n",
    );

    let start = project.start("launches", 3);
    stop(start);

    assert_eq!(launches(&project, "migrate").len(), 1);
    assert_eq!(launches(&project, "serve").len(), 1);
    assert!(project.read("launches").starts_with("migrate"));
    assert!(project.read(".env").starts_with("ENVIRONMENT=local\n"));
    assert!(project.path("data/app.db").exists());
}

#[test]
fn starts_again_after_a_change() {
    let project = Sandbox::with_program("4.0.0", WAITING_SCRIPT);
    project.write(".env", "PORT=21100\n");

    let start = project.start("launches", 3);
    project.write("src/Orders/Domain/Order.php", "<?php // changed");
    wait_until("the worker starts again", || {
        launches(&project, "worker").len() == 2
    });
    stop(start);

    let serves = launches(&project, "serve");
    assert_eq!(serves.first(), serves.get(1), "the address stays the same");
    assert_eq!(launches(&project, "migrate").len(), 2);
}

#[test]
fn ends_when_the_first_start_fails() {
    let project = Sandbox::with_program("4.0.0", "echo 'PORT is missing.' >&2; exit 1");
    project.write(".env", "PORT=21200\n");

    let output = project.orbel(&["start"]).output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("orbel migrate stopped"));
    assert!(
        project
            .read(".orbel/start.log")
            .contains("PORT is missing.")
    );
}

#[test]
fn waits_for_the_correction_of_a_mistake_made_while_it_runs() {
    let script = format!("grep -q mistake src/Orders/Domain/Order.php && exit 1\n{WAITING_SCRIPT}");
    let project = Sandbox::with_program("4.0.0", &script);
    project.write(".env", "PORT=21300\n");

    let start = project.start("launches", 3);
    project.write("src/Orders/Domain/Order.php", "<?php mistake");
    wait_until("it waits", || {
        project
            .read(".orbel/start.log")
            .contains("Waiting for a change.")
    });
    project.write("src/Orders/Domain/Order.php", "<?php // corrected");
    wait_until("the worker starts again", || {
        launches(&project, "worker").len() == 2
    });
    stop(start);
}

#[test]
fn two_projects_share_no_port() {
    let projects =
        [WAITING_SCRIPT, WAITING_SCRIPT].map(|script| Sandbox::with_program("4.0.0", script));
    let starts = projects.each_ref().map(|project| {
        project.write(
            ".env",
            "PORT=21400\nMETRICS_PORT=21400\nWORKER_METRICS_PORT=21400\n",
        );
        project.orbel(&["start"]).spawn().unwrap()
    });

    for project in &projects {
        wait_until("the worker starts", || {
            launches(project, "worker").len() == 1
        });
    }

    starts.into_iter().for_each(stop);

    let mut ports: Vec<_> = projects
        .iter()
        .flat_map(|project| launches(project, "serve"))
        .flat_map(|line| {
            line.split(' ')
                .skip(1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    ports.sort();
    ports.dedup();
    assert_eq!(ports.len(), 6);
}

#[test]
fn shows_the_address_once_the_api_answers_and_keeps_what_it_shows() {
    let project = Sandbox::with_program("4.0.0", WAITING_SCRIPT);
    project.write(".env", "PORT=21500\n");

    let start = project.start("launches", 3);
    assert!(!project.read(".orbel/start.log").contains("http://"));
    let api = TcpListener::bind("127.0.0.1:21500").unwrap();
    wait_until("the address is shown", || {
        project
            .read(".orbel/start.log")
            .contains("http://localhost:21500")
    });
    drop(api);
    stop(start);

    assert_eq!(project.read(".orbel/.gitignore"), "*\n");
}

#[test]
fn a_wrong_port_is_refused_before_anything_starts() {
    let project = Sandbox::with_program("4.0.0", WAITING_SCRIPT);
    project.write(".env", "PORT=http\n");

    let output = project.orbel(&["start"]).output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "PORT is \"http\". Write a number from 1 to 65535.\n"
    );
    assert_eq!(project.read("launches"), "");
}
