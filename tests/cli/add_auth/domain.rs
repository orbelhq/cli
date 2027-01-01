use super::{USER, USER_TEST, project};
use crate::add_store::add;

#[test]
fn gives_the_domain_the_name_that_the_person_chose() {
    let project = project();

    assert_eq!(add(&project, &["auth", "--domain", "Iam"]).0, 0);

    assert_eq!(
        project.read("src/Iam/Domain/User.php"),
        USER.replace("Users", "Iam")
    );
    assert_eq!(
        project.read("tests/Iam/UserTest.php"),
        USER_TEST.replace("Users", "Iam")
    );
    assert!(!project.path("src/Users").exists());
}

#[test]
fn puts_the_imports_in_the_order_of_the_new_name() {
    let project = project();
    project.write(
        "registry/auth/stubs/project/tests/Users/UserTest.php",
        "<?php\nuse App\\Tests\\TestProject;\nuse App\\Users\\Domain\\User;\n",
    );

    assert_eq!(add(&project, &["auth", "--domain", "Iam"]).0, 0);

    assert_eq!(
        project.read("tests/Iam/UserTest.php"),
        "<?php\nuse App\\Iam\\Domain\\User;\nuse App\\Tests\\TestProject;\n"
    );
}
