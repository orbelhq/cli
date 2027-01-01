mod changes_during_composer;

use std::os::unix::fs::symlink;

use crate::add_store::{EXAMPLE, add};
use crate::sandbox::Sandbox;

const COMPOSER: &str = "#!/bin/sh\necho \"composer $*\" >> composer.log\n";
const FILE: &str = "src/Users/EntryPoints/OutsideAccounts.php";
const ISSUER: &str = "https://login.example.com/staff";
const LINE: [&str; 5] = ["jwt", "--issuer", ISSUER, "--audience", "shop"];

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(".env.example", EXAMPLE);
    project.write_program("vendor/bin/composer", COMPOSER);

    project
}

fn code_of_the_refusal(project: &Sandbox, words: &[&str], advice: &str) -> i32 {
    let (code, answer) = add(project, words);

    assert!(answer.contains(advice), "{words:?}: {answer}");
    assert!(!project.path(FILE).exists());
    assert!(!project.path("composer.log").exists());
    assert_eq!(project.read(".env.example"), EXAMPLE);

    code
}

#[test]
fn writes_the_service_and_its_address() {
    let project = project();

    let (code, answer) = add(&project, &LINE);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(FILE),
        "<?php\n\ndeclare(strict_types=1);\n\nuse Orbel\\Jwt\\OutsideAccounts;\n\n\
         OutsideAccounts::from('COMPANY_LOGIN_URL', audience: 'shop');\n"
    );
    assert_eq!(
        project.read(".env.example"),
        format!("{EXAMPLE}COMPANY_LOGIN_URL={ISSUER}\n")
    );
    assert_eq!(
        project.read("composer.log"),
        "composer require --no-interaction orbel/jwt:^4.0@beta\n"
    );
    assert!(answer.contains(&format!("{FILE} is written")), "{answer}");
}

#[test]
fn the_service_goes_in_the_domain_that_the_person_names() {
    let project = project();

    let (code, _) = add(&project, &[&LINE[..], &["--domain", "Orders"]].concat());

    assert_eq!(code, 0);
    assert!(
        project
            .read("src/Orders/EntryPoints/OutsideAccounts.php")
            .contains("'shop'")
    );
    assert_eq!(project.read("src/Orders/Domain/Order.php"), "<?php");
}

#[test]
fn a_project_accepts_one_service() {
    let project = project();
    add(&project, &LINE);
    let before = project.read(FILE);

    let (code, answer) = add(&project, &[&LINE[..], &["--domain", "Orders"]].concat());

    assert_eq!(code, 1);
    assert!(
        answer.contains(&format!("{FILE} already names a service")),
        "{answer}"
    );
    assert_eq!(project.read(FILE), before);
    assert!(!project.path("src/Orders/EntryPoints").exists());
}

#[test]
fn a_project_with_its_own_users_stays_as_it_is() {
    let project = project();
    project.write("src/Members/EntryPoints/SignInMethods.php", "<?php");

    assert_eq!(
        code_of_the_refusal(&project, &LINE, "its own users in src/Members"),
        1
    );
}

#[test]
fn its_own_users_never_join_those_of_a_service() {
    let project = project();
    add(&project, &LINE);

    let (code, answer) = add(&project, &["auth", "--domain", "Members"]);

    assert_eq!(code, 1);
    assert!(
        answer.contains("accepts the accounts of another service"),
        "{answer}"
    );
    assert!(!project.path("src/Members").exists());
}

#[test]
fn another_address_is_never_replaced() {
    let project = project();
    project.write(".env", "COMPANY_LOGIN_URL=https://other.example.com\n");

    let advice = ".env already says COMPANY_LOGIN_URL=https://other";

    assert_eq!(code_of_the_refusal(&project, &LINE, advice), 1);
}

#[test]
fn a_link_is_never_followed() {
    let project = project();
    let elsewhere = self::project();
    symlink(&elsewhere.root, project.path("src/Users")).unwrap();

    assert_eq!(
        code_of_the_refusal(&project, &LINE, "goes through a link"),
        1
    );
    assert!(!elsewhere.path("EntryPoints").exists());
}

#[test]
fn a_wrong_line_says_what_to_write() {
    let project = project();

    for (words, advice) in [
        (&["jwt"][..], "like: orbel add jwt --issuer"),
        (&LINE[..3], "like: orbel add jwt --issuer"),
        (&["jwt", "--issuer"], "Write one of these lines"),
        (
            &["jwt", "--audience", "a", "--audience", "b"],
            "Write one of these lines",
        ),
        (
            &["jwt", "--issuer", "http://a.example.com"],
            "is not the address of a service",
        ),
        (&["jwt", "--audience", ""], "is not the name of an API"),
        (
            &["jwt", "--domain", "Shared"],
            "orbel add jwt --domain Members",
        ),
    ] {
        assert_eq!(code_of_the_refusal(&project, words, advice), 2);
    }
}

#[test]
fn a_failure_of_composer_writes_nothing() {
    let project = project();
    project.write_program("vendor/bin/composer", "#!/bin/sh\nexit 2");

    assert_eq!(
        code_of_the_refusal(&project, &LINE, "Composer did not install orbel/jwt"),
        1
    );
}

#[test]
fn asks_for_what_is_missing_in_a_terminal() {
    let project = project();

    let screen = project.screen_after_typing(&format!("{ISSUER}\nshop\n"), "add jwt");

    assert!(screen.contains("issuer"), "{screen}");
    assert!(screen.contains("audience"), "{screen}");
    assert!(project.read(FILE).contains("audience: 'shop'"), "{screen}");
}

#[test]
fn a_file_that_cannot_be_written_leaves_the_settings_as_they_were() {
    let project = project();
    project.write("src/Users", "Not a folder.");

    let (code, _) = add(&project, &LINE);

    assert_eq!(code, 1);
    assert_eq!(project.read(".env.example"), EXAMPLE);
}

#[test]
fn what_the_project_already_has_is_not_added_again() {
    let project = project();
    let example = format!("{EXAMPLE}COMPANY_LOGIN_URL={ISSUER}\n");
    project.write(".env.example", &example);
    project.write(
        "composer.json",
        r#"{"require": {"orbel/framework": "^4.0", "orbel/jwt": "^4.0"}}"#,
    );
    project.write("vendor/orbel/jwt/composer.json", "{}");

    let (code, answer) = add(&project, &LINE);

    assert_eq!(code, 0, "{answer}");
    assert!(project.read(FILE).contains("'shop'"));
    assert_eq!(project.read(".env.example"), example);
    assert!(!project.path("composer.log").exists());
}
