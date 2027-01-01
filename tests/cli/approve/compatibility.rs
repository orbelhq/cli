mod addresses;
mod answers;
mod requests;

use serde_json::{Value, json};

use crate::approve::{MIGRATION, approve, project};
use crate::routes::{address, project_summary};
use crate::sandbox::{Sandbox, text};

const ORDER_PLACED: &str = "App\\Orders\\Domain\\Events\\OrderPlaced";
const HINT: &str = "Keep what was approved, and write the change in /v2/orders. (H12)";

/// What `orbel check` says once `before` is approved and the program gives `now`.
fn check_after(before: &Value, now: &Value) -> String {
    let project = project(&json!([]));
    project.write("answer.json", &project_summary(before));
    let answer = approve(&project, &["--yes"]);
    assert_eq!(answer.code, Some(0), "{}", answer.errors);
    project.write("answer.json", &project_summary(now));

    check(&project)
}

fn check(project: &Sandbox) -> String {
    let output = project.orbel(&["check"]).output().unwrap();

    text(&output.stdout) + &text(&output.stderr)
}

/// One address of the document and of the list.
fn orders(operation: &Value) -> Value {
    json!({
        "openapi": {
            "paths": {"/v1/orders": {"post": operation}}, "components": {"schemas": {}}
        },
        "routes": [address("POST", "/v1/orders", &json!({}))]
    })
}

fn object(properties: &Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required})
}

fn refusals(messages: &[&str]) -> String {
    let lines: Vec<String> = messages
        .iter()
        .map(|message| format!("POST /v1/orders: {message}. {HINT}\n"))
        .collect();

    lines.concat()
}

#[test]
fn the_approved_version_is_compatible_with_itself() {
    let project = project(&json!([address("GET", "/v1/orders", &json!({}))]));
    assert_eq!(check(&project), "layers: OK\nknown vulnerabilities: none\n");

    approve(&project, &["--yes"]);

    assert_eq!(
        check(&project),
        "layers: OK\nknown vulnerabilities: none\ncompatibility: OK\n"
    );
}

#[test]
fn an_approved_migration_never_changes() {
    let project = project(&json!([]));
    approve(&project, &["--yes"]);
    project.write("migrations/20260102_000000_new.sql", "SELECT 1;");
    assert!(check(&project).ends_with("compatibility: OK\n"));

    project.write(MIGRATION, "CREATE TABLE orders (id INTEGER);");

    assert_eq!(
        check(&project),
        format!(
            "{MIGRATION}: this migration changed since it was approved, but a server that ran it \
             will not run it again. Bring it back from git, and write the change in a new \
             migration. (P8)\n"
        )
    );
    assert_eq!(approve(&project, &["--yes"]).code, Some(1));
}

#[test]
fn an_approved_migration_never_goes_away() {
    let project = project(&json!([]));
    approve(&project, &["--yes"]);
    std::fs::rename(project.path(MIGRATION), project.path("notes.sql.txt")).unwrap();

    assert_eq!(
        check(&project),
        format!(
            "{MIGRATION}: this migration was approved, and it is gone. Bring it back from git. To \
             undo what it does, write a new migration. (P8)\n"
        )
    );
}

fn event(fields: &[Value]) -> Value {
    let event = json!({"domain": "Orders", "event": ORDER_PLACED, "fields": fields});

    json!({"events": [event]})
}

fn field(name: &str, kind: &str, is_nullable: bool) -> Value {
    json!({"name": name, "type": kind, "isNullable": is_nullable})
}

#[test]
fn an_approved_event_only_gains_fields() {
    let before = event(&[
        field("orderId", "App\\Orders\\Domain\\OrderId", false),
        field("total", "int", false),
        field("note", "string", false),
    ]);
    let more = event(&[
        field("orderId", "App\\Orders\\Domain\\OrderId", false),
        field("total", "int", false),
        field("note", "string", false),
        field("city", "string", false),
    ]);
    let other = event(&[
        field("orderId", "App\\Orders\\Domain\\OrderId", false),
        field("total", "string", true),
    ]);
    let hint = "Keep what was approved, and create an event with another name for the change. (V7)";

    assert!(check_after(&before, &more).ends_with("compatibility: OK\n"));
    assert_eq!(
        check_after(&before, &other),
        format!(
            "OrderPlaced: its field note is gone. {hint}\n\
             OrderPlaced: its field total was int, and is now string or null. {hint}\n"
        )
    );
}

#[test]
fn a_type_of_the_same_name_is_another_type() {
    let total = |kind: &str| event(&[field("total", kind, false)]);

    assert_eq!(
        check_after(
            &total("App\\Orders\\Domain\\Money"),
            &total("App\\Shared\\Domain\\Money")
        ),
        "OrderPlaced: its field total was App\\Orders\\Domain\\Money, and is now \
         App\\Shared\\Domain\\Money. Keep what was approved, and create an event with another \
         name for the change. (V7)\n"
    );
}
