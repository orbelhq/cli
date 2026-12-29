use std::net::TcpListener;

use crate::docker::{docker, project, project_that_uses_redis};
use crate::sandbox::{Sandbox, run, stop, text, wait_until};

/// A port that answers as Redis would, with the project that uses it.
fn project_with_redis(health: &str) -> (Sandbox, TcpListener) {
    let project = project_that_uses_redis();
    let settings = project.read(".env");
    let port = settings.trim().rsplit(':').next().unwrap();
    let server = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    project.write("health_after_up", health);

    (project, server)
}

#[test]
fn the_services_start_before_the_api_and_stop_after_it() {
    let (project, _server) = project_with_redis("redis healthy\n");

    stop(project.start("launches", 3));

    let calls = project.read("docker_calls");
    assert!(calls.contains(" up --abort-on-container-exit redis\n"));
    assert!(calls.ends_with("stopped\n"));
}

#[test]
fn a_start_that_is_killed_leaves_no_service() {
    let (project, _server) = project_with_redis("redis healthy\n");

    let mut start = project.start("launches", 3);
    start.kill().unwrap();
    start.wait().unwrap();

    wait_until("the services stop", || {
        project.read("docker_calls").ends_with("stopped\n")
    });
}

#[test]
fn a_start_that_docker_refuses_leaves_no_program() {
    let (project, _server) = project_with_redis("");
    project.write_program(
        "vendor/bin/docker",
        "#!/bin/sh\nps -o pgid= -p $$ > group; exit 1",
    );

    project.failed_start();

    let group = project.read("group");
    let signal = format!("kill -0 -{}", group.trim());
    assert_ne!(group, "");
    assert!(!run("sh", &["-c", &signal]).status.success());
}

#[test]
fn a_second_ctrl_c_still_lets_the_services_stop() {
    let (project, _server) = project_with_redis("redis healthy\n");

    let mut start = project.start("launches", 3);
    let id = start.id().to_string();
    run("kill", &["-INT", &id]);
    std::thread::sleep(std::time::Duration::from_millis(100));
    run("kill", &["-INT", &id]);
    start.wait().unwrap();

    assert!(project.read("docker_calls").ends_with("stopped\n"));
}

#[test]
fn a_service_without_health_check_only_has_to_run() {
    let (project, _server) = project_with_redis("redis \n");

    stop(project.start("launches", 3));
}

#[test]
fn says_how_to_stop_the_services_when_docker_did_not() {
    let (project, _server) = project_with_redis("redis healthy\n");
    let start = project
        .orbel(&["start"])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    wait_until("the programs start", || {
        project.read("launches").lines().count() == 3
    });
    project.write_program("vendor/bin/docker", "#!/bin/sh\nexit 1");

    run("kill", &["-TERM", &start.id().to_string()]);
    let output = start.wait_with_output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("run: docker compose stop redis"));
}

#[test]
fn says_how_to_stop_the_services_even_when_the_start_failed() {
    let (project, _server) = project_with_redis("");
    project.write_program(
        "vendor/bin/docker",
        "#!/bin/sh\ncase \"$*\" in *' ps'*) ;; *) exit 1 ;; esac\n",
    );
    let answer = project.failed_start();

    assert!(answer.contains("A Docker service stopped."));
    assert!(answer.contains("run: docker compose stop redis"));
}

#[test]
fn a_service_that_does_not_answer_ends_the_start() {
    let (project, _server) = project_with_redis("redis unhealthy\n");

    let answer = project.failed_start();

    assert!(answer.contains("redis does not answer."));
    assert_eq!(project.read("launches"), "");
}

/// `docker compose up` says this, then ends.
fn answer_of_a_failed_start(project: &Sandbox, reason: &str) -> String {
    project.write_program(
        "vendor/bin/docker",
        &format!("#!/bin/sh\ncase \"$*\" in *' up '*) echo '{reason}'; exit 1 ;; esac\n"),
    );

    project.failed_start()
}

#[test]
fn says_which_lines_to_change_when_a_port_is_taken() {
    let (project, server) = project_with_redis("");
    let port = server.local_addr().unwrap().port();

    let answer = answer_of_a_failed_start(
        &project,
        &format!("cannot bind 127.0.0.1:{port}/tcp: address already in use"),
    );

    assert!(answer.contains(&format!("Another program uses the port {port}.")));
    assert!(answer.contains("for redis in compose.yaml"));
    assert!(answer.contains("in the line REDIS_URL of .env"));
}

#[test]
fn says_where_the_reason_is_when_a_service_stops() {
    let (project, _server) = project_with_redis("");

    let answer = answer_of_a_failed_start(&project, "redis-1 exited with code 1");

    assert!(answer.contains("The reason is at the end of .orbel/docker.log."));
    assert!(project.read(".orbel/docker.log").contains("code 1"));
}

#[test]
fn gives_the_settings_to_docker_but_never_the_lines_that_are_wrong() {
    let (project, _server) = project_with_redis("redis healthy\n");
    let settings = project.read(".env");
    project.write(".env", &format!("{settings}MAIL_KEY=abc\n"));
    project.write_program(
        "vendor/bin/docker",
        "#!/bin/sh\necho \"$MAIL_KEY $*\" > seen; exit 1",
    );

    project.failed_start();

    assert!(
        project
            .read("seen")
            .starts_with("abc compose --ansi never --env-file /dev/null")
    );
}

#[test]
fn a_file_written_by_hand_starts_nothing() {
    let project = project("");
    project.write("compose.yaml", "services:\n  redis:\n    image: redis\n");

    stop(project.start("launches", 3));

    assert_eq!(project.read("docker_calls"), "");
}

#[test]
fn says_which_line_to_correct_when_a_server_does_not_answer() {
    let closed_port = TcpListener::bind("127.0.0.1:0")
        .and_then(|server| server.local_addr())
        .unwrap()
        .port();

    for (setting, scheme) in [
        ("DATABASE_URL", "postgresql"),
        ("REDIS_URL", "redis"),
        ("MEMCACHED_URL", "memcached"),
    ] {
        let server = format!("127.0.0.1:{closed_port}");
        let project = project(&format!("{setting}={scheme}://app:secret@{server}/shop\n"));

        let answer = project.failed_start();

        assert!(answer.contains(&format!("does not answer at {server}.")));
        assert!(answer.contains(&format!("change the line {setting} in .env")));
        assert!(!answer.contains("secret"));
    }
}

#[test]
fn a_service_removed_while_the_start_runs_is_stopped_too() {
    let (project, _server) = project_with_redis("redis healthy\n");
    let mut start = project.start("launches", 3);

    project.write(".env", "");
    docker(&project, &["remove", "redis", "--yes"]);
    wait_until("the services stop", || {
        project.read("docker_calls").contains("stopped\n")
    });
    run("kill", &["-TERM", &start.id().to_string()]);

    assert!(start.wait().unwrap().success());
}
