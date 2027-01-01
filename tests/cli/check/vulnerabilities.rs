mod copies;

use std::fs;

use serde_json::{Value, json};

use crate::sandbox::{Sandbox, text};

const AUDIT: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/../../audits"
if grep -q '"4.0.0"' composer.lock && grep -q orbel/auth composer.lock; then
    cat "${0%/*}/../../advisories.json"
else
    echo '{"advisories": []}'
fi
"#;

fn advisory(id: &str) -> Value {
    json!({
        "advisoryId": id,
        "packageName": "orbel/auth",
        "title": format!("A code is accepted\u{202e}\u{1b}twice, {id}"),
        "link": "https://example.com/advisory",
    })
}

fn lock_file(package: &str, version: &str) -> String {
    json!({
        "packages": [{"name": "orbel/framework", "version": "4.0.0"}],
        "packages-dev": [{"name": package, "version": version}],
    })
    .to_string()
}

/// A project where `orbel/auth` 4.0.0 has two known vulnerabilities.
fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    fs::remove_dir_all(project.path("src")).unwrap();
    project.write_program("vendor/bin/composer", AUDIT);
    let advisories = json!({"advisories": {
        "orbel/auth": {"0": advisory("PKSA-1"), "4": advisory("PKSA-2")}
    }});
    project.write("advisories.json", &advisories.to_string());

    project
}

fn check_in_a_ci(project: &Sandbox) -> (Option<i32>, String) {
    let output = project
        .orbel(&["check"])
        .env("CI", "true")
        .output()
        .unwrap();

    (
        output.status.code(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

fn check_on_a_machine(project: &Sandbox) -> (Option<i32>, String) {
    let output = project.orbel(&["check"]).env_remove("CI").output().unwrap();

    (
        output.status.code(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

#[test]
fn accepts_packages_without_a_known_vulnerability() {
    let project = project();

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(answer, "layers: OK\nknown vulnerabilities: none\n");
    assert_eq!(
        project.read("audits"),
        "audit --locked --abandoned=ignore --format=json --no-interaction\n"
    );
}

#[test]
fn refuses_a_vulnerable_package_even_for_the_tests() {
    let project = project();
    project.write("composer.lock", &lock_file("orbel/auth", "4.0.0"));

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert_eq!(answer.lines().count(), 2, "{answer}");
    assert!(
        answer.starts_with(
            "composer.lock: orbel/auth 4.0.0 has a known vulnerability: A code is accepted  \
             twice, PKSA-1 (https://example.com/advisory). Run: orbel update. (X10)\n"
        ),
        "{answer}"
    );
}

#[test]
fn without_the_list_a_machine_goes_on_and_a_ci_refuses() {
    let project = project();
    project.write_program("vendor/bin/composer", "#!/bin/sh\nexit 100\n");

    let (on_a_machine, warning) = check_on_a_machine(&project);
    let (in_a_ci, refusal) = check_in_a_ci(&project);
    let approval = project
        .orbel(&["approve", "--yes"])
        .env_remove("CI")
        .output()
        .unwrap();

    assert_eq!(on_a_machine, Some(0));
    assert!(
        warning.contains("known vulnerabilities: not checked"),
        "{warning}"
    );
    assert_eq!(in_a_ci, Some(1));
    assert!(
        refusal.ends_with("run: composer audit --locked\n"),
        "{refusal}"
    );
    assert_eq!(text(&approval.stderr), refusal);
}

#[test]
fn a_variable_that_says_false_is_not_a_ci() {
    let project = project();
    project.write_program("vendor/bin/composer", "#!/bin/sh\nexit 100\n");

    let output = project
        .orbel(&["check"])
        .env("CI", "false")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_list_without_one_of_its_sources_is_no_list() {
    let project = project();
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\necho '{\"advisories\": [], \"unreachable-repositories\": [\"a\"]}'\n",
    );

    let (code, _) = check_in_a_ci(&project);

    assert_eq!(code, Some(1));
}

#[test]
fn says_how_many_vulnerabilities_the_project_ignores() {
    let project = project();
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\necho '{\"advisories\": [], \"ignored-advisories\": {\"a/b\": [{}, {}]}}'\n",
    );

    let (code, answer) = check_in_a_ci(&project);

    assert_eq!(code, Some(0));
    assert!(
        answer.ends_with("known vulnerabilities: 2 ignored by the settings of Composer\n"),
        "{answer}"
    );
}
