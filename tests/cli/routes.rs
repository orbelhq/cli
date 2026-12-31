mod access;
mod fields;
mod limits;
mod refusals;
mod unique_keys;

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::sandbox::{Sandbox, run, text, wait_until};

/// An address of the domain Orders, with what is usual changed by `differences`.
pub(crate) fn address(method: &str, path: &str, differences: &Value) -> Value {
    let mut address = json!({
        "domain": "Orders", "method": method, "path": path,
        "action": "App\\Orders\\Application\\PlaceOrder", "actionMethod": "run",
        "webhookActions": {}, "access": "signed_in", "guards": [], "accepts": [],
        "recentLogin": false, "withoutMfa": false, "feature": null, "limits": [],
        "signInField": null,
        "otherwise": null, "files": [], "maxBodyBytes": 1_048_576, "timeoutSeconds": 30,
        "deprecation": null
    });

    for (name, value) in differences.as_object().unwrap() {
        address[name] = value.clone();
    }

    address
}

pub(crate) fn project_summary(differences: &Value) -> String {
    let mut summary = json!({
        "openapi": {"paths": {}, "components": {"schemas": {}}},
        "routes": [], "listeners": [], "schedules": [], "events": []
    });

    for (name, value) in differences.as_object().unwrap() {
        summary[name] = value.clone();
    }

    summary.to_string()
}

fn project(differences: &Value) -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "[ \"$*\" = 'routes --json' ] && cat answer.json");
    project.write("answer.json", &project_summary(differences));

    project
}

/// The lines of one address, after its method and its path.
fn lines_of_an_address(differences: &Value) -> String {
    let list = list_of(&project(
        &json!({"routes": [address("POST", "/v1/orders", differences)]}),
    ));

    list.trim_start_matches("Orders\n- POST /v1/orders: ")
        .trim_end()
        .to_owned()
}

fn list_of(project: &Sandbox) -> String {
    let output = project.orbel(&["routes"]).output().unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));

    text(&output.stdout)
}

#[test]
fn groups_what_each_domain_does_then_what_orbel_adds() {
    let list = list_of(&project(&json!({
        "routes": [
            address("GET", "/v1/sessions", &json!({"domain": null})),
            address("GET", "/v1/orders", &json!({})),
        ],
        "listeners": [{
            "domain": "Receipts", "event": "App\\Orders\\Domain\\Events\\OrderPlaced",
            "action": "App\\Receipts\\Application\\WriteReceipt"
        }],
        "schedules": [
            schedule(&json!({"cron": "0 3 * * *", "timeZone": "UTC"})),
            schedule(&json!({"cron": "0 8 * * 1", "timeZone": "UTC"})),
            schedule(&json!({"every": "10 minutes"})),
        ],
    })));

    assert_eq!(
        list,
        "\
Orders
- GET /v1/orders: signed in

Receipts
- after OrderPlaced: WriteReceipt
- every day at 03:00 UTC: ArchiveReceipt
- cron 0 8 * * 1 UTC: ArchiveReceipt
- every 10 minutes: ArchiveReceipt

Added by Orbel
- GET /v1/sessions: signed in
"
    );
}

fn schedule(when: &Value) -> Value {
    json!({
        "domain": "Receipts", "action": "App\\Receipts\\Application\\ArchiveReceipt", "when": when
    })
}

#[test]
fn an_empty_project_says_where_to_begin() {
    assert_eq!(
        list_of(&project(&json!({}))),
        "This project has no address yet. Create its first domain: orbel make domain Invoice\n"
    );
}

#[test]
fn a_program_that_fails_shows_its_own_words_first() {
    let project = Sandbox::with_program("4.0.0", "echo 'Two routes are the same.' >&2; exit 3");

    let output = project.orbel(&["routes"]).output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "Two routes are the same.\nThe program of the project did not give its addresses. Correct \
         what it says above, then try again.\n"
    );
}

#[test]
fn a_warning_of_php_does_not_enter_the_list() {
    let project = Sandbox::with_program("4.0.0", "echo \"$PHP_SETTING\" >&2; cat answer.json");
    project.write("answer.json", &project_summary(&json!({})));

    let output = project.orbel(&["routes"]).output().unwrap();

    assert_eq!(text(&output.stderr), "display_errors=stderr\n");
}

#[test]
fn does_not_wait_for_what_the_program_leaves_behind() {
    let project = Sandbox::with_program("4.0.0", "sleep 30 & cat answer.json");
    project.write("answer.json", &project_summary(&json!({})));
    let begin = Instant::now();

    list_of(&project);

    assert!(begin.elapsed() < Duration::from_secs(15));
}

#[test]
fn an_answer_of_another_form_is_refused() {
    let project = Sandbox::with_program("4.0.0", "echo '{\"routes\": 3}'");

    let output = project.orbel(&["routes"]).output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).ends_with("Run: orbel self-update\n"));
}

#[test]
fn another_word_after_routes_is_refused() {
    let output = project(&json!({}))
        .orbel(&["routes", "orders"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_command_that_is_killed_leaves_no_program() {
    let project = Sandbox::with_program("4.0.0", "echo $$ > program; exec sleep 60");
    let mut routes = project.orbel(&["routes"]).spawn().unwrap();
    wait_until("the program starts", || {
        project.read("program").ends_with('\n')
    });

    routes.kill().unwrap();
    routes.wait().unwrap();

    let program = project.read("program");
    wait_until("the program stops", || {
        !run("kill", &["-0", program.trim()]).status.success()
    });
}
