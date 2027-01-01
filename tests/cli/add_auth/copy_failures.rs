use std::fs::{self, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Child, Output, Stdio};

use super::copy::project_where_an_update;
use super::methods::FILE as SIGN_IN_METHODS;
use crate::add_store::add;
use crate::sandbox::{Sandbox, run, text, wait_until};

const INSTALLED: &str = "vendor/composer/installed.json";

const REFUSAL: &str = "Composer cannot use packages/auth, so everything is as it was. Correct \
                       what it says above, then try again.\n";

fn interrupt(command: Child) -> Output {
    run("kill", &["-INT", &command.id().to_string()]);

    command.wait_with_output().unwrap()
}

fn assert_package_is_back(project: &Sandbox) {
    assert!(!project.path("vendor/orbel/auth").is_symlink());
    assert!(project.path("vendor/orbel/auth/src/Otps/Otp.php").exists());
    assert!(!project.path("packages").exists());
    assert_nothing_waits(project);
}

pub(super) fn assert_nothing_waits(project: &Sandbox) {
    let left = fs::read_dir(project.path(".")).unwrap();
    let names = left.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert_eq!(names.filter(|name| name.starts_with(".orbel")).count(), 0);
}

fn changed_files(project: &Sandbox) -> [String; 3] {
    ["composer.json", "phpunit.xml", "copied-code.json"].map(|file| project.read(file))
}

#[test]
fn gives_everything_back_when_composer_refuses_the_copy() {
    let project = project_where_an_update("echo broken > composer.lock; exit 2");
    assert_eq!(add(&project, &["auth"]).0, 0);
    let before = changed_files(&project);
    let lock = project.read("composer.lock");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert!(answer.ends_with(REFUSAL), "{answer}");
    assert_eq!(changed_files(&project), before);
    assert_eq!(project.read("composer.lock"), lock);
    assert!(!project.path("packages").exists());
}

#[test]
fn gives_vendor_back_as_it_was() {
    let project = project_where_an_update(&format!(
        "rm -r vendor/orbel; echo half > {INSTALLED}; exit 3"
    ));
    assert_eq!(add(&project, &["auth"]).0, 0);
    let list = project.read(INSTALLED);
    project.write("vendor/orbel/auth/.git/index", "history");
    symlink("../../registry", project.path("vendor/orbel/tool")).unwrap();
    let read_only = project.path("vendor/orbel/auth/src/Otps/Otp.php");
    fs::set_permissions(&read_only, Permissions::from_mode(0o444)).unwrap();

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert!(answer.ends_with(REFUSAL), "{answer}");
    assert_package_is_back(&project);
    assert_eq!(project.read(INSTALLED), list);
    assert_eq!(project.read("vendor/orbel/auth/.git/index"), "history");
    assert_eq!(
        fs::read_link(project.path("vendor/orbel/tool")).unwrap(),
        Path::new("../../registry")
    );
    let mode = read_only.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o444);
}

#[test]
fn leaves_a_file_that_the_person_changed_meanwhile() {
    let project = project_where_an_update("echo '<!-- Mine. -->' >> phpunit.xml; exit 3");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert!(
        answer.ends_with(
            "phpunit.xml changed while Composer was working, so it stays as it is. Take \
             packages/auth out of it.\n"
        ),
        "{answer}"
    );
    assert!(project.read("phpunit.xml").contains("<!-- Mine. -->"));
    assert_package_is_back(&project);
}

#[test]
fn never_changes_the_version_of_a_package_that_the_project_uses() {
    let project = project_where_an_update("true");
    assert_eq!(add(&project, &["auth"]).0, 0);
    project.write(
        INSTALLED,
        r#"{"packages": [{"name": "orbel/auth", "version": "v4.0.1"},
            {"name": "firebase/php-jwt", "version": "v7.0.1"}]}"#,
    );

    assert_eq!(add(&project, &["auth", "--copy"]).0, 0);

    let log = project.read("composer.log");
    assert!(
        log.ends_with("composer update --no-interaction orbel/auth phpunit/phpunit\n"),
        "{log}"
    );
}

#[test]
fn gives_everything_back_after_an_interruption() {
    let project = project_where_an_update("rm -r vendor/orbel/auth/src; touch updating; sleep 60");
    assert_eq!(add(&project, &["auth"]).0, 0);
    let before = changed_files(&project);

    let mut command = project.orbel(&["add", "auth", "--copy"]);
    let command = command.stderr(Stdio::piped()).spawn().unwrap();
    wait_until("Composer starts", || project.path("updating").exists());
    let answer = interrupt(command);

    assert_eq!(answer.status.code(), Some(1));
    assert!(text(&answer.stderr).ends_with("The copy was stopped, so everything is as it was.\n"));
    assert_eq!(changed_files(&project), before);
    assert_package_is_back(&project);
}

#[test]
fn stops_its_watchdog_when_the_php_of_composer_is_missing() {
    let project = project_where_an_update("true");
    project.write_program(
        "programs/sh",
        "#!/bin/sh\necho $$ > watchdog\nexec /bin/sh \"$@\"\n",
    );

    project.write_program("programs/composer", "#!/usr/bin/env php\n");

    let answer = project
        .orbel(&["add", "auth"])
        .env("PATH", project.path("programs"))
        .output()
        .unwrap();

    assert!(text(&answer.stderr).starts_with("FrankenPHP is missing."));
    let watchdog = project.read("watchdog");
    assert!(!run("kill", &["-0", watchdog.trim()]).status.success());
}

#[test]
fn keeps_what_the_person_writes_while_composer_works() {
    let project = project_where_an_update(&format!("echo '// Mine.' >> {SIGN_IN_METHODS}"));
    assert_eq!(add(&project, &["auth"]).0, 0);

    let (code, answer) = add(&project, &["auth", "--copy", "--with", "pin"]);

    assert_eq!(code, 0, "{answer}");
    let file = project.read(SIGN_IN_METHODS);
    assert!(file.contains("// Mine."), "{file}");
    assert!(file.contains("SignInMethod::pin();"), "{file}");
}

#[test]
fn copies_nothing_when_a_way_to_sign_in_is_refused() {
    for has_users in [false, true] {
        let project = project_where_an_update("true");
        fs::remove_file(project.path("registry/auth/stubs/create_passkeys.sql")).unwrap();
        if has_users {
            assert_eq!(add(&project, &["auth"]).0, 0);
        }

        let (code, answer) = add(&project, &["auth", "--copy", "--with", "passkey"]);

        assert_eq!(code, 1);
        assert!(answer.contains("Run: orbel update"), "{answer}");
        assert!(!project.path("packages").exists());
        assert_eq!(project.path("src/Users").exists(), has_users);
    }
}

#[test]
fn gives_back_a_vendor_that_is_no_longer_there() {
    let project = project_where_an_update("rm -r vendor; exit 3");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert!(answer.ends_with(REFUSAL), "{answer}");
    assert_package_is_back(&project);
}

/// `vendor` takes some time to copy, so the person can act before Composer starts.
fn start_with_a_large_vendor(does: &str) -> (Sandbox, Child) {
    let project = project_where_an_update(does);
    assert_eq!(add(&project, &["auth"]).0, 0);
    for number in 0..5_000 {
        fs::write(project.path(&format!("vendor/orbel/{number}.php")), "").unwrap();
    }

    let mut command = project.orbel(&["add", "auth", "--copy"]);
    let command = command.stderr(Stdio::piped()).spawn().unwrap();
    let waiting = project.path(&format!(".orbel-vendor-{}", command.id()));
    wait_until("the copy of vendor starts", || waiting.exists());

    (project, command)
}

#[test]
fn leaves_nothing_when_the_person_stops_the_copy_of_vendor() {
    let (project, command) = start_with_a_large_vendor("sleep 60");

    let answer = text(&interrupt(command).stderr);

    assert_eq!(
        answer,
        "The copy was stopped, so everything is as it was.\n"
    );
    assert_package_is_back(&project);
}

#[test]
fn keeps_what_the_person_writes_while_vendor_is_copied() {
    let (project, command) = start_with_a_large_vendor("true");
    let mut file = OpenOptions::new()
        .append(true)
        .open(project.path("phpunit.xml"))
        .unwrap();
    file.write_all(b"<!-- Mine. -->").unwrap();

    assert!(command.wait_with_output().unwrap().status.success());

    let phpunit = project.read("phpunit.xml");
    assert!(phpunit.contains("<!-- Mine. -->"), "{phpunit}");
    assert!(phpunit.contains("packages/auth/tests"), "{phpunit}");
}
