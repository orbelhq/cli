use std::os::unix::fs::symlink;

use serde_json::json;

use super::{approve, orders, project};

#[test]
fn a_project_that_check_refuses_is_not_approved() {
    let project = project(&orders());
    project.write("src/Order.php", "<?php final class Order {}");

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(1));
    assert!(answer.errors.contains("src/Order.php"));
    assert!(!project.path("approved.json").exists());
}

#[test]
fn an_unreadable_approval_is_never_replaced() {
    for content in ["<<<<<<< HEAD\n{}", "{}"] {
        let project = project(&orders());
        project.write("approved.json", content);

        let answer = approve(&project, &["--yes"]);

        assert_eq!(answer.code, Some(1));
        assert!(answer.errors.contains("Bring back its last version"));
        assert_eq!(project.read("approved.json"), content);
    }
}

#[test]
fn a_link_is_not_approved() {
    let project = project(&orders());
    symlink("Order.php", project.path("src/Orders/Domain/notes")).unwrap();

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(1));
    assert!(
        answer
            .errors
            .starts_with("src/Orders/Domain/notes is a link")
    );
}

#[test]
fn another_option_is_refused() {
    assert_eq!(approve(&project(&orders()), &["--force"]).code, Some(2));
}

#[test]
fn an_approval_that_is_a_link_stays_as_it_is() {
    let project = project(&orders());
    project.write("elsewhere.txt", "");
    symlink("elsewhere.txt", project.path("approved.json")).unwrap();

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(1));
    assert!(answer.errors.contains("approved.json is a link"));
    assert_eq!(project.read("elsewhere.txt"), "");
}

#[test]
fn a_folder_that_is_a_link_is_not_approved() {
    let project = project(&orders());
    project.write("elsewhere/20260101_000000_create_x.sql", "");
    symlink("../elsewhere", project.path("migrations/mysql")).unwrap();

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(1));
    assert!(answer.errors.starts_with("migrations/mysql is a link"));
}

#[test]
fn a_link_that_nobody_publishes_is_accepted() {
    let project = project(&orders());
    project.write("packages/greetings/src/Greeting.php", "<?php\n");
    project.write(
        "copied-code.json",
        r#"{"packages/greetings": {"package": "acme/greetings", "version": "1.0.0"}}"#,
    );
    symlink("../../vendor", project.path("packages/greetings/vendor")).unwrap();

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(0), "{}", answer.errors);
}

#[test]
fn a_project_that_changes_during_the_command_is_not_approved() {
    let changing = [
        "echo '// new' >> src/Orders/Domain/Order.php",
        "echo '{}' > approved.json",
    ];

    for change in changing {
        let project = project(&orders());
        project.write(
            "vendor/orbel/framework/bin/console.php",
            &format!("cat answer.json; {change}"),
        );

        let answer = approve(&project, &["--yes"]);

        assert!(answer.errors.contains("in the meantime"), "{change}");
        assert!(!project.path("approved.json").exists() || project.read("approved.json") == "{}\n");
    }
}

#[test]
fn an_answer_without_the_events_is_refused() {
    let project = project(&orders());
    let mut answer: serde_json::Value = serde_json::from_str(&project.read("answer.json")).unwrap();
    answer.as_object_mut().unwrap().remove("events");
    project.write("answer.json", &json!(answer).to_string());

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(1));
    assert!(answer.errors.contains("orbel self-update"));
}

#[test]
fn a_migration_that_no_database_runs_is_left_out() {
    let project = project(&orders());
    project.write(
        "migrations/old/20250101_000000_create_carts.sql",
        "SELECT 1;",
    );
    approve(&project, &["--yes"]);
    let approved = project.read("approved.json");
    project.write(
        "migrations/old/20250101_000000_create_carts.sql",
        "SELECT 2;",
    );

    let answer = approve(&project, &["--yes"]);

    assert!(
        answer.output.ends_with("already approved.\n"),
        "{}",
        answer.errors
    );
    assert_eq!(project.read("approved.json"), approved);
}

#[test]
fn an_answer_that_leaves_a_limit_out_is_refused() {
    for name in ["otherwise", "files", "maxBodyBytes"] {
        let mut routes = orders();
        routes[0].as_object_mut().unwrap().remove(name);

        let answer = approve(&project(&routes), &["--yes"]);

        assert_eq!(answer.code, Some(1), "{name}");
        assert!(answer.errors.contains("orbel self-update"), "{name}");
    }
}
