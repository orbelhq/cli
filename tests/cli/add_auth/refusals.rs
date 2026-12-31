use std::fs;
use std::os::unix::fs::symlink;

use super::{project, tables};
use crate::add_store::add;
use crate::sandbox::{Sandbox, run, wait_until};

fn assert_nothing_is_written(project: &Sandbox) {
    assert_eq!(tables(project), Vec::<String>::new());
    assert!(!project.path("src/Users/Domain/User.php").exists());
    assert!(!project.path("composer.log").exists());
}

#[test]
fn refuses_a_second_domain_of_users() {
    let project = project();
    add(&project, &["auth"]);

    let (code, answer) = add(&project, &["auth", "--domain", "Iam"]);

    assert_eq!(code, 1);
    assert!(answer.contains("The users of this project are already in src/Users, so nothing"));
    assert!(!project.path("src/Iam").exists());
    assert_eq!(project.read("composer.log").lines().count(), 1);
}

#[test]
fn never_writes_in_a_folder_that_exists() {
    for folder in ["src/Users", "tests/Users"] {
        let project = project();
        project.write(&format!("{folder}/Mine.php"), "<?php\n");

        let (code, answer) = add(&project, &["auth"]);

        assert_eq!(code, 1);
        assert!(answer.contains(&format!("{folder} already exists, so nothing was written.")));
        assert_nothing_is_written(&project);
    }
}

#[test]
fn never_writes_through_a_link() {
    for (link, refusal) in [
        ("tests", "tests/Users is a link, so it stays as it is."),
        ("migrations", "migrations is a link, so it stays as it is."),
    ] {
        let project = project();
        let elsewhere = Sandbox::with_program("4.0.0", "");
        symlink(&elsewhere.root, project.path(link)).unwrap();

        let (code, answer) = add(&project, &["auth"]);

        assert_eq!(code, 1);
        assert!(answer.contains(refusal), "{answer}");
        assert!(!elsewhere.path("Users").exists());
        assert_nothing_is_written(&project);
    }
}

#[test]
fn never_takes_a_table_that_exists() {
    for table in ["users", "otps", "user_sessions"] {
        let project = project();
        let mine = format!("migrations/create_{table}.sql");
        project.write(&mine, "-- Mine.");

        let (code, answer) = add(&project, &["auth"]);

        assert_eq!(code, 1);
        assert!(answer.contains(&format!("The table {table} is already in {mine}")));
        assert_nothing_is_written(&project);
    }
}

#[test]
fn leaves_nothing_behind_when_it_cannot_write_everything() {
    let project = project();
    project.write("tests", "Not a folder.");

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 1);
    assert!(
        answer.contains("Cannot write tests/Users/UserTest.php"),
        "{answer}"
    );
    assert_eq!(tables(&project), Vec::<String>::new());
    assert!(!project.path("src/Users").exists());
    assert!(project.path("src/Orders/Domain/Order.php").exists());

    fs::remove_file(project.path("tests")).unwrap();
    assert_eq!(add(&project, &["auth"]).0, 0);
}

#[test]
fn refuses_an_option_that_it_does_not_know() {
    for options in [["auth", "--name"].as_slice(), &["auth", "--domain"]] {
        let project = project();

        assert_eq!(add(&project, options).0, 2);
        assert_nothing_is_written(&project);
    }
}

#[test]
fn writes_nothing_when_composer_fails() {
    let project = project();
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\necho 'No network.' >&2\nexit 2\n",
    );

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 1);
    assert!(answer.contains("No network.\nComposer did not install orbel/auth, so nothing"));
    assert_nothing_is_written(&project);
}

#[test]
fn says_where_to_find_composer() {
    let project = project();
    project.write("programs/README.md", "Only sh is here.");
    symlink("/bin/sh", project.path("programs/sh")).unwrap();

    let output = project
        .orbel(&["add", "auth"])
        .env("PATH", project.path("programs"))
        .output();

    let answer = String::from_utf8(output.unwrap().stderr).unwrap();
    assert!(
        answer.contains("Install it from https://getcomposer.org/download/"),
        "{answer}"
    );
}

#[test]
fn composer_stops_with_the_command_that_is_killed() {
    let project = project();
    let script = "#!/bin/sh\necho $$ > pid\nexec sleep 600\n";
    project.write_program("vendor/bin/composer", script);
    let mut command = project.orbel(&["add", "auth"]).spawn().unwrap();
    wait_until("Composer starts", || !project.read("pid").is_empty());

    command.kill().unwrap();
    command.wait().unwrap();

    let pid = project.read("pid");
    wait_until("Composer stops", || {
        !run("kill", &["-0", pid.trim()]).status.success()
    });
}

#[test]
fn refuses_a_name_that_no_domain_has() {
    let project = project();

    let (code, answer) = add(&project, &["auth", "--domain", "my-users"]);

    assert_eq!(code, 2);
    assert!(answer.contains("\"my-users\" is not the name of a domain."));
    assert_nothing_is_written(&project);
}
