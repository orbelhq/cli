use std::net::TcpListener;
use std::process::Stdio;
use std::thread::sleep;
use std::time::Duration;

use serde_json::{Value, json};

use super::WAITING_SCRIPT;
use crate::routes::{address, project_summary};
use crate::sandbox::{Sandbox, run, stop, text, wait_until};

fn project_with_addresses(port: u16, summary: &Value) -> Sandbox {
    let script = format!(
        "[ \"$*\" = 'routes --json' ] && echo asked > asked && exec cat answer.json\n\
         {WAITING_SCRIPT}"
    );
    let project = Sandbox::with_program("4.0.0", &script);
    project.write("answer.json", &project_summary(summary));
    project.write(".env", &format!("PORT={port}\n"));

    project
}

#[test]
fn says_what_to_do_in_a_project_without_any_address() {
    let project = project_with_addresses(21900, &json!({}));

    let start = project.start("launches", 3);
    let _api = TcpListener::bind("127.0.0.1:21900").unwrap();
    wait_until("the next step is shown", || {
        project.read(".orbel/start.log").ends_with(
            "Your API is at http://localhost:21900. Ctrl+C stops it.\n\
             This project has no address yet. Create its first domain: orbel make domain Invoice\n",
        )
    });
    stop(start);
}

#[test]
fn says_only_where_the_api_is_once_it_has_an_address() {
    let orders = address("GET", "/v1/orders", &json!({}));
    let project = project_with_addresses(22000, &json!({"routes": [orders]}));

    let start = project.start("launches", 3);
    let _api = TcpListener::bind("127.0.0.1:22000").unwrap();
    wait_until("the addresses are read", || project.path("asked").exists());
    sleep(Duration::from_millis(500));
    stop(start);

    assert!(
        project
            .read(".orbel/start.log")
            .ends_with("Your API is at http://localhost:22000. Ctrl+C stops it.\n")
    );
}

#[test]
fn a_program_that_never_gives_its_addresses_ends_with_the_start() {
    let script = format!(
        "[ \"$*\" = 'routes --json' ] && trap '' TERM && echo $$ >> asked && \
         while :; do sleep 0.1; done\n{WAITING_SCRIPT}"
    );
    let project = Sandbox::with_program("4.0.0", &script);
    project.write(".env", "PORT=22100\n");
    let asked = || project.read("asked").lines().count();

    let start = project.start("launches", 3);
    let _api = TcpListener::bind("127.0.0.1:22100").unwrap();
    wait_until("the project is asked", || asked() == 1);
    project.write("src/Orders/Domain/Order.php", "<?php // changed");
    wait_until("the project is asked again", || asked() == 2);
    stop(start);

    for id in project.read("asked").lines() {
        assert!(
            !run("kill", &["-0", id]).status.success(),
            "{id} still runs"
        );
    }
}

#[test]
fn an_api_that_runs_does_not_stop_when_its_addresses_are_not_given() {
    let script = format!(
        "[ \"$*\" = 'routes --json' ] && echo 'A bad route.' >&2 && echo asked > asked && exit 1\n\
         {WAITING_SCRIPT}"
    );
    let project = Sandbox::with_program("4.0.0", &script);
    project.write(".env", "PORT=22200\n");

    let start = project
        .orbel(&["start"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("the server starts", || {
        project.read("launches").contains("serve")
    });
    let _api = TcpListener::bind("127.0.0.1:22200").unwrap();
    wait_until("the project is asked", || project.path("asked").exists());
    sleep(Duration::from_millis(700));
    run("kill", &["-TERM", &start.id().to_string()]);
    let output = start.wait_with_output().unwrap();

    assert!(output.status.success());
    assert_eq!(text(&output.stderr), "");
    let log = project.read(".orbel/start.log");
    assert_eq!(log.matches("Your API is at").count(), 1);
    assert!(log.ends_with("Ctrl+C stops it.\n"));
}
