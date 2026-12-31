use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use super::{CORE_TABLES, SIGN_IN_METHODS, project, tables};
use crate::add_store::add;
use crate::sandbox::Sandbox;

pub(super) const FILE: &str = "src/Users/EntryPoints/SignInMethods.php";

/// As when somebody took the package away.
pub(super) fn project_with_users_only() -> Sandbox {
    let project = project();
    project.write(FILE, SIGN_IN_METHODS);

    project
}

pub(super) fn project_with_users() -> Sandbox {
    let project = project();
    assert_eq!(add(&project, &["auth"]).0, 0);

    project
}

#[test]
fn writes_the_line_and_the_table_with_the_users() {
    let project = project();

    let (code, answer) = add(&project, &["auth", "--domain", "Iam", "--with", "pin"]);

    assert_eq!(code, 0, "{answer}");
    let file = "src/Iam/EntryPoints/SignInMethods.php";
    assert_eq!(
        project.read(file),
        format!("{SIGN_IN_METHODS}\nSignInMethod::pin();\n")
    );
    assert!(answer.contains(&format!("{file} has a new line: SignInMethod::pin();\n")));
    assert!(tables(&project).contains(&"pins".to_owned()));
}

#[test]
fn adds_methods_to_a_project_that_has_its_users() {
    let project = project_with_users();
    project.write("src/Users/Domain/User.php", "<?php // Mine.\n");

    let (code, answer) = add(&project, &["auth", "--with", "pin"]);
    assert_eq!(code, 0, "{answer}");
    let (code, answer) = add(
        &project,
        &["auth", "--countries", "CI,FR", "--with", "pin,sms-otp"],
    );

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(FILE),
        format!("{SIGN_IN_METHODS}\nSignInMethod::pin();\nSignInMethod::smsOtp('CI', 'FR');\n")
    );
    assert!(answer.contains("already has SignInMethod::pin(), so this line stays as it is."));
    assert!(answer.contains("The table pins is already in migrations/"));
    assert_eq!(
        project.read("src/Users/Domain/User.php"),
        "<?php // Mine.\n"
    );
    assert_eq!(tables(&project).len(), CORE_TABLES.len() + 4);
    assert_eq!(project.read("composer.log").lines().count(), 1);
}

#[test]
fn writes_the_tables_of_each_method_once() {
    for (methods, expected) in [
        ("google,apple", ["account_links", "id_token_nonces"]),
        ("mfa", ["authenticators", "recovery_codes"]),
        ("passkey", ["passkey_challenges", "passkeys"]),
    ] {
        let project = project_with_users();
        let before = tables(&project);

        let (code, answer) = add(&project, &["auth", "--with", methods]);

        assert_eq!(code, 0, "{answer}");
        let mut new = tables(&project);
        new.retain(|table| !before.contains(table));
        assert_eq!(new, expected);
    }
}

#[test]
fn writes_the_table_that_a_line_still_needs() {
    let project = project_with_users_only();
    let mine = format!("{SIGN_IN_METHODS}SignInMethod::pin();\n");
    project.write(FILE, &mine);
    fs::set_permissions(project.path(FILE), Permissions::from_mode(0o600)).unwrap();

    let (code, answer) = add(&project, &["auth", "--with", "pin"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(tables(&project), ["pins"]);
    assert_eq!(project.read(FILE), mine);
    let permissions = project.path(FILE).metadata().unwrap().permissions();
    assert_eq!(permissions.mode() & 0o777, 0o600);
}

#[test]
fn a_second_time_writes_nothing_and_asks_nothing() {
    let project = project_with_users_only();
    let mine = "<?php\nuse orbel\\signin\\SignInMethod;\nsigninmethod::SMSOTP('CI');\n";
    project.write(FILE, mine);
    project.write("migrations/create_user_phones.sql", "-- Mine.");

    let (code, answer) = add(&project, &["auth", "--with", "sms-otp"]);

    assert_eq!(code, 1);
    assert!(answer.contains("SignInMethods.php already has these ways to sign in, and"));
    assert_eq!(project.read(FILE), mine);
    assert!(!project.path("composer.log").exists());
}

#[test]
fn never_moves_the_users_to_another_domain() {
    let project = project_with_users();

    let (code, answer) = add(&project, &["auth", "--domain", "Iam", "--with", "pin"]);

    assert_eq!(code, 1);
    assert!(answer.contains("The users of this project are already in src/Users"));
    assert_eq!(project.read(FILE), SIGN_IN_METHODS);
}

#[test]
fn refuses_options_that_do_not_go_together() {
    for (options, refusal) in [
        (
            ["--with", "sms"].as_slice(),
            "\"sms\" is not a way to sign in.",
        ),
        (
            &["--with", "sms-otp"],
            "Say which countries receive your SMS",
        ),
        (
            &["--with", "sms-otp", "--countries", "ivory"],
            "\"ivory\" is not the code",
        ),
        (
            &["--with", "pin", "--countries", "CI"],
            "--countries only goes with sms-otp",
        ),
        (&["--countries", "CI"], "--countries only goes with sms-otp"),
        (
            &["--with", "pin", "--with", "mfa"],
            "Write one of these lines:",
        ),
    ] {
        let project = project();

        let (code, answer) = add(&project, &[&["auth"], options].concat());

        assert_eq!(code, 2);
        assert!(answer.contains(refusal), "{answer}");
        assert!(!project.path("src/Users").exists());
        assert!(!project.path("composer.log").exists());
    }
}

#[test]
fn asks_the_countries_in_a_terminal() {
    let project = project_with_users();

    let screen = project.screen_after_typing("CI,FR\n", "add auth --with sms-otp");

    assert!(
        screen.contains("Which countries receive your SMS?"),
        "{screen}"
    );
    assert!(
        project
            .read(FILE)
            .ends_with("SignInMethod::smsOtp('CI', 'FR');\n")
    );
}

#[test]
fn asks_nothing_for_a_line_that_is_there() {
    let project = project_with_users();
    add(
        &project,
        &["auth", "--with", "sms-otp", "--countries", "CI"],
    );

    let (code, answer) = add(&project, &["auth", "--with", "sms-otp,google"]);

    assert_eq!(code, 0, "{answer}");
    assert!(
        project
            .read(FILE)
            .ends_with("smsOtp('CI');\nSignInMethod::google();\n")
    );
}
