use super::{COMPOSER, project, tables};
use crate::add_store::add;
use crate::sandbox::Sandbox;

/// The person, or another command, changes the project while Composer works.
fn project_that_changes(change: &str) -> Sandbox {
    let project = project();
    project.write_program("vendor/bin/composer", &format!("{COMPOSER}{change}\n"));

    project
}

#[test]
fn never_touches_a_folder_that_appears_meanwhile() {
    let project =
        project_that_changes("mkdir -p src/Users/Domain; echo mine > src/Users/Domain/User.php");

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 1);
    assert!(answer.contains("src/Users already exists"));
    assert_eq!(project.read("src/Users/Domain/User.php"), "mine\n");
    assert_eq!(tables(&project), Vec::<String>::new());
}

#[test]
fn never_follows_a_link_that_appears_meanwhile() {
    let project = project_that_changes("ln -s \"$PWD/elsewhere\" tests");
    project.write("elsewhere/README.md", "Mine.");

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 1);
    assert!(answer.contains("tests/Users is a link"));
    assert!(!project.path("elsewhere/Users").exists());
    assert!(!project.path("src/Users").exists());
}

#[test]
fn a_package_that_delivers_no_users_is_too_old() {
    let project = project_that_changes("rm -r vendor/orbel/auth/stubs/project");

    let (code, answer) = add(&project, &["auth"]);

    assert_eq!(code, 1);
    assert!(answer.contains("too old for this command. Run: orbel update"));
    assert_eq!(tables(&project), Vec::<String>::new());
}
