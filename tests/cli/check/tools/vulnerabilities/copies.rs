use std::fs;
use std::os::unix::fs::symlink;

use serde_json::json;

use super::{lock_file, project};
use crate::check::tools::{check_in_a_ci, check_on_a_machine};
use crate::sandbox::Sandbox;

fn copied_code(project: &Sandbox, folder: &str, corrected: &[&str]) {
    let copies = json!({
        folder: {"package": "orbel/auth", "version": "4.0.0", "corrected": corrected}
    });

    project.write("copied-code.json", &copies.to_string());
}

#[test]
fn refuses_a_copy_of_a_vulnerable_version() {
    let project = project();
    fs::create_dir_all(project.path("src/Users")).unwrap();
    copied_code(&project, "src/Users", &[]);

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(
        answer.starts_with(
            "copied-code.json: src/Users comes from orbel/auth 4.0.0, which has a known \
             vulnerability: A code is accepted  twice, PKSA-1 (https://example.com/advisory). \
             Correct it in src/Users, then note it in the line of \
             src/Users: \"corrected\": [\"PKSA-1\"]. (Q9)\n"
        ),
        "{answer}"
    );
}

#[test]
fn a_correction_that_is_noted_is_enough_for_this_vulnerability_only() {
    let project = project();

    copied_code(&project, "src/Users", &["PKSA-1"]);
    let (_, one) = check_on_a_machine(&project);
    copied_code(&project, "src/Users", &["PKSA-1", "PKSA-2"]);
    let (code, both) = check_on_a_machine(&project);

    assert!(!one.contains("PKSA-1") && one.contains("PKSA-2"), "{one}");
    assert_eq!(code, Some(0), "{both}");
}

#[test]
fn a_package_in_the_project_is_judged_by_its_copy() {
    let project = project();
    project.write("composer.lock", &lock_file("orbel/auth", "4.0.0"));
    copied_code(&project, "packages/auth", &["PKSA-1", "PKSA-2"]);

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(0), "{answer}");
}

#[test]
fn a_copy_without_its_version_is_refused() {
    let project = project();
    project.write(
        "copied-code.json",
        r#"{"src/Users": {"package": "orbel/auth"}}"#,
    );

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert_eq!(
        answer,
        "copied-code.json does not say which package and which version src/Users comes from.\n"
    );
}

#[test]
fn a_copied_domain_does_not_hide_its_vulnerable_package() {
    let project = project();
    project.write("composer.lock", &lock_file("orbel/auth", "4.0.0"));
    copied_code(&project, "src/Users", &["PKSA-1", "PKSA-2"]);

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(answer.starts_with("composer.lock: "), "{answer}");
}

#[test]
fn a_copy_whose_folder_is_gone_says_which_line_to_change() {
    let project = project();
    copied_code(&project, "src/Members", &[]);

    let (_, answer) = check_on_a_machine(&project);

    assert!(
        answer
            .contains("src/Members does not exist: write its new name there, or remove its line."),
        "{answer}"
    );
}

#[test]
fn composer_reads_the_version_of_the_copy_whatever_the_machine_says() {
    let project = project();
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\ntest -z \"$COMPOSER\" && echo '{\"advisories\": []}'\n",
    );

    let output = project
        .orbel(&["check"])
        .env("COMPOSER", "other.json")
        .env("CI", "true")
        .output()
        .unwrap();

    assert!(output.status.success());
}

#[test]
fn writes_nothing_through_a_link() {
    let project = project();
    copied_code(&project, "src/Users", &[]);
    fs::create_dir(project.path("docs")).unwrap();
    symlink(project.path("docs"), project.path(".orbel")).unwrap();

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(answer.contains("goes through a link"), "{answer}");
}

/// Composer knows the packages of the project, and answers this for the copies.
fn answers_for_a_copy(project: &Sandbox, answer: &str) {
    project.write_program(
        "vendor/bin/composer",
        &format!(
            "#!/bin/sh\ncase $PWD in */.orbel/*) {answer};; esac\necho '{{\"advisories\": []}}'\n"
        ),
    );
    copied_code(project, "src/Users", &[]);
}

#[test]
fn a_copy_without_its_list_gives_the_command_that_says_why() {
    let project = project();
    answers_for_a_copy(&project, "exit 1");
    let to_see_why = "run: composer audit --locked --working-dir=.orbel/audit/orbel/auth/4.0.0\n";

    let (on_a_machine, warning) = check_on_a_machine(&project);
    let (in_a_ci, refusal) = check_in_a_ci(&project);

    assert_eq!((on_a_machine, in_a_ci), (Some(0), Some(1)));
    assert!(warning.contains(to_see_why), "{warning}");
    assert!(refusal.ends_with(to_see_why), "{refusal}");
}

#[test]
fn a_vulnerability_that_composer_ignores_in_a_copy_is_counted() {
    let project = project();
    answers_for_a_copy(
        &project,
        r#"echo '{"advisories": [], "ignored-advisories": {"a/b": [{}]}}'; exit"#,
    );

    let (_, answer) = check_on_a_machine(&project);

    assert!(
        answer.ends_with(": 1 ignored by the settings of Composer\ncheck: OK\n"),
        "{answer}"
    );
}

#[test]
fn a_copy_without_its_list_hides_no_vulnerable_package() {
    let project = project();
    project.write("composer.lock", &lock_file("orbel/auth", "4.0.0"));
    project.write_program(
        "vendor/bin/composer",
        "#!/bin/sh\ncase $PWD in */.orbel/*) exit 1;; esac\ncat advisories.json\n",
    );
    copied_code(&project, "src/Users", &[]);

    let (code, answer) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert!(
        answer.starts_with("composer.lock: orbel/auth 4.0.0"),
        "{answer}"
    );
}
