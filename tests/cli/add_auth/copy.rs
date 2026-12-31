use std::os::unix::fs::symlink;

use super::copy_failures::assert_nothing_waits;
use super::{COMPOSER, project};
use crate::add_store::add;
use crate::sandbox::Sandbox;

const PHPUNIT: &str = "\
<phpunit>
    <testsuites>
        <testsuite name=\"project\"><directory>tests</directory></testsuite>
    </testsuites>
</phpunit>
";
const PACKAGE: &str = r#"{
    "require-dev": {"ext-pdo": "*", "firebase/php-jwt": "^7.0", "phpunit/phpunit": "^13.5"},
    "autoload-dev": {"psr-4": {"Orbel\\SignIn\\Tests\\": "tests/"}}
}"#;
const COPY: &str = r#""packages/auth": {
    "package": "orbel/auth",
    "version": "4.0.1"
  }"#;

/// `update` does what the test asks, and `require` installs the package.
pub(super) fn project_where_an_update(does: &str) -> Sandbox {
    let project = project();
    let update = format!(
        "#!/bin/sh\nif [ \"$1\" = update ]; then\n\
         echo \"composer $*\" >> composer.log\n{does}\nexit\nfi\n"
    );
    project.write_program(
        "vendor/bin/composer",
        &COMPOSER.replace("#!/bin/sh\n", &update),
    );
    project.write("phpunit.xml", PHPUNIT);
    project.write("registry/auth/composer.json", PACKAGE);
    project.write("registry/auth/src/Otps/Otp.php", "<?php // Otp.\n");
    project.write("registry/auth/tests/OtpTest.php", "<?php // Test.\n");

    project
}

#[test]
fn copies_the_package_with_its_tests_next_to_the_users() {
    let project = project_where_an_update("true");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 0, "{answer}");
    assert!(answer.contains(
        "packages/auth is written: the code of orbel/auth and its tests. Your project now uses \
         this copy, so you can change it.\n\
         composer.json and phpunit.xml now name packages/auth.\n\
         The corrections of orbel/auth no longer arrive in this copy.\n\
         copied-code.json is written: packages/auth comes from orbel/auth 4.0.1.\n"
    ));
    assert_eq!(
        project.read("packages/auth/src/Otps/Otp.php"),
        "<?php // Otp.\n"
    );
    assert!(project.path("packages/auth/tests/OtpTest.php").exists());
    assert!(project.path("src/Users/Domain/User.php").exists());
    assert_nothing_waits(&project);
    let note = project.read("copied-code.json");
    assert!(
        note.contains(COPY) && note.contains("\"src/Users\""),
        "{note}"
    );
}

#[test]
fn makes_composer_and_phpunit_read_the_copy() {
    let project = project_where_an_update("true");

    add(&project, &["auth", "--copy"]);

    let manifest = project.read("composer.json");
    for part in [
        "\"url\": \"packages/auth\"",
        "\"symlink\": true",
        "\"orbel/auth\": \"4.0.1\"",
        "\"firebase/php-jwt\": \"^7.0\"",
        "\"packages/auth/tests/\"",
    ] {
        assert!(manifest.contains(part), "{part} in {manifest}");
    }
    assert!(!manifest.contains("ext-pdo"));
    assert!(
        project
            .read("phpunit.xml")
            .contains("<directory>packages/auth/tests</directory>")
    );
    assert!(
        project
            .read("composer.log")
            .contains("composer update --no-interaction orbel/auth firebase/php-jwt")
    );
}

#[test]
fn copies_the_package_of_a_project_that_has_its_users() {
    let project = project_where_an_update("true");
    assert_eq!(add(&project, &["auth"]).0, 0);
    project.write("src/Users/Domain/User.php", "Mine.");

    let (code, answer) = add(&project, &["auth", "--copy", "--with", "pin"]);

    assert_eq!(code, 0, "{answer}");
    assert!(answer.contains("packages/auth is written"));
    assert!(answer.contains("_create_pins.sql is written."));
    assert_eq!(project.read("src/Users/Domain/User.php"), "Mine.");
}

#[test]
fn never_replaces_a_copy_that_the_person_may_have_changed() {
    let project = project_where_an_update("true");
    assert_eq!(add(&project, &["auth", "--copy"]).0, 0);
    project.write("packages/auth/src/Otps/Otp.php", "Mine.");
    let log = project.read("composer.log");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert_eq!(
        answer,
        "packages/auth already exists, so nothing was written.\n"
    );
    assert_eq!(project.read("packages/auth/src/Otps/Otp.php"), "Mine.");
    assert_eq!(project.read("composer.log"), log);
}

#[test]
fn says_what_to_add_to_a_phpunit_file_without_suites() {
    let project = project_where_an_update("true");
    project.write("phpunit.xml", "<phpunit/>");

    let (code, answer) = add(&project, &["auth", "--copy"]);

    assert_eq!(code, 1);
    assert_eq!(
        answer,
        "orbel cannot add the tests of packages/auth to phpunit.xml, so nothing was written. Add \
         this yourself inside <testsuites>, then try again:\n\
         <testsuite name=\"auth\"><directory>packages/auth/tests</directory></testsuite>\n"
    );
    assert!(!project.path("composer.log").exists());
}

#[test]
fn copies_each_file_as_it_is_without_the_history() {
    let project = project_where_an_update("true");
    let package = project.path("registry/auth");
    std::fs::write(package.join("src/logo"), [0xff, 0]).unwrap();
    project.write_program("registry/auth/tests/program", "");
    project.write("registry/auth/.git/index", "");

    assert_eq!(add(&project, &["auth", "--copy"]).0, 0);

    let copy = project.path("packages/auth");
    assert_eq!(std::fs::read(copy.join("src/logo")).unwrap(), [0xff, 0]);
    let mode = |path: &std::path::Path| path.metadata().unwrap().permissions();
    assert_eq!(
        mode(&copy.join("tests/program")),
        mode(&package.join("tests/program"))
    );
    assert!(!copy.join(".git").exists());
}

#[test]
fn never_writes_through_a_link() {
    for (place, named) in [
        ("packages", "packages/auth"),
        ("composer.json", "composer.json"),
        ("phpunit.xml", "phpunit.xml"),
        ("vendor", "vendor"),
    ] {
        let project = project_where_an_update("true");
        let elsewhere = project.path("elsewhere");
        if project.path(place).exists() {
            std::fs::rename(project.path(place), &elsewhere).unwrap();
        }
        symlink(&elsewhere, project.path(place)).unwrap();

        let (code, answer) = add(&project, &["auth", "--copy"]);

        assert_eq!(code, 1);
        assert_eq!(
            answer,
            format!("{named} is a link, so it stays as it is.\n")
        );
    }
}

#[test]
fn refuses_the_option_twice_or_in_the_place_of_a_value() {
    let project = project_where_an_update("true");

    for options in [
        &["auth", "--copy", "--copy"][..],
        &["auth", "--domain", "--copy", "Members"],
    ] {
        assert_eq!(add(&project, options).0, 2);
    }
}
