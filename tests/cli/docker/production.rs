mod settings;

use std::fs;
use std::os::unix::fs::symlink;

use super::docker;
use crate::sandbox::Sandbox;

const INIT: [&str; 2] = ["init", "--production"];

fn project(example: &str) -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(".env.example", example);
    project.write(
        "composer.json",
        r#"{"require": {"orbel/framework": "^4.0", "ext-gd": "*"}}"#,
    );
    project.write(
        "composer.lock",
        r#"{"packages": [{"name": "orbel/framework", "version": "4.0.0",
            "require": {"php": ">=8.5", "ext-redis": "*", "ext-apcu": "*"}}]}"#,
    );

    project
}

fn value(file: &str, name: &str) -> String {
    let start = format!("{name}=");
    let line = file.lines().find_map(|line| line.strip_prefix(&start));

    line.unwrap().to_owned()
}

#[test]
fn a_project_in_sqlite_has_postgresql_on_its_server() {
    let project = project("DATABASE_URL=sqlite:data/app.db\n");

    let (code, answer) = docker(&project, &INIT);

    assert_eq!(code, 0, "{answer}");
    assert!(answer.contains("Nothing is online yet"), "{answer}");
    assert!(answer.contains("SQLite file does not follow"), "{answer}");
    let compose = project.read("deploy/compose.yaml");
    assert!(compose.contains("image: postgres:18"), "{compose}");
    assert!(!compose.contains("redis"), "{compose}");
    assert!(!compose.contains("{accounts}"), "{compose}");
}

#[test]
fn the_server_has_the_same_services_as_the_project() {
    let project = project(
        "DATABASE_URL=mysql://me@localhost/shop\nREDIS_URL=redis://localhost\n\
         MEMCACHED_URL=memcached://localhost\n",
    );

    let (_, answer) = docker(&project, &INIT);

    assert!(!answer.contains("SQLite"), "{answer}");
    let compose = project.read("deploy/compose.yaml");
    for line in ["image: mysql:8.4", "image: redis:8", "image: memcached:1"] {
        assert!(compose.contains(line), "{line}: {compose}");
    }
    assert!(!compose.contains("postgres"), "{compose}");
    assert!(
        compose.contains("  backups:\n  mysql:\n  redis:\n"),
        "{compose}"
    );
    let settings = project.read("deploy/api.env");
    assert_eq!(value(&settings, "REDIS_URL"), "redis://redis:6379");
    assert_eq!(
        value(&settings, "MEMCACHED_URL"),
        "memcached://memcached:11211"
    );
}

#[test]
fn the_image_has_what_the_packages_need_and_no_secret() {
    let project = project("");

    docker(&project, &INIT);

    let image = project.read("deploy/Dockerfile");
    assert!(
        image.contains("install-php-extensions apcu gd redis zip\n"),
        "{image}"
    );
    let ignored = project.read("deploy/Dockerfile.dockerignore");
    let lines: Vec<_> = ignored.lines().collect();
    assert_eq!(lines.iter().find(|line| !line.starts_with('#')), Some(&"*"));
    assert!(lines.contains(&"!packages"));
    assert!(lines.contains(&"packages/*/vendor"));
}

#[test]
fn what_is_already_there_stays() {
    let project = project("");
    project.write("deploy/mine.txt", "mine");

    let (code, answer) = docker(&project, &INIT);

    assert_eq!(code, 1);
    assert!(answer.contains("deploy/ is already there"), "{answer}");
    assert_eq!(fs::read_dir(project.path("deploy")).unwrap().count(), 1);
}

#[test]
fn a_link_to_nothing_stays_too() {
    let project = project("");
    symlink("elsewhere", project.path("deploy")).unwrap();

    assert_eq!(docker(&project, &INIT).0, 1);
    assert!(!project.path("elsewhere").exists());
}

#[test]
fn only_https_is_open_to_the_world() {
    let project = project("REDIS_URL=redis://localhost\n");

    docker(&project, &INIT);

    let compose = project.read("deploy/compose.yaml");
    let ports: Vec<_> = compose
        .lines()
        .filter(|line| line.contains("ports:"))
        .collect();
    assert_eq!(ports, [r#"    ports: ["80:80", "443:443", "443:443/udp"]"#]);
}

#[test]
fn a_project_without_its_lock_file_gets_nothing() {
    let project = project("");
    fs::remove_file(project.path("composer.lock")).unwrap();

    let (code, answer) = docker(&project, &INIT);

    assert_eq!(code, 1);
    assert!(answer.contains("Run: composer install"), "{answer}");
    assert!(!project.path("deploy").exists());
}

#[test]
fn the_api_has_more_time_to_stop_than_the_worker() {
    let project = project("");

    docker(&project, &INIT);

    let compose = project.read("deploy/compose.yaml");
    let times: Vec<_> = compose
        .lines()
        .filter(|line| line.contains("stop_grace_period"))
        .collect();
    assert_eq!(
        times,
        ["    stop_grace_period: 65s", "    stop_grace_period: 40s"]
    );
}

#[test]
fn a_caller_waits_longer_than_the_api_takes_to_stop() {
    let project = project("");

    docker(&project, &INIT);

    let compose = project.read("deploy/compose.yaml");
    assert!(compose.contains("stop_grace_period: 65s"), "{compose}");
    assert!(compose.contains("lb_try_duration 70s"), "{compose}");
}
