use std::collections::BTreeMap;

use serde_json::json;

use crate::add_store::{EXAMPLE, add};
use crate::sandbox::Sandbox;

const COMPOSER: &str = "#!/bin/sh\necho \"composer $*\" >> composer.log\n";
const PUBLIC_URL: &str = "PUBLIC_URL=http://localhost:8000\n";
const JWT: [&str; 5] = [
    "jwt",
    "--issuer",
    "https://login.example.com/staff",
    "--audience",
    "shop",
];

fn project_with(packages: &[&str]) -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    let required: BTreeMap<_, _> = packages
        .iter()
        .chain(&["framework"])
        .map(|package| (format!("orbel/{package}"), "^4.0"))
        .collect();
    project.write("composer.json", &json!({"require": required}).to_string());
    for package in packages {
        project.write(&format!("vendor/orbel/{package}/composer.json"), "{}");
    }
    project.write(".env.example", EXAMPLE);
    project.write_program("vendor/bin/composer", COMPOSER);

    project
}

#[test]
fn installs_the_package_and_no_setting() {
    let project = project_with(&[]);

    let (code, answer) = add(&project, &["mcp"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read("composer.log"),
        "composer require --no-interaction orbel/mcp:^4.0@beta\n"
    );
    assert_eq!(project.read(".env.example"), EXAMPLE);
    assert!(answer.starts_with("orbel/mcp is installed."), "{answer}");
    assert!(answer.contains("->tool('"), "{answer}");
}

#[test]
fn writes_the_address_of_the_api_beside_the_accounts_of_a_service() {
    let project = project_with(&["jwt"]);

    let (code, answer) = add(&project, &["mcp"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(".env.example"),
        format!("{EXAMPLE}{PUBLIC_URL}")
    );
    assert!(answer.contains("On a server, PUBLIC_URL is"), "{answer}");
}

#[test]
fn the_address_has_the_port_of_the_project() {
    let project = project_with(&["jwt"]);
    project.write(".env.example", "PORT=3000\n");

    add(&project, &["mcp"]);

    assert_eq!(
        project.read(".env.example"),
        "PORT=3000\nPUBLIC_URL=http://localhost:3000\n"
    );
}

#[test]
fn the_accounts_of_a_service_that_come_later_bring_the_address() {
    let project = project_with(&["mcp"]);

    let (code, answer) = add(&project, &JWT);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(".env.example"),
        format!("{EXAMPLE}COMPANY_LOGIN_URL={}\n{PUBLIC_URL}", JWT[2])
    );
    assert!(answer.contains("On a server, PUBLIC_URL is"), "{answer}");
}

#[test]
fn an_address_that_is_there_stays() {
    let example = "PUBLIC_URL=https://api.shop.com\n";

    for (package, words) in [("jwt", &["mcp"][..]), ("mcp", &JWT)] {
        let project = project_with(&[package]);
        project.write(".env.example", example);

        let (code, answer) = add(&project, words);

        assert_eq!(code, 0, "{answer}");
        assert!(project.read(".env.example").starts_with(example));
        assert!(!answer.contains("PUBLIC_URL"), "{answer}");
    }
}

#[test]
fn a_package_that_is_there_is_not_installed_again() {
    for (packages, setting, expected) in [
        (&["mcp"][..], "", 1),
        (&["mcp", "jwt"], PUBLIC_URL, 1),
        (&["mcp", "jwt"], "", 0),
    ] {
        let project = project_with(packages);
        project.write(".env.example", &format!("{EXAMPLE}{setting}"));

        let (code, answer) = add(&project, &["mcp"]);

        assert_eq!(code, expected, "{answer}");
        assert_eq!(answer.contains("already installed"), expected == 1);
        assert!(!project.path("composer.log").exists());
    }
}

#[test]
fn a_failure_of_composer_writes_nothing() {
    let project = project_with(&["jwt"]);
    project.write_program("vendor/bin/composer", "#!/bin/sh\nexit 2");

    let (code, answer) = add(&project, &["mcp"]);

    assert_eq!(code, 1);
    assert!(
        answer.contains("Composer did not install orbel/mcp"),
        "{answer}"
    );
    assert_eq!(project.read(".env.example"), EXAMPLE);
}

#[test]
fn takes_no_option() {
    let project = project_with(&[]);

    let (code, answer) = add(&project, &["mcp", "--store", "redis"]);

    assert_eq!(code, 2);
    assert!(answer.contains("Write one of these lines"), "{answer}");
}
