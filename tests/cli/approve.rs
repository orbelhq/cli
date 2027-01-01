mod changes;
mod compatibility;
mod refusals;

use serde_json::{Value, json};

use crate::routes::{address, project_summary};
use crate::sandbox::{CORRECT, Sandbox, text};

const GUARD: &str = "src/Users/Application/TeamOnly.php";
pub(crate) const MIGRATION: &str = "migrations/20260101_000000_create_orders.sql";

pub(crate) struct Answer {
    pub(crate) code: Option<i32>,
    pub(crate) output: String,
    pub(crate) errors: String,
}

pub(crate) fn project(routes: &Value) -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "cat answer.json");
    project.write(
        "src/Orders/Domain/Order.php",
        "<?php\nnamespace App\\Orders\\Domain;\nfinal class Order {}",
    );
    write_guard(&project, "return false;");
    project.write(MIGRATION, "CREATE TABLE orders (id TEXT NOT NULL);");
    set_routes(&project, routes);

    project
}

fn write_guard(project: &Sandbox, body: &str) {
    let code = format!(
        "<?php\nnamespace App\\Users\\Application;\nuse Orbel\\Application\\Caller;\n\
         use Orbel\\Security\\Guard;\n\
         final class TeamOnly implements Guard {{\n\
         public function allows(Caller $caller): bool {{ {body} }}\n}}"
    );
    project.write(GUARD, &code);
}

fn set_routes(project: &Sandbox, routes: &Value) {
    let openapi = json!({
        "info": {"version": "7"}, "paths": {}, "components": {"schemas": {}}
    });
    let summary = json!({"openapi": openapi, "routes": routes});
    project.write("answer.json", &project_summary(&summary));
}

pub(crate) fn approve(project: &Sandbox, options: &[&str]) -> Answer {
    let output = project
        .orbel(&[&["approve"], options].concat())
        .env_remove("CI")
        .output()
        .unwrap();

    Answer {
        code: output.status.code(),
        output: text(&output.stdout),
        errors: text(&output.stderr),
    }
}

fn orders() -> Value {
    json!([address("POST", "/v1/orders", &json!({}))])
}

#[test]
fn writes_what_a_server_and_the_next_approval_read() {
    let project = project(&orders());

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(0), "{}", answer.errors);
    assert_eq!(
        answer.output,
        format!(
            "{CORRECT}\n\
         Nothing was approved before, so everything is new.\n\n\
         Opens\n- POST /v1/orders: signed in\n\
         approved.json is written. Commit it with the code before you publish.\n"
        )
    );
    let approved: Value = serde_json::from_str(&project.read("approved.json")).unwrap();
    let names: Vec<&String> = approved.as_object().unwrap().keys().collect();
    assert_eq!(
        names,
        [
            "code",
            "events",
            "guards",
            "migrations",
            "openapi",
            "routes"
        ]
    );
    assert!(approved["openapi"].get("info").is_none());
    assert_eq!(approved["code"].as_str().unwrap().len(), 64);
}

#[test]
fn approves_the_code_as_the_formatting_left_it() {
    let project = project(&orders());
    project.write(
        "vendor/bin/php-cs-fixer",
        "echo '{\"files\": [{\"name\": \"a.php\"}]}'\ncase \"$*\" in *--dry-run*) exit 8;; esac\n\
         echo '//' >> src/Orders/Domain/Order.php",
    );

    let answer = approve(&project, &["--yes"]);

    assert_eq!(answer.code, Some(0), "{}", answer.errors);
}

#[test]
fn a_second_time_there_is_nothing_to_approve() {
    let project = project(&orders());
    approve(&project, &["--yes"]);

    let answer = approve(&project, &[]);

    assert_eq!(answer.code, Some(0));
    assert_eq!(
        answer.output,
        format!("{CORRECT}Everything is already approved.\n")
    );
}

#[test]
fn without_a_terminal_it_shows_the_list_and_writes_nothing() {
    let project = project(&orders());

    let answer = approve(&project, &[]);

    assert_eq!(answer.code, Some(1));
    assert!(answer.output.contains("- POST /v1/orders: signed in\n"));
    assert!(answer.errors.contains("orbel approve --yes"));
    assert!(!project.path("approved.json").exists());
}

#[test]
fn a_person_writes_yes_in_the_terminal() {
    let project = project(&orders());

    assert!(
        project
            .screen_after_typing("no\n", "approve")
            .contains("Nothing is approved.")
    );
    assert!(!project.path("approved.json").exists());
    assert!(
        project
            .screen_after_typing("yes\n", "approve")
            .contains("approved.json is written.")
    );
    assert!(project.path("approved.json").exists());
}
