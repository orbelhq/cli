use std::fs;
use std::os::unix::fs::symlink;

use super::methods::{FILE, project_with_users, project_with_users_only};
use super::{SIGN_IN_METHODS, tables};
use crate::add_store::add;
use crate::sandbox::Sandbox;

#[test]
fn never_follows_a_link() {
    for link in [FILE, "migrations"] {
        let project = project_with_users_only();
        let elsewhere = Sandbox::with_program("4.0.0", "");
        elsewhere.write("mine/SignInMethods.php", SIGN_IN_METHODS);
        if link == FILE {
            fs::remove_file(project.path(FILE)).unwrap();
        }
        symlink(elsewhere.path("mine/SignInMethods.php"), project.path(link)).unwrap();

        let (code, answer) = add(&project, &["auth", "--with", "pin"]);

        assert_eq!(code, 1);
        assert!(answer.contains(&format!("{link} is a link")), "{answer}");
        assert_eq!(elsewhere.read("mine/SignInMethods.php"), SIGN_IN_METHODS);
        assert!(!project.path("composer.log").exists());
    }
}

#[test]
fn finds_a_method_that_the_person_wrote_in_another_way() {
    let project = project_with_users();
    let mine = "<?php\nuse Orbel\\SignIn\\SignInMethod as Way;\n// SignInMethod::apple();\n\
                Way::google()\n    ->createsAccount();\n";
    project.write(FILE, mine);

    let (code, answer) = add(&project, &["auth", "--with", "google,apple"]);

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(FILE),
        format!("{mine}\\Orbel\\SignIn\\SignInMethod::apple();\n")
    );
}

#[test]
fn works_without_the_import_that_a_tool_took_away() {
    let project = project_with_users();
    project.write(FILE, "<?php");

    add(&project, &["auth", "--with", "email-otp"]);

    assert_eq!(
        project.read(FILE),
        "<?php\n\n\\Orbel\\SignIn\\SignInMethod::emailOtp();\n"
    );
}

#[test]
fn never_breaks_a_file_that_it_cannot_continue() {
    for (text, refusal) in [
        (
            "<?php\nreturn;\n",
            "Add this yourself, then try again: \\Orbel\\SignIn\\SignInMethod::pin(); \\Orbel",
        ),
        (
            "<?php\nif (\n",
            "Cannot read src/Users/EntryPoints/SignInMethods.php",
        ),
    ] {
        let project = project_with_users_only();
        project.write(FILE, text);

        let (code, answer) = add(&project, &["auth", "--with", "pin,mfa"]);

        assert_eq!(code, 1);
        assert!(answer.contains(refusal), "{answer}");
        assert_eq!(project.read(FILE), text);
        assert!(!project.path("composer.log").exists());
        assert!(!tables(&project).contains(&"pins".to_owned()));
    }
}
