use std::time::{Duration, Instant};

use crate::sandbox::{Sandbox, run, text, wait_until};

/// Starts a child, as a server does.
const FINISHING_SCRIPT: &str = "[ \"$1\" = migrate ] && exit 0\n\
    trap 'sleep 0.3; echo \"$1 finished\" >> finished; exit 0' TERM\n\
    sleep 60 & echo $! >> pids\n\
    echo $$ >> pids\n\
    while true; do sleep 0.1; done";

const STUBBORN_SCRIPT: &str = "[ \"$1\" = migrate ] && exit 0\n\
    trap '' TERM\n\
    echo $$ >> pids\n\
    while true; do sleep 0.1; done";

fn is_alive(pid: &str) -> bool {
    run("kill", &["-0", pid]).status.success()
}

fn nothing_is_left(project: &Sandbox) -> bool {
    !project.read("pids").lines().any(is_alive)
}

fn start_project(script: &str, port: &str, programs: usize) -> (Sandbox, std::process::Child) {
    let project = Sandbox::with_program("4.0.0", script);
    project.write(".env", &format!("PORT={port}\n"));
    let start = project.start("pids", programs);

    (project, start)
}

#[test]
fn ctrl_c_lets_the_programs_finish_and_leaves_none() {
    let (project, mut start) = start_project(FINISHING_SCRIPT, "22000", 4);

    run("kill", &["-INT", &start.id().to_string()]);

    assert!(start.wait().unwrap().success());
    assert_eq!(project.read("finished").lines().count(), 2);
    assert!(nothing_is_left(&project));
}

#[test]
fn a_start_that_is_killed_leaves_no_program() {
    let (project, mut start) = start_project(FINISHING_SCRIPT, "22100", 4);

    start.kill().unwrap();
    start.wait().unwrap();

    wait_until("every program stops", || nothing_is_left(&project));
}

#[test]
fn a_second_ctrl_c_does_not_wait() {
    let (project, mut start) = start_project(STUBBORN_SCRIPT, "22200", 2);
    let begin = Instant::now();

    run("kill", &["-INT", &start.id().to_string()]);
    std::thread::sleep(Duration::from_secs(1));
    assert!(!nothing_is_left(&project));
    run("kill", &["-INT", &start.id().to_string()]);

    assert!(start.wait().unwrap().success());
    assert!(begin.elapsed() < Duration::from_secs(5));
    assert!(nothing_is_left(&project));
}

#[test]
fn the_programs_stop_even_without_their_watchdog() {
    let (project, mut start) = start_project(STUBBORN_SCRIPT, "22300", 2);
    let watchdog = run("pgrep", &["-P", &start.id().to_string(), "-f", "trap"]);

    run("kill", &["-KILL", text(&watchdog.stdout).trim()]);
    run("kill", &["-INT", &start.id().to_string()]);

    assert_eq!(start.wait().unwrap().code(), Some(1));
    assert!(nothing_is_left(&project));
}
