use super::{EXAMPLE, FILE, LINE, add, project};

#[test]
fn a_service_that_appears_while_composer_runs_stays() {
    let project = project();
    let change = format!("mkdir -p src/Users/EntryPoints; echo mine > {FILE}");
    project.write_program("vendor/bin/composer", &format!("#!/bin/sh\n{change}"));

    let (code, answer) = add(&project, &LINE);

    assert_eq!(code, 1);
    assert!(answer.contains("already names a service"), "{answer}");
    assert_eq!(project.read(FILE), "mine\n");
}

#[test]
fn what_appears_while_composer_runs_is_refused_too() {
    for (change, advice) in [
        (
            "mkdir -p src/Members/EntryPoints; touch src/Members/EntryPoints/SignInMethods.php",
            "its own users in src/Members",
        ),
        (
            "mkdir elsewhere; ln -s ../elsewhere src/Users",
            "goes through a link",
        ),
        (
            "echo COMPANY_LOGIN_URL=https://other.example.com > .env",
            ".env already says",
        ),
    ] {
        let project = project();
        project.write_program("vendor/bin/composer", &format!("#!/bin/sh\n{change}"));

        let (code, answer) = add(&project, &LINE);

        assert_eq!(code, 1, "{change}: {answer}");
        assert!(answer.contains(advice), "{change}: {answer}");
        assert_eq!(project.read(".env.example"), EXAMPLE);
        assert!(!project.path("elsewhere/EntryPoints").exists());
    }
}
